//! Every address of Smidvi. The app talks over `/ws`; only signing in and files go
//! over plain requests.

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::{Duration, Instant};

use axum::Router;
use axum::body::{Body, Bytes};
use axum::extract::ws::{CloseFrame, Message as Frame, WebSocket, WebSocketUpgrade};
use axum::extract::{ConnectInfo, DefaultBodyLimit, Json, Path, Query, Request, State};
use axum::http::header::{self, HeaderMap, HeaderValue};
use axum::http::{Method, StatusCode};
use axum::middleware::{Next, from_fn, from_fn_with_state};
use axum::routing::{get, post};
use futures_util::{SinkExt, StreamExt};
use smidvi_shared::*;
use tokio::io::{AsyncReadExt, AsyncSeekExt};
use tokio::sync::watch;

use crate::hub::{Hub, db, trimmed};
use crate::reply::{Reply, guard, json, reply, set, word};
use crate::visitor::{Limiter, Visitor, same_origin, visitor};
use crate::web::{Web, part};
use crate::{auth, files, skills};

pub struct App {
    pub hub: Arc<Hub>,
    pub web: Web,
    logins: Limiter,
    hooks: Limiter,
    /// True once Smidvi is stopping, so that open sockets let go.
    closing: watch::Receiver<bool>,
}

impl App {
    pub fn new(hub: Arc<Hub>, web: Web, closing: watch::Receiver<bool>) -> App {
        App {
            hub,
            web,
            logins: Limiter::new(1.0 / 12.0, 5.0),
            hooks: Limiter::new(1.0, 20.0),
            closing,
        }
    }

    fn who(&self, peer: SocketAddr, headers: &HeaderMap) -> Visitor {
        visitor(peer.ip(), self.hub.config.trusted_proxy, headers)
    }
}

type Shared = State<Arc<App>>;
type Peer = ConnectInfo<SocketAddr>;

pub fn routes(app: Arc<App>) -> Router {
    // Everything here needs a device that is signed in.
    let own = Router::new()
        .route("/ws", get(socket))
        .route(
            "/files",
            get(page).post(upload).layer(DefaultBodyLimit::disable()),
        )
        .route("/files/{id}/{name}", get(download))
        .route(
            "/skills/import",
            post(skill_import).layer(DefaultBodyLimit::max(3 << 20)),
        )
        .route(
            "/ag-ui",
            post(agui_run).layer(DefaultBodyLimit::max(2 << 20)),
        )
        .route("/ag-ui/capabilities", get(agui_capabilities))
        .layer(from_fn_with_state(app.clone(), signed_in));
    let small = DefaultBodyLimit::max(64 << 10);
    Router::new()
        .route("/api/hello", get(hello))
        .route("/api/login", post(login).layer(small))
        .route("/api/setup", post(setup).layer(small))
        .route("/api/pair", post(pair).layer(small))
        .route("/api/join", post(join).layer(small))
        .route("/api/logout", post(logout))
        .route("/hooks/{key}", post(hook).layer(small))
        .route("/health", get(|| async { word(StatusCode::OK, "ok\n") }))
        .merge(own)
        .fallback(page)
        .layer(from_fn(every))
        .with_state(app)
}

/// For every request: nothing from another site, and the safe headers on the answer.
async fn every(request: Request, next: Next) -> Reply {
    let changes = !matches!(*request.method(), Method::GET | Method::HEAD);
    let hook = request.uri().path().starts_with("/hooks/");
    let mut r = if changes && !hook && !same_origin(request.headers()) {
        word(StatusCode::FORBIDDEN, "Wrong origin.\n")
    } else {
        next.run(request).await
    };
    guard(r.headers_mut());
    r
}

#[derive(Clone)]
struct Device(String);

async fn signed_in(State(app): Shared, mut request: Request, next: Next) -> Reply {
    match auth::device(&app.hub, request.headers()) {
        Some(id) => {
            request.extensions_mut().insert(Device(id));
            next.run(request).await
        }
        None => word(StatusCode::UNAUTHORIZED, "Sign in first.\n"),
    }
}

