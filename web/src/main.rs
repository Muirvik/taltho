//! The web app of Smidvi.

mod accounts;
mod art;
mod brand;
mod charts;
mod chat;
mod face;
mod files_page;
mod line;
mod markdown;
mod message;
mod pages;
mod pair;
mod parts;
mod push_ui;
mod rail;
mod side;
mod skills_page;
mod ssh_page;
mod state;
mod words;

use std::time::Duration;

use leptos::prelude::*;
use leptos::task::spawn_local;
use wasm_bindgen::prelude::*;

use smidvi_shared::{Ask, RightsMode};
use state::{Place, Smidvi};
use words::t;

/// Talks to the pre-WASM boot overlay in `boot.js`.
fn boot_fn(name: &str) -> Option<(JsValue, js_sys::Function)> {
    let obj = js_sys::Reflect::get(&window().into(), &JsValue::from_str("__smidviBoot")).ok()?;
    if obj.is_undefined() || obj.is_null() {
        return None;
    }
    let fun = js_sys::Reflect::get(&obj, &JsValue::from_str(name))
        .ok()?
        .dyn_into::<js_sys::Function>()
        .ok()?;
    Some((obj, fun))
}

fn boot_status(nl: &str, en: &str) {
    if let Some((obj, fun)) = boot_fn("status") {
        let _ = fun.call2(&obj, &JsValue::from_str(nl), &JsValue::from_str(en));
    }
}

fn boot_fail(nl: &str, en: &str) {
    let retry = Closure::<dyn FnMut()>::new(|| {
        if let Ok(e) = web_sys::Event::new("smidvi-boot-retry") {
            let _ = window().dispatch_event(&e);
        }
    });
    if let Some((obj, fun)) = boot_fn("fail") {
        let _ = fun.call3(
            &obj,
            &JsValue::from_str(nl),
            &JsValue::from_str(en),
            retry.as_ref().unchecked_ref(),
        );
    }
    retry.forget();
}

fn boot_done() {
    if let Some((obj, fun)) = boot_fn("done") {
        let _ = fun.call0(&obj);
    }
}

