//! The one line to the server. It comes back by itself after the connection is lost.

use std::cell::RefCell;
use std::collections::HashMap;

use futures_channel::oneshot;
use gloo_net::http::Request;
use leptos::prelude::*;
use leptos::task::spawn_local;
use smidvi_shared::*;
use wasm_bindgen::prelude::*;
use web_sys::{MessageEvent, WebSocket};

use crate::state::Smidvi;

#[derive(Default)]
struct Line {
    socket: Option<WebSocket>,
    /// Kept as long as the socket lives.
    ears: Vec<Closure<dyn FnMut(MessageEvent)>>,
    waiting: HashMap<u32, oneshot::Sender<Result<Answer, Fault>>>,
    next: u32,
    tries: u32,
    /// Counts the sockets, so that an old one that closes late is ignored.
    turn: u32,
}

thread_local! {
    static LINE: RefCell<Line> = RefCell::default();
}

/// Drop owner drafts (including old persistent drafts) only at a session boundary.
/// Do not clear preferences or other site data.
pub fn clear_drafts() {
    for store in [window().session_storage(), window().local_storage()]
        .into_iter()
        .filter_map(Result::ok)
        .flatten()
    {
        for i in (0..store.length().unwrap_or(0)).rev() {
            if let Ok(Some(key)) = store.key(i)
                && key.starts_with("draft:")
            {
                let _ = store.remove_item(&key);
            }
        }
    }
}

pub fn end_session() {
    LINE.with_borrow_mut(|line| {
        line.turn += 1;
        line.waiting.clear();
        if let Some(socket) = line.socket.take() {
            let _ = socket.close();
        }
    });
    clear_drafts();
    crate::state::notify_web("smidvi-disconnected");
    if let Ok(Some(app)) = document().query_selector(".app") {
        let _ = app.set_attribute("style", "display:none");
    }
}

fn offline() -> Fault {
    Fault::Other("offline".into())
}

/// Asks the server something. Without a connection it fails at once.
pub async fn ask(ask: Ask) -> Result<Answer, Fault> {
    let answer = LINE.with_borrow_mut(|l| {
        let socket = l
            .socket
            .as_ref()
            .filter(|s| s.ready_state() == WebSocket::OPEN)?;
        l.next += 1;
        let call = serde_json::to_string(&Call { id: l.next, ask }).ok()?;
        socket.send_with_str(&call).ok()?;
        let (say, answer) = oneshot::channel();
        l.waiting.insert(l.next, say);
        Some(answer)
    });
    match answer {
        Some(a) => a.await.unwrap_or_else(|_| Err(offline())),
        None => Err(offline()),
    }
}

pub fn connect(w: Smidvi) {
    let https = window().location().protocol().is_ok_and(|p| p == "https:");
    let host = window().location().host().unwrap_or_default();
    let Ok(socket) = WebSocket::new(&format!("{}://{host}/ws", if https { "wss" } else { "ws" }))
    else {
        return;
    };
    let turn = LINE.with_borrow_mut(|l| {
        l.turn += 1;
        l.waiting.clear();
        l.turn
    });
    let current = move || LINE.with_borrow(|l| l.turn == turn);

    let open = Closure::<dyn FnMut(MessageEvent)>::new(move |_| {
        if current() {
            LINE.with_borrow_mut(|l| l.tries = 0);
            spawn_local(w.begin());
        }
    });
    let hear = Closure::<dyn FnMut(MessageEvent)>::new(move |e: MessageEvent| {
        let Some(text) = e.data().as_string().filter(|_| current()) else {
            return;
        };
        match serde_json::from_str::<Said>(&text) {
            Ok(Said::Event(event)) => w.hear(event),
            Ok(Said::Answer { id, answer }) => {
                match &answer {
                    Answer::Settings(s) => {
                        let p = &s.providers;
                        w.agent_defaults.set((
                            p.default_provider.clone(),
                            p.default_model.clone(),
                            p.default_effort.clone(),
                        ));
                        w.server_identity
                            .set((s.server.server_name.clone(), s.server.server_logo.clone()));
                    }
                    // Refresh custom ACP choices and the active time zone without a reload.
                    Answer::Start(s) if w.ready.get_untracked() => {
                        w.brains.set(s.brains.clone());
                        w.about.update(|a| a.zone.clone_from(&s.zone));
                    }
                    _ => {}
                }
                settle(id, Ok(answer));
            }
            Ok(Said::Refused { id, why }) => settle(id, Err(why)),
            // The server is newer than this page.
            Err(_) => crate::reload_once("update"),
        }
    });
    let close = Closure::<dyn FnMut(MessageEvent)>::new(move |event: MessageEvent| {
        if !current() {
            return;
        }
        // A policy close invalidates this view immediately. Start again with
        // /api/hello instead of retrying a socket with revoked credentials.
        if event
            .dyn_ref::<web_sys::CloseEvent>()
            .is_some_and(|e| e.code() == 1008)
        {
            w.online.set(false);
            end_session();
            if window().location().reload().is_ok() {
                return;
            }
        }
        lost(w);
    });
    socket.set_onopen(Some(open.as_ref().unchecked_ref()));
    socket.set_onmessage(Some(hear.as_ref().unchecked_ref()));
    socket.set_onclose(Some(close.as_ref().unchecked_ref()));
    LINE.with_borrow_mut(|l| {
        // One line at a time: a retry must not leave the slow one before it open.
        if let Some(before) = l.socket.replace(socket) {
            before.set_onopen(None);
            before.set_onmessage(None);
            before.set_onclose(None);
            let _ = before.close();
        }
        // The ears of the socket before may still be running, so they go a turn later.
        let old = std::mem::replace(&mut l.ears, vec![open, hear, close]);
        spawn_local(async move { drop(old) });
    });
}