async fn page(
    State(app): Shared,
    method: Method,
    uri: axum::http::Uri,
    headers: HeaderMap,
) -> Reply {
    app.web.serve(&method, uri.path(), &headers).await
}

fn no(status: StatusCode, why: Fault) -> Reply {
    json(status, &why)
}

async fn hello(State(app): Shared, headers: HeaderMap) -> Reply {
    let setup = app.hub.store.setting("owner").is_ok_and(|o| o.is_none());
    let signed_in = auth::device(&app.hub, &headers).is_some();
    json(
        StatusCode::OK,
        &Hello {
            setup,
            signed_in,
            version: env!("CARGO_PKG_VERSION").into(),
            rights: app.hub.config.rights.mode.unwrap_or(RightsMode::Shielded),
            container: app.hub.config.rights.container,
        },
    )
}

fn welcome(app: &App, with: &SignIn, who: Visitor) -> Result<Reply, Fault> {
    welcome_as(app, with, who, None)
}

fn welcome_as(
    app: &App,
    with: &SignIn,
    who: Visitor,
    member: Option<&str>,
) -> Result<Reply, Fault> {
    let key = auth::sign_in_as(&app.hub, &with.device, member)?;
    if with.key {
        return Ok(json(StatusCode::OK, &DeviceKey { key }));
    }
    let cookie = auth::device_cookie(&key, who);
    let mut r = json(StatusCode::OK, &());
    r.headers_mut().insert(
        header::SET_COOKIE,
        HeaderValue::from_str(&cookie).expect("hex and fixed words"),
    );
    Ok(r)
}

async fn login(
    State(app): Shared,
    ConnectInfo(peer): Peer,
    headers: HeaderMap,
    Json(with): Json<SignIn>,
) -> Reply {
    let who = app.who(peer, &headers);
    if !app.logins.allow(who.address) {
        return no(StatusCode::TOO_MANY_REQUESTS, Fault::TooMany);
    }
    let _guard = app.hub.sessions.read().await;
    match auth::verify_login(&app.hub, &with.name, with.password.clone()).await {
        Ok(auth::LoginCheck::Owner) => {
            welcome(&app, &with, who).unwrap_or_else(|f| no(StatusCode::INTERNAL_SERVER_ERROR, f))
        }
        Ok(auth::LoginCheck::Member(m)) => welcome_as(&app, &with, who, Some(&m.id))
            .unwrap_or_else(|f| no(StatusCode::INTERNAL_SERVER_ERROR, f)),
        Ok(auth::LoginCheck::Denied) => no(StatusCode::UNAUTHORIZED, Fault::WrongPassword),
        Err(f) => no(StatusCode::INTERNAL_SERVER_ERROR, f),
    }
}

/// Creates a member account from an invitation and signs it in.
async fn join(
    State(app): Shared,
    ConnectInfo(peer): Peer,
    headers: HeaderMap,
    Json(with): Json<SignIn>,
) -> Reply {
    let who = app.who(peer, &headers);
    if !app.logins.allow(who.address) {
        return no(StatusCode::TOO_MANY_REQUESTS, Fault::TooMany);
    }
    let _guard = app.hub.sessions.write().await;
    let password = with.password.clone();
    match crate::members::create_from_invite(&app.hub, &with.code, &with.name, password).await {
        Ok(member) => welcome_as(&app, &with, who, Some(&member.id))
            .unwrap_or_else(|f| no(StatusCode::INTERNAL_SERVER_ERROR, f)),
        Err(Fault::WrongPassword | Fault::BadCode | Fault::Gone) => {
            no(StatusCode::UNAUTHORIZED, Fault::BadCode)
        }
        Err(Fault::WeakPassword) => no(StatusCode::BAD_REQUEST, Fault::WeakPassword),
        Err(f) => no(StatusCode::BAD_REQUEST, f),
    }
}