/// Loads the page again, but never round and round.
pub fn reload_once(why: &str) {
    let Ok(Some(kept)) = window().session_storage() else {
        return;
    };
    let now = words::now();
    let before: i64 = kept
        .get_item(why)
        .ok()
        .flatten()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    if now - before > 30_000 {
        let _ = kept.set_item(why, &now.to_string());
        let _ = window().location().reload();
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Stage {
    Waiting,
    Door {
        setup: bool,
        rights: RightsMode,
        container: bool,
    },
    In,
}

#[component]
fn App() -> impl IntoView {
    let w = Smidvi::new();
    provide_context(w);
    let stage = RwSignal::new(Stage::Waiting);
    let retry_tick = RwSignal::new(0u32);
    let on_retry = window_event_listener(
        leptos::ev::Custom::<web_sys::Event>::new("smidvi-boot-retry"),
        move |_| {
            retry_tick.update(|n| *n = n.wrapping_add(1));
            if stage.get_untracked() == Stage::In && !w.ready.get_untracked() {
                line::connect(w);
            }
        },
    );
    on_cleanup(move || on_retry.remove());

    let enter = move || {
        pair::forget_link();
        boot_status("Gegevens ophalen...", "Loading your workspace...");
        stage.set(Stage::In);
        line::connect(w);
        set_timeout(
            move || {
                if !w.ready.try_get_untracked().unwrap_or(true) {
                    boot_fail(
                        "Geen verbinding met de server. Controleer of hij aan staat.",
                        "Could not connect to the server. Check if it is running.",
                    );
                }
            },
            Duration::from_secs(10),
        );
    };

    Effect::new(move || {
        if w.ready.get() {
            boot_done();
        }
    });

    spawn_local(async move {
        boot_status("Verbinding maken...", "Connecting...");
        let mut failures = 0u32;
        loop {
            match line::hello().await {
                Ok(h) if h.signed_in => return enter(),
                Ok(h) => {
                    line::clear_drafts();
                    stage.set(Stage::Door {
                        setup: h.setup,
                        rights: h.rights,
                        container: h.container,
                    });
                    boot_done();
                    return;
                }
                Err(_) => {
                    failures = failures.saturating_add(1);
                    if failures == 3 {
                        boot_fail(
                            "Geen verbinding met de server. Controleer of hij aan staat.",
                            "Could not reach the server. Check if it is running.",
                        );
                    }
                    let before = retry_tick.try_get_untracked().unwrap_or(0);
                    let wait_ms = if failures >= 3 { 3500 } else { 1500 };
                    let mut elapsed = 0;
                    while elapsed < wait_ms {
                        gloo_timers::future::TimeoutFuture::new(150).await;
                        elapsed += 150;
                        if retry_tick.try_get_untracked().unwrap_or(before) != before {
                            failures = 0;
                            break;
                        }
                    }
                }
            }
        }
    });
    move || match stage.get() {
        Stage::Waiting => view! { <Splash /> }.into_any(),
        Stage::Door {
            setup,
            rights,
            container,
        } => view! { <pages::Door setup default_rights=rights container done=move || enter() /> }
            .into_any(),
        Stage::In => view! {
            <Show when=move || w.ready.get() fallback=|| view! { <Splash /> }><Main /></Show>
        }
        .into_any(),
    }
}

#[component]
fn Splash() -> impl IntoView {
    let late = RwSignal::new(false);
    set_timeout(
        move || {
            late.try_set(true);
        },
        Duration::from_secs(3),
    );
    let connecting = format!(
        "{} {}...",
        t("Verbinding maken met", "Connecting to"),
        brand::name()
    );
    view! { <main class="splash"><p>{move || if late.get() { connecting.clone() } else { String::new() }}</p></main> }
}

#[component]
fn Main() -> impl IntoView {
    let w = state::smidvi();
    let menu = RwSignal::new(false);
    let shut = RwSignal::new(words::kept("side.shut").as_deref() == Some("on"));
    let back = window_event_listener(leptos::ev::popstate, move |_| {
        w.place.set(w.allowed_page(Place::read(
            &window().location().pathname().unwrap_or_default(),
        )))
    });
    let online = window_event_listener(leptos::ev::online, move |_| line::hurry(w));
    let visible = RwSignal::new(document().visibility_state() == web_sys::VisibilityState::Visible);
    let seen = window_event_listener(
        leptos::ev::Custom::<web_sys::Event>::new("smidvi-seen"),
        move |_| {
            visible.set(document().visibility_state() == web_sys::VisibilityState::Visible);
            if visible.get_untracked() {
                line::hurry(w);
                w.read();
            }
        },
    );
    // Tell the server which chat is visibly open, so that phone notifications stay quiet there.
    Effect::new(move || {
        let (ready, online, shown, place) =
            (w.ready.get(), w.online.get(), visible.get(), w.place.get());
        if ready && online && !crate::pages::in_desktop() {
            let chat = match (shown, place) {
                (true, Place::Chat(id)) if !id.is_empty() => Some(id),
                _ => None,
            };
            w.tell(Ask::Viewing { chat });
        }
    });
    Effect::new(move || {
        if w.ready.get() && !crate::pages::in_desktop() {
            push_ui::push_warm();
        }
    });
    on_cleanup(move || {
        back.remove();
        online.remove();
        seen.remove();
    });
    // A list that was opened from a chat on a phone counts as read too.
    Effect::new(move || {
        w.place.track();
        w.read();
    });
    Effect::new(move || {
        let new: u32 = w.chats.with(|l| l.iter().map(|c| c.unread).sum());
        let asks = w.questions.with(|l| !l.is_empty());
        let title = match w.place.get() {
            Place::Chat(id) => w.chat(&id).map(|c| w.title(&c)).filter(|t| !t.is_empty()),
            _ => None,
        };
        let app_name = brand::name();
        let base = title
            .map(|t| format!("{t} | {app_name}"))
            .unwrap_or_else(|| app_name.into());
        document().set_title(&page_title(&base, new, asks));
    });
    Effect::new(move |before: Option<Option<TimeoutHandle>>| {
        if let Some(Some(b)) = before {
            b.clear();
        }
        w.toast
            .with(|t| !t.is_empty())
            .then(|| {
                set_timeout_with_handle(move || w.toast.set(String::new()), Duration::from_secs(5))
                    .ok()
            })
            .flatten()
    });
    let page = move || match w.place.get() {
        Place::Home => view! { <side::Home /> }.into_any(),
        Place::Chat(id) => {
            let known = StoredValue::new(id.clone());
            let there = Memo::new(move |_| {
                w.chats
                    .with(|l| l.iter().any(|c| c.id == known.get_value()))
            });
            let id = StoredValue::new(id);
            view! { <Show when=move || there.get() fallback=|| view! { <side::Home /> }><chat::ChatPage id=id.get_value() /></Show> }.into_any()
        }
        Place::Agent(id) => view! { <pages::AgentPage id /> }.into_any(),
        Place::Room(id) => view! { <pages::RoomPage id /> }.into_any(),
        Place::Routines => view! { <pages::RoutinesPage /> }.into_any(),
        Place::Routine(id) => view! { <pages::RoutinePage id /> }.into_any(),
        Place::Memory => view! { <pages::MemoryPage /> }.into_any(),
        Place::Search => view! { <pages::SearchPage /> }.into_any(),
        Place::Devices if w.member() => view! { <pages::MemberDevice /> }.into_any(),
        Place::Devices => view! { <pages::SettingsPage /> }.into_any(),
        Place::View(name) => {
            let (_, nl, en) = state::VIEWS
                .into_iter()
                .find(|v| v.0 == name)
                .unwrap_or_default();
            view! { <parts::Page title=t(nl, en)><smidvi-page data-view=name></smidvi-page></parts::Page> }.into_any()
        }
        Place::Settings | Place::Members | Place::Vault => {
            view! { <smidvi-settings></smidvi-settings> }.into_any()
        }
        Place::Accounts => view! { <accounts::AccountsPage /> }.into_any(),
        Place::Pair => view! { <pair::PairPage /> }.into_any(),
        Place::Ssh => view! { <ssh_page::SshPage /> }.into_any(),
        Place::Files => view! { <files_page::FilesPage /> }.into_any(),
        Place::Skills => view! { <skills_page::SkillsPage /> }.into_any(),
    };
    let offline_msg = format!(
        "{} {} {}",
        t("Geen verbinding.", "No connection."),
        brand::name(),
        t("probeert het opnieuw.", "keeps trying.")
    );
    view! {
        <div class="app" class:shut=shut class:menu-open=menu class:at-home=move || w.place.with(|p| *p == Place::Home)>
            <rail::Rail menu shut />
            <side::Side menu />
            <main>{page}</main>
            <p class="offline" class:hidden=move || w.online.get() role="status">{move || if w.online.get() { String::new() } else { offline_msg.clone() }}</p>
            <p class="toast" class:hidden=move || w.toast.with(String::is_empty) role="status">{w.toast}</p>
        </div>
    }
}

/// The window title also tells the desktop app that an answer or a question waits.
pub fn page_title(base: &str, unread: u32, asks: bool) -> String {
    let count = if unread > 0 {
        format!("({unread}) ")
    } else {
        String::new()
    };
    let mark = if asks { "! " } else { "" };
    format!("{mark}{count}{base}")
}

/// A copy button inside the text of an agent. Its HTML is not made by Leptos.
fn copy_code(e: web_sys::Event) -> Option<()> {
    let button = e
        .target()?
        .dyn_into::<web_sys::Element>()
        .ok()?
        .closest("[data-copy]")
        .ok()??;
    let code = button
        .closest(".code")
        .ok()??
        .query_selector("pre")
        .ok()??;
    message::copy(&code.text_content()?);
    button.set_text_content(Some(t("Gekopieerd", "Copied")));
    set_timeout(
        move || button.set_text_content(Some(t("Kopieer", "Copy"))),
        Duration::from_millis(1500),
    );
    Some(())
}

fn main() {
    // Something is broken for good after this, so say it and offer the way out.
    std::panic::set_hook(Box::new(|info| {
        web_sys::console::error_1(&info.to_string().into());
        if let Ok(e) = web_sys::Event::new("smidvi-broken") {
            let _ = window().dispatch_event(&e);
        }
    }));
    words::pick();
    let _ = window_event_listener_untyped("click", |e| {
        copy_code(e);
    });
    let seen = Closure::<dyn FnMut()>::new(|| {
        if let Ok(e) = web_sys::Event::new("smidvi-seen") {
            let _ = window().dispatch_event(&e);
        }
    });
    let _ = document()
        .add_event_listener_with_callback("visibilitychange", seen.as_ref().unchecked_ref());
    seen.forget();
    let Some(root) = document()
        .get_element_by_id("app")
        .and_then(|e| e.dyn_into::<web_sys::HtmlElement>().ok())
    else {
        return;
    };
    root.set_inner_html("");
    mount_to(root, App).forget();
}

#[cfg(test)]
mod tests {
    use super::page_title;

    #[test]
    fn the_title_marks_answers_and_questions() {
        assert_eq!(page_title("Smidvi", 0, false), "Smidvi");
        assert_eq!(page_title("Koen | Smidvi", 2, false), "(2) Koen | Smidvi");
        assert_eq!(page_title("Koen | Smidvi", 0, true), "! Koen | Smidvi");
        assert_eq!(page_title("Smidvi", 2, true), "! (2) Smidvi");
    }
}