fn settle(id: u32, answer: Result<Answer, Fault>) {
    if let Some(say) = LINE.with_borrow_mut(|l| l.waiting.remove(&id)) {
        let _ = say.send(answer);
    }
}

fn lost(w: Smidvi) {
    w.online.set(false);
    crate::state::notify_web("smidvi-disconnected");
    let (turn, tries) = LINE.with_borrow_mut(|l| {
        l.waiting.clear();
        l.tries += 1;
        (l.turn, l.tries)
    });
    spawn_local(async move {
        gloo_timers::future::TimeoutFuture::new([300, 1000, 2000, 5000][tries.min(4) as usize - 1])
            .await;
        if LINE.with_borrow(|l| l.turn != turn) {
            return;
        }
        // Perhaps this device was signed out somewhere else.
        if tries > 1 && hello().await.is_ok_and(|h| !h.signed_in) {
            end_session();
            let _ = window().location().replace("/");
            return;
        }
        connect(w);
    });
}

/// The phone woke up, or the network came back: no need to wait for the next try.
pub fn hurry(w: Smidvi) {
    let dead = LINE.with_borrow(|l| {
        l.socket
            .as_ref()
            .is_none_or(|s| s.ready_state() > WebSocket::OPEN)
    });
    if dead && w.ready.get_untracked() {
        connect(w);
    }
}

// Plain requests: signing in and files

pub async fn hello() -> Result<Hello, Fault> {
    let r = Request::get("/api/hello")
        .send()
        .await
        .map_err(|_| offline())?;
    r.json().await.map_err(|_| offline())
}

pub async fn post(path: &str, with: &SignIn) -> Result<(), Fault> {
    let request = Request::post(path).json(with).map_err(|_| offline())?;
    let r = request.send().await.map_err(|_| offline())?;
    if r.ok() {
        Ok(())
    } else {
        Err(r.json().await.unwrap_or_else(|_| offline()))
    }
}

pub async fn upload(file: web_sys::File, member_chat: Option<String>) -> Result<File, Fault> {
    let name = String::from(js_sys::encode_uri_component(&file.name()));
    let mut path = format!("/files?name={name}");
    if let Some(chat) = &member_chat {
        path.push_str("&chat=");
        path.push_str(&String::from(js_sys::encode_uri_component(chat)));
    }
    let request = Request::post(&path)
        .body(JsValue::from(file))
        .map_err(|_| offline())?;
    let r = request.send().await.map_err(|_| offline())?;
    if r.ok() {
        r.json().await.map_err(|_| offline())
    } else if member_chat.is_some() && matches!(r.status(), 400 | 403) {
        Err(r.json().await.unwrap_or_else(|_| {
            Fault::Other(
                crate::words::t(
                    "Upload geweigerd. Controleer het bestand en de toegang tot deze lidchat.",
                    "Upload denied. Check the file and your access to this member chat.",
                )
                .into(),
            )
        }))
    } else {
        Err(r.json().await.unwrap_or_else(|_| offline()))
    }
}

pub fn address(f: &File) -> String {
    format!(
        "/files/{}/{}",
        f.id,
        String::from(js_sys::encode_uri_component(&f.name))
    )
}

// The settings panels reuse the authenticated socket and the shared message types.
// Never include the rejected payload in an error: it can contain a vault value.
#[wasm_bindgen(js_name = settingsRequest)]
pub async fn settings_request(json: String) -> Result<String, JsValue> {
    let bad = || JsValue::from_str(crate::words::t("Ongeldige instelling.", "Invalid setting."));
    let request: Ask = serde_json::from_str(&json).map_err(|_| bad())?;
    drop(json);
    let response = ask(request)
        .await
        .map_err(|why| JsValue::from_str(&crate::words::fault(&why)))?;
    serde_json::to_string(&response).map_err(|_| bad())
}