async fn setup(
    State(app): Shared,
    ConnectInfo(peer): Peer,
    headers: HeaderMap,
    Json(with): Json<SignIn>,
) -> Reply {
    let who = app.who(peer, &headers);
    if !app.logins.allow(who.address) {
        return no(StatusCode::TOO_MANY_REQUESTS, Fault::TooMany);
    }
    let done = async {
        match auth::setup_code(&app.hub) {
            Ok(Some(code)) if code == with.code.trim().to_lowercase() => {}
            Ok(Some(_)) => return Err(Fault::WrongPassword),
            _ => return Err(Fault::Gone),
        }
        let mode = with
            .mode
            .or(app.hub.config.rights.mode)
            .ok_or(Fault::Other("choose shielded or full rights".into()))?;
        let name = trimmed(&with.name, 60)?;
        let hash = auth::hash(with.password.clone()).await?;
        // Two at the same time: the first one is the owner.
        let _guard = app.hub.sessions.write().await;
        if !db(app.hub.store.claim_with_rights(&name, &hash, Some(mode)))? {
            return Err(Fault::Gone);
        }
        let _ = auth::setup_code(&app.hub);
        welcome(&app, &with, who)
    };
    done.await
        .unwrap_or_else(|f| no(StatusCode::BAD_REQUEST, f))
}

/// Signs in with a code that a signed-in device shows.
async fn pair(
    State(app): Shared,
    ConnectInfo(peer): Peer,
    headers: HeaderMap,
    Json(with): Json<SignIn>,
) -> Reply {
    let who = app.who(peer, &headers);
    if !app.logins.allow(who.address) {
        return no(StatusCode::TOO_MANY_REQUESTS, Fault::TooMany);
    }
    let _guard = app.hub.sessions.read().await;
    if let Err(f) = auth::use_pair_code(&app.hub, &with.code) {
        return no(StatusCode::UNAUTHORIZED, f);
    }
    welcome(&app, &with, who).unwrap_or_else(|f| no(StatusCode::INTERNAL_SERVER_ERROR, f))
}

async fn logout(State(app): Shared, ConnectInfo(peer): Peer, headers: HeaderMap) -> Reply {
    let _guard = app.hub.sessions.write().await;
    if let Some(id) = auth::device(&app.hub, &headers) {
        let is_owner = matches!(crate::members::for_device(&app.hub, &id), Ok(None));
        if let Err(f) = db(app.hub.store.drop_device(&id)) {
            return no(StatusCode::INTERNAL_SERVER_ERROR, f);
        }
        let mut live = app.hub.live();
        if is_owner {
            live.pairing = None;
        }
        live.close(|d| d == id);
    }
    let mut r = json(StatusCode::OK, &());
    let gone = auth::cookie("", 0, app.who(peer, &headers));
    r.headers_mut().insert(
        header::SET_COOKIE,
        HeaderValue::from_str(&gone).expect("fixed words"),
    );
    r
}

/// Another program starts a routine. The address itself is the secret.
async fn hook(
    State(app): Shared,
    ConnectInfo(peer): Peer,
    Path(key): Path<String>,
    headers: HeaderMap,
    data: Bytes,
) -> Reply {
    if !app.hooks.allow(app.who(peer, &headers).address) {
        return word(StatusCode::TOO_MANY_REQUESTS, "Too many.\n");
    }
    let list = app.hub.store.all::<Routine>().unwrap_or_default();
    let Some(r) = list
        .into_iter()
        .find(|r| r.on && r.when == When::Called && r.hook.as_deref() == Some(key.as_str()))
    else {
        return word(StatusCode::NOT_FOUND, "Not found.\n");
    };
    match app
        .hub
        .run_routine(r, Some(&String::from_utf8_lossy(&data)))
    {
        Ok(()) => word(StatusCode::ACCEPTED, "Started.\n"),
        Err(_) => word(StatusCode::INTERNAL_SERVER_ERROR, "Failed.\n"),
    }
}

// Files

#[derive(serde::Deserialize)]
struct Named {
    name: String,
    #[serde(default)]
    chat: String,
}

#[derive(serde::Deserialize)]
struct ImportAsk {
    kind: String,
}

fn owner_only(app: &App, device: &str) -> Result<(), Reply> {
    match crate::members::for_device(&app.hub, device) {
        Ok(None) => Ok(()),
        Ok(Some(_)) => Err(word(StatusCode::FORBIDDEN, "Not allowed.\n")),
        Err(Fault::Gone) => Err(word(StatusCode::UNAUTHORIZED, "Sign in first.\n")),
        Err(_) => Err(word(StatusCode::INTERNAL_SERVER_ERROR, "Failed.\n")),
    }
}

/// AG-UI protocol endpoint: one POST with RunAgentInput, one HTTP + SSE stream.
async fn agui_run(
    State(app): Shared,
    axum::Extension(Device(device)): axum::Extension<Device>,
    body: Bytes,
) -> Reply {
    let input: serde_json::Value = match serde_json::from_slice(&body) {
        Ok(value) => value,
        Err(_) => return word(StatusCode::BAD_REQUEST, "Invalid JSON.\n"),
    };
    crate::agui::run(app.hub.clone(), device, input).await
}

/// AG-UI capability discovery. The standard leaves retrieval to the implementation.
async fn agui_capabilities(
    State(app): Shared,
    axum::Extension(Device(device)): axum::Extension<Device>,
) -> Reply {
    if let Err(r) = owner_only(&app, &device) {
        return r;
    }
    crate::agui::capabilities(&app.hub)
}

/// Reads a SKILL.md or a zip and shows what is in it. Nothing is added or run here.
async fn skill_import(
    State(app): Shared,
    axum::Extension(Device(device)): axum::Extension<Device>,
    Query(with): Query<ImportAsk>,
    body: Bytes,
) -> Reply {
    if let Err(r) = owner_only(&app, &device) {
        return r;
    }
    match skills::preview_import(&with.kind, &body) {
        Ok(preview) => json(StatusCode::OK, &preview),
        Err(why) => no(StatusCode::BAD_REQUEST, Fault::Other(why)),
    }
}

/// Saves a file under the hash of what is in it. As long as bytes keep coming it may
/// take all the time it needs.
async fn upload(
    State(app): Shared,
    axum::Extension(Device(device)): axum::Extension<Device>,
    Query(with): Query<Named>,
    body: Body,
) -> Reply {
    let member = match crate::members::for_device(&app.hub, &device) {
        Ok(m) => m,
        Err(Fault::Gone) => return word(StatusCode::UNAUTHORIZED, "Sign in first.\n"),
        Err(_) => return word(StatusCode::INTERNAL_SERVER_ERROR, "Failed.\n"),
    };
    let owner = if let Some(m) = &member {
        if m.role != "member" {
            return word(StatusCode::FORBIDDEN, "Not allowed.\n");
        }
        let Some(chat) = db(app.hub.store.chat(&with.chat)).ok().flatten() else {
            return no(
                StatusCode::BAD_REQUEST,
                Fault::Other("member uploads need an own chat".into()),
            );
        };
        if !app.hub.member_can_chat(m, &chat) {
            return word(StatusCode::FORBIDDEN, "Not allowed.\n");
        }
        if let Err(f) = crate::members::check_files(&app.hub, &chat) {
            return no(StatusCode::FORBIDDEN, f);
        }
        Some((m.id.clone(), chat.id.clone()))
    } else {
        if !with.chat.is_empty()
            && let Some(chat) = db(app.hub.store.chat(&with.chat)).ok().flatten()
            && let Err(f) = crate::members::check_files(&app.hub, &chat)
        {
            return no(StatusCode::FORBIDDEN, f);
        }
        None
    };
    let pieces = body
        .into_data_stream()
        .map(|p| p.map_err(|e| e.to_string()));
    let owner_ref = owner.as_ref().map(|(m, c)| (m.as_str(), c.as_str()));
    match files::save_owned(&app.hub, &with.name, pieces, owner_ref).await {
        Ok(file) => json(StatusCode::OK, &file),
        Err(why) => {
            let status = match why {
                Fault::TooLong => StatusCode::PAYLOAD_TOO_LARGE,
                Fault::TooMany => StatusCode::TOO_MANY_REQUESTS,
                _ => StatusCode::BAD_REQUEST,
            };
            no(status, why)
        }
    }
}

/// Types that a browser may show. Anything else, such as a web page that an agent made,
/// is only saved: it would run with the rights of Smidvi.
fn shown(mime: &str) -> bool {
    matches!(
        mime,
        "image/png"
            | "image/jpeg"
            | "image/webp"
            | "image/gif"
            | "application/pdf"
            | "audio/mpeg"
            | "audio/wav"
            | "video/mp4"
            | "video/webm"
            | "video/quicktime"
    ) || mime.starts_with("text/plain")
}

async fn download(
    State(app): Shared,
    axum::Extension(Device(device)): axum::Extension<Device>,
    Path((id, name)): Path<(String, String)>,
    headers: HeaderMap,
) -> Reply {
    let gone = || word(StatusCode::NOT_FOUND, "Not found.\n");
    let member = match crate::members::for_device(&app.hub, &device) {
        Ok(m) => m,
        Err(Fault::Gone) => return word(StatusCode::UNAUTHORIZED, "Sign in first.\n"),
        Err(_) => return word(StatusCode::INTERNAL_SERVER_ERROR, "Failed.\n"),
    };
    let Ok(file_owner) = db(app.hub.store.file_owner(&id)) else {
        return gone();
    };
    if let Some(m) = &member {
        let Some((owner_member, chat_id)) = file_owner else {
            return gone();
        };
        if owner_member != m.id {
            return gone();
        }
        let Ok(Some(chat)) = db(app.hub.store.chat(&chat_id)) else {
            return gone();
        };
        if !app.hub.member_can_chat(m, &chat) {
            return gone();
        }
    } else if file_owner.is_some() {
        return gone();
    }
    let Ok(Some((size, stored_name, stored_mime))) = app.hub.store.file_meta(&id) else {
        return gone();
    };
    let Ok(mut file) = tokio::fs::File::open(app.hub.file_path(&id)).await else {
        return gone();
    };
    let tag = format!("\"{id}\"");
    if headers
        .get(header::IF_NONE_MATCH)
        .is_some_and(|v| v.as_bytes() == tag.as_bytes())
    {
        return reply(StatusCode::NOT_MODIFIED, "text/plain", "");
    }
    let fallback_mime = crate::web::mime_of(if stored_name.is_empty() {
        &name
    } else {
        &stored_name
    });
    let mime = if stored_mime.is_empty() {
        fallback_mime
    } else {
        stored_mime.as_str()
    };
    let range = headers
        .get(header::RANGE)
        .and_then(|v| v.to_str().ok())
        .and_then(|r| part(r, size as usize));
    let (status, from, long) = match range {
        Some(Err(())) => return word(StatusCode::RANGE_NOT_SATISFIABLE, ""),
        Some(Ok((from, to))) => (
            StatusCode::PARTIAL_CONTENT,
            from as u64,
            (to - from + 1) as u64,
        ),
        None => (StatusCode::OK, 0, size),
    };
    if from > 0 && file.seek(std::io::SeekFrom::Start(from)).await.is_err() {
        return gone();
    }
    let body = Body::from_stream(tokio_util::io::ReaderStream::with_capacity(
        file.take(long),
        64 << 10,
    ));
    let mut r = reply(status, mime, body);
    // A cached attachment would remain readable after signing out or removing a device.
    set(&mut r, header::CACHE_CONTROL, "private, no-store");
    set(&mut r, header::ACCEPT_RANGES, "bytes");
    // Even when a file gets opened by itself, it can do nothing.
    let policy = if mime == "application/pdf" {
        set(&mut r, header::X_FRAME_OPTIONS, "SAMEORIGIN");
        "default-src 'none'; frame-ancestors 'self'"
    } else {
        "default-src 'none'; style-src 'unsafe-inline'; sandbox; frame-ancestors 'none'"
    };
    set(&mut r, header::CONTENT_SECURITY_POLICY, policy);
    let how = if shown(mime) { "inline" } else { "attachment" };
    let h = r.headers_mut();
    h.insert(header::CONTENT_DISPOSITION, HeaderValue::from_static(how));
    h.insert(header::CONTENT_LENGTH, HeaderValue::from(long));
    h.insert(header::ETAG, HeaderValue::from_str(&tag).expect("a hash"));
    if status == StatusCode::PARTIAL_CONTENT {
        let range = format!("bytes {from}-{}/{size}", from + long - 1);
        h.insert(
            header::CONTENT_RANGE,
            HeaderValue::from_str(&range).expect("numbers"),
        );
    }
    r
}

// The app

async fn socket(
    State(app): Shared,
    axum::Extension(Device(device)): axum::Extension<Device>,
    headers: HeaderMap,
    up: WebSocketUpgrade,
) -> Reply {
    if !same_origin(&headers) {
        return word(StatusCode::FORBIDDEN, "Wrong origin.\n");
    }
    up.max_message_size(2 << 20)
        .on_upgrade(move |ws| talk(app, device, ws))
}

/// A phone that lost its connection says nothing. This is how long Smidvi waits for a sign.
const PING: Duration = Duration::from_secs(25);

async fn talk(app: Arc<App>, device: String, ws: WebSocket) {
    let (mut out, mut inn) = ws.split();
    let (id, mut lines, mut stopped) = {
        // Revocation may have completed between the HTTP check and the upgrade.
        let _guard = app.hub.sessions.read().await;
        if !app
            .hub
            .store
            .devices()
            .is_ok_and(|list| list.iter().any(|d| d.id == device))
        {
            return;
        }
        let member = match app.hub.member_for_device(&device) {
            Ok(m) => m,
            Err(_) => return,
        };
        app.hub.join(device.clone(), member)
    };
    let mut closing = app.closing.clone();
    let heard = Arc::new(std::sync::Mutex::new(Instant::now()));
    let writing = {
        let heard = heard.clone();
        async move {
            let mut ping = tokio::time::interval(PING);
            let mut access_changed = false;
            loop {
                let frame = tokio::select! {
                    biased;
                    _ = async { let _ = stopped.wait_for(|c| *c).await; } => {
                        access_changed = true;
                        None
                    }
                    line = lines.recv() => line.map(|l| Frame::Text(l.as_ref().into())),
                    _ = ping.tick() => {
                        if heard.lock().is_ok_and(|h| h.elapsed() > PING * 3) {
                            None
                        } else {
                            Some(Frame::Ping(Bytes::new()))
                        }
                    }
                    _ = closing.wait_for(|c| *c) => None,
                };
                let Some(frame) = frame else { break };
                // One that takes nothing any more must not hold its place for ever.
                let sending = tokio::time::timeout(PING, out.send(frame));
                tokio::select! {
                    biased;
                    _ = async { let _ = stopped.wait_for(|c| *c).await; } => {
                        access_changed = true;
                        break;
                    }
                    result = sending => match result {
                        Ok(Ok(())) => {}
                        _ => return,
                    },
                }
            }
            if access_changed || *stopped.borrow() {
                let close = CloseFrame {
                    code: 1008,
                    reason: "access changed".into(),
                };
                let _ = tokio::time::timeout(
                    Duration::from_secs(1),
                    out.send(Frame::Close(Some(close))),
                )
                .await;
            } else {
                let _ = tokio::time::timeout(Duration::from_secs(1), out.send(Frame::Close(None)))
                    .await;
            }
        }
    };
    let reading = async {
        while let Some(Ok(frame)) = inn.next().await {
            if let Ok(mut h) = heard.lock() {
                *h = Instant::now();
            }
            let Frame::Text(text) = frame else { continue };
            // An app from before an update can ask something that does not exist any more.
            let Ok(call) = serde_json::from_str::<Call>(&text) else {
                break;
            };
            if matches!(
                call.ask,
                Ask::Brain { .. }
                    | Ask::AccountModels { .. }
                    | Ask::CheckAccount { .. }
                    | Ask::AccountLimits { .. }
                    | Ask::SaveMailAccount { .. }
                    | Ask::Mail { .. }
                    | Ask::MailMessage { .. }
                    | Ask::MarkMail { .. }
                    | Ask::SendMail(..)
                    | Ask::MailToAgent { .. }
            ) {
                let (hub, device) = (app.hub.clone(), device.clone());
                tokio::spawn(async move { hub.handle(id, &device, call, &text).await });
            } else {
                app.hub.handle(id, &device, call, &text).await;
            }
        }
    };
    tokio::select! {
        _ = writing => {}
        _ = reading => {}
    }
    app.hub.leave(id);
}
