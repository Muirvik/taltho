#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
//! The Smidvi desktop app: a small native window with the web app, a local server
//! option, a tray icon and notifications for answers or permission questions.

mod autostart;
mod buildbox;
mod config;
mod local;
mod microphone;
mod programs;
mod updater;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde::Serialize;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, RunEvent, WebviewUrl, WebviewWindowBuilder, WindowEvent};
use tauri_plugin_notification::NotificationExt;
use url::Url;

use config::{DesktopConfig, t};
use local::LocalServer;

const LINK_SCRIPT: &str = r#"(function () {
  function outside(href) {
    try {
      var u = new URL(href, location.href);
      return (u.protocol === 'http:' || u.protocol === 'https:' || u.protocol === 'mailto:') && u.origin !== location.origin;
    } catch (e) { return false; }
  }
  document.addEventListener('click', function (e) {
    var a = e.target && e.target.closest ? e.target.closest('a') : null;
    if (!a || !a.href) return;
    if (outside(a.href)) {
      e.preventDefault();
      e.stopPropagation();
      window.location.href = a.href;
    }
  }, true);
  window.open = function (u) {
    if (u) { window.location.href = String(u); }
    return null;
  };
})();"#;

struct Inner {
    config: Option<DesktopConfig>,
    local: Option<LocalServer>,
    allowed_origin: Option<String>,
    allowed_login_origin: Option<String>,
    initial_target: Option<String>,
    wizard_url: String,
    startup_error: String,
    retry: bool,
    opening: bool,
    progress: String,
    quitting: bool,
    keep_tray: bool,
    update_running: bool,
    update_status: Option<updater::UpdateSnapshot>,
}

struct AppState {
    inner: Mutex<Inner>,
}

impl AppState {
    fn keep_tray(&self) -> bool {
        self.inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .keep_tray
    }
    fn quitting(&self) -> bool {
        self.inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .quitting
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct StateView {
    mode: String,
    url: String,
    rights: String,
    network: bool,
    keep_tray: bool,
    autostart: bool,
    lang: String,
    version: String,
    startup_error: String,
    retry: bool,
    opening: bool,
    progress: String,
    notify_text: bool,
    programs: Vec<programs::ProgramInfo>,
    docker: programs::DockerStatus,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ConnInfo {
    url: String,
    version: String,
    setup: bool,
    signed_in: bool,
    rights: String,
    needs_login: bool,
    login_domain: String,
    login_host: String,
    login_url: String,
}

fn origin_of(raw: &str) -> Option<String> {
    let url = Url::parse(raw).ok()?;
    if !matches!(url.scheme(), "http" | "https") {
        return None;
    }
    let origin = url.origin().ascii_serialization();
    (origin != "null").then_some(origin)
}

fn internal_url(url: &Url) -> bool {
    if url.scheme() == "tauri" {
        return true;
    }
    if matches!(url.scheme(), "http" | "https") && url.host_str() == Some("tauri.localhost") {
        return true;
    }
    matches!(url.scheme(), "about" | "data" | "blob")
}

fn external_allowed(url: &Url) -> bool {
    matches!(url.scheme(), "http" | "https" | "mailto")
}

fn notification_allowed_text(app: &AppHandle) -> bool {
    app.try_state::<AppState>().is_some_and(|state| {
        state
            .inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .config
            .as_ref()
            .is_some_and(|c| c.notify_text)
    })
}

fn show_notification(
    app: &AppHandle,
    question: bool,
    language: &str,
    agent: Option<&str>,
    text: Option<&str>,
    chat: Option<&str>,
) {
    let t = |nl: &'static str, en: &'static str| config::translated(language, nl, en);
    let who = agent.map(str::trim).filter(|w| !w.is_empty());
    let title = match (who, question) {
        (Some(who), true) => format!(
            "{who} {}",
            t("vraagt om toestemming", "asks for permission")
        ),
        (Some(who), false) => format!("{who} {}", t("heeft geantwoord", "answered")),
        (None, true) => t(
            "Smidvi vraagt om toestemming.",
            "Smidvi asks for your permission.",
        )
        .to_string(),
        (None, false) => t(
            "Smidvi heeft een nieuw antwoord.",
            "Smidvi has a new answer.",
        )
        .to_string(),
    };
    let body = if notification_allowed_text(app) {
        text.map(str::trim)
            .filter(|b| !b.is_empty())
            .map(|b| b.chars().take(300).collect::<String>())
    } else {
        None
    };
    let mut builder = app.notification().builder().title(&title);
    if let Some(body) = &body {
        builder = builder.body(body);
    }
    if let Some(chat) = chat.filter(|c| !c.trim().is_empty()) {
        builder = builder.extra("chat", chat.to_string());
    }
    if builder.show().is_err() {
        eprintln!("smidvi-desktop: could not show notification");
    }
}

/// A wizard choice travels only to the selected workspace. Keep existing
/// single-use fragments intact and never persist them in the desktop config.
fn with_language(url: &str, language: Option<&str>) -> String {
    match language {
        Some(lang @ ("nl" | "en" | "de" | "fr" | "es")) => {
            let separator = if url.contains('#') { '&' } else { '#' };
            format!("{url}{separator}desktop_lang={lang}")
        }
        _ => url.to_owned(),
    }
}

fn preview(url: &Url, enabled: bool) -> Option<String> {
    if !enabled || url.path() != "/answer" {
        return None;
    }
    url::form_urlencoded::parse(url.fragment()?.as_bytes())
        .find(|(k, _)| k == "text")
        .map(|(_, v)| v.chars().take(300).collect())
}

fn navigation_allowed(app: &AppHandle, url: &Url) -> bool {
    if internal_url(url) {
        return true;
    }
    if !matches!(url.scheme(), "http" | "https") {
        return false;
    }
    let state = app.state::<AppState>();
    let inner = state.inner.lock().unwrap_or_else(|e| e.into_inner());
    let origin = url.origin().ascii_serialization();
    inner.allowed_origin.as_deref() == Some(origin.as_str())
        || inner.allowed_login_origin.as_deref() == Some(origin.as_str())
}

fn navigate_window(app: &AppHandle, target: &str) -> Result<(), String> {
    let url = Url::parse(target).map_err(|e| e.to_string())?;
    let window = app
        .get_webview_window("main")
        .ok_or_else(|| t("Het venster ontbreekt.", "The window is missing.").to_string())?;
    window.navigate(url).map_err(|e| e.to_string())?;
    let _ = window.show();
    let _ = window.set_focus();
    Ok(())
}

fn open_chat(app: &AppHandle, chat: &str) {
    let base = {
        let state = app.state::<AppState>();
        let inner = state.inner.lock().unwrap_or_else(|e| e.into_inner());
        inner
            .config
            .as_ref()
            .map(|c| c.url.clone())
            .unwrap_or_default()
    };
    let base = if base.is_empty() {
        app.state::<AppState>()
            .inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .allowed_origin
            .clone()
            .unwrap_or_default()
    } else {
        base
    };
    if base.is_empty()
        || !chat
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return;
    }
    show_window(app);
    let _ = navigate_window(app, &format!("{base}/chat/{chat}"));
}

fn show_window(app: &AppHandle) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        if let Some(window) = handle.get_webview_window("main") {
            let _ = window.unminimize();
            let _ = window.show();
            let _ = window.set_focus();
        }
    });
}

fn open_wizard(app: &AppHandle) {
    let wizard = {
        let state = app.state::<AppState>();
        let mut inner = state.inner.lock().unwrap_or_else(|e| e.into_inner());
        // Opened on purpose, so nothing may lead away from this page by itself.
        inner.retry = false;
        inner.startup_error.clear();
        inner.wizard_url.clone()
    };
    let _ = navigate_window(app, &wizard);
}

fn stop_local(app: &AppHandle) {
    let server = {
        let state = app.state::<AppState>();
        let mut inner = state.inner.lock().unwrap_or_else(|e| e.into_inner());
        inner.local.take()
    };
    if let Some(mut server) = server {
        server.stop();
    }
}

pub(crate) fn quit_app(app: &AppHandle) {
    {
        let state = app.state::<AppState>();
        let mut inner = state.inner.lock().unwrap_or_else(|e| e.into_inner());
        inner.quitting = true;
    }
    stop_local(app);
    std::process::exit(0);
}

fn update_script(snapshot: &updater::UpdateSnapshot) -> Option<String> {
    let json = serde_json::to_string(snapshot).ok()?;
    Some(format!(
        "window.__SMIDVI_UPDATE_STATE__={json};window.dispatchEvent(new CustomEvent('smidvi-desktop-update',{{detail:window.__SMIDVI_UPDATE_STATE__}}));"
    ))
}

fn emit_update(app: &AppHandle, snapshot: updater::UpdateSnapshot) {
    if let Some(state) = app.try_state::<AppState>() {
        let mut inner = state.inner.lock().unwrap_or_else(|e| e.into_inner());
        inner.update_status = Some(snapshot.clone());
    }
    let Some(script) = update_script(&snapshot) else {
        return;
    };
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        if let Some(window) = handle.get_webview_window("main") {
            let _ = window.eval(&script);
        }
    });
}

fn start_desktop_update(app: AppHandle) {
    let kind = updater::self_update_kind();
    {
        let state = app.state::<AppState>();
        let mut inner = state.inner.lock().unwrap_or_else(|e| e.into_inner());
        if inner.update_running {
            return;
        }
        inner.update_running = true;
    }
    if kind.is_empty() {
        emit_update(
            &app,
            updater::snapshot(
                "error",
                "",
                None,
                "automatic updates are not available for this installation",
            ),
        );
        let state = app.state::<AppState>();
        state
            .inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .update_running = false;
        return;
    }
    let handle = app.clone();
    let result = updater::run(&handle, kind, |snap| emit_update(&handle, snap));
    if let Err(err) = result {
        let version = handle
            .try_state::<AppState>()
            .and_then(|state| {
                state
                    .inner
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .update_status
                    .as_ref()
                    .map(|s| s.version.clone())
            })
            .unwrap_or_default();
        emit_update(&handle, updater::snapshot("error", version, None, err));
    }
    if let Some(state) = handle.try_state::<AppState>() {
        state
            .inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .update_running = false;
    }
}

fn menu_action(app: &AppHandle, id: &str) {
    match id {
        "show" => show_window(app),
        "wizard" => open_wizard(app),
        "quit" => quit_app(app),
        _ => {}
    }
}

fn friendly_http_error(err: ureq::Error) -> String {
    let raw = err.to_string();
    let lower = raw.to_lowercase();
    if lower.contains("certificate") || lower.contains("unknown issuer") || lower.contains("tls") {
        return t(
            "Het beveiligingscertificaat van dit adres klopt niet. Smidvi slaat certificaatfouten nooit over.",
            "The security certificate of this address is not valid. Smidvi never skips certificate errors.",
        )
        .into();
    }
    if lower.contains("timed out") || lower.contains("timeout") {
        return t(
            "De server antwoordde niet op tijd.",
            "The server did not answer in time.",
        )
        .into();
    }
    t(
        "De server is niet bereikbaar. Controleer het adres.",
        "The server cannot be reached. Check the address.",
    )
    .into()
}

fn host_label(url: &Url) -> String {
    let host = url.host_str().unwrap_or("").to_string();
    let default = if url.scheme() == "https" { 443 } else { 80 };
    match url.port() {
        Some(port) if port != default => format!("{host}:{port}"),
        _ => host,
    }
}

fn login_conn(origin: &str, target: &Url) -> ConnInfo {
    ConnInfo {
        url: origin.to_string(),
        version: String::new(),
        setup: false,
        signed_in: false,
        rights: String::new(),
        needs_login: true,
        login_domain: target.origin().ascii_serialization(),
        login_host: host_label(target),
        login_url: target.to_string(),
    }
}

fn follow_get(
    agent: &ureq::Agent,
    origin: &str,
    path: &str,
) -> Result<Result<ureq::Response, ConnInfo>, String> {
    let mut url = Url::parse(&format!("{origin}{path}")).map_err(|e| e.to_string())?;
    for _ in 0..6 {
        let response = agent
            .get(url.as_str())
            .call()
            .map_err(friendly_http_error)?;
        let status = response.status();
        if (300..400).contains(&status) {
            let location = response.header("location").ok_or_else(|| {
                t(
                    "De server stuurt door zonder nieuw adres.",
                    "The server redirects without a new address.",
                )
                .to_string()
            })?;
            let next = url.join(location).map_err(|_| {
                t(
                    "De doorverwijzing van de server is niet geldig.",
                    "The redirect of the server is not valid.",
                )
                .to_string()
            })?;
            if !matches!(next.scheme(), "http" | "https") {
                return Err(t(
                    "De server stuurt naar een onveilig adres.",
                    "The server redirects to an unsafe address.",
                )
                .to_string());
            }
            if next.origin().ascii_serialization() != origin {
                return Ok(Err(login_conn(origin, &next)));
            }
            url = next;
            continue;
        }
        return Ok(Ok(response));
    }
    Err(t(
        "Te veel doorverwijzingen van de server.",
        "Too many redirects from the server.",
    )
    .to_string())
}

/// Splits a pairing link or an address with a separate code. A bare name gets
/// https, and an address in the own network http, because it has no certificate.
fn split_pair(raw: &str, code: &str) -> (String, String) {
    let (address, mut found) = match raw.trim().split_once("#pair=") {
        Some((a, c)) => (a.trim_end_matches('/'), clean_code(c)),
        None => (raw.trim(), String::new()),
    };
    if found.is_empty() {
        found = clean_code(code);
    }
    if address.is_empty() || address.contains("://") {
        return (address.into(), found);
    }
    let near = Url::parse(&format!("http://{address}")).is_ok_and(|u| match u.host() {
        Some(url::Host::Ipv4(ip)) => ip.is_private() || ip.is_loopback(),
        Some(url::Host::Ipv6(ip)) => ip.is_loopback() || ip.is_unique_local(),
        Some(url::Host::Domain(d)) => d == "localhost",
        None => false,
    });
    let scheme = if near { "http" } else { "https" };
    (format!("{scheme}://{address}"), found)
}

fn clean_code(raw: &str) -> String {
    raw.chars()
        .filter(char::is_ascii_alphanumeric)
        .take(16)
        .collect::<String>()
        .to_ascii_uppercase()
}

fn check_smidvi(raw: &str) -> Result<ConnInfo, String> {
    let text = raw.trim().trim_end_matches('/');
    if text.is_empty() {
        return Err(t("Vul een adres in.", "Enter an address.").into());
    }
    let url = Url::parse(text).map_err(|_| {
        t(
            "Vul een volledig adres in, bijvoorbeeld https://smidvi.example.com",
            "Enter a full address, for example https://smidvi.example.com",
        )
        .to_string()
    })?;
    if !matches!(url.scheme(), "http" | "https") {
        return Err(t(
            "Het adres moet met http:// of https:// beginnen.",
            "The address must start with http:// or https://",
        )
        .into());
    }
    if url.host_str().is_none() {
        return Err(t(
            "Het adres heeft geen servernaam.",
            "The address has no host name.",
        )
        .into());
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err(t(
            "Zet geen naam of wachtwoord in het adres.",
            "Do not put a user name or password in the address.",
        )
        .into());
    }
    if url.query().is_some() || url.fragment().is_some() {
        return Err(t(
            "Gebruik alleen het adres van Smidvi, zonder extra tekens.",
            "Use only the Smidvi address, without extra parts.",
        )
        .into());
    }
    if !matches!(url.path(), "" | "/") {
        return Err(t(
            "Gebruik alleen het adres van Smidvi, zonder pad.",
            "Use only the Smidvi address, without a path.",
        )
        .into());
    }
    let origin = url.origin().ascii_serialization();
    if origin == "null" {
        return Err(t("Het adres is niet geldig.", "The address is not valid.").into());
    }
    let connector = ureq::native_tls::TlsConnector::new().map_err(|e| e.to_string())?;
    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(6))
        .redirects(0)
        .tls_connector(std::sync::Arc::new(connector))
        .build();
    let health = match follow_get(&agent, &origin, "/health")? {
        Ok(response) => response,
        Err(login) => return Ok(login),
    };
    if health.status() != 200 {
        return Err(format!(
            "{} {}",
            t(
                "Smidvi antwoordt niet goed op /health. Status:",
                "Smidvi does not answer well on /health. Status:"
            ),
            health.status()
        ));
    }
    let hello = match follow_get(&agent, &origin, "/api/hello")? {
        Ok(response) => response,
        Err(login) => return Ok(login),
    };
    if hello.status() != 200 {
        return Err(format!(
            "{} {}",
            t(
                "Smidvi antwoordt niet goed op /api/hello. Status:",
                "Smidvi does not answer well on /api/hello. Status:"
            ),
            hello.status()
        ));
    }
    let value: serde_json::Value = hello.into_json().map_err(|_| {
        t(
            "Dit adres is geen Smidvi-server.",
            "This address is not a Smidvi server.",
        )
        .to_string()
    })?;
    let signed_in = value["signed_in"].as_bool().ok_or_else(|| {
        t(
            "Dit adres is geen Smidvi-server.",
            "This address is not a Smidvi server.",
        )
        .to_string()
    })?;
    let setup = value["setup"].as_bool().unwrap_or(false);
    let version = value["version"].as_str().unwrap_or("").to_string();
    let rights = value["rights"].as_str().unwrap_or("").to_string();
    Ok(ConnInfo {
        url: origin,
        version,
        setup,
        signed_in,
        rights,
        needs_login: false,
        login_domain: String::new(),
        login_host: String::new(),
        login_url: String::new(),
    })
}

/// Opens the address once a Smidvi answers there.
fn open_when_ready(app: &AppHandle, address: &str) -> Result<(), String> {
    let here = {
        let state = app.state::<AppState>();
        let inner = state.inner.lock().unwrap_or_else(|e| e.into_inner());
        inner.local.is_some()
    };
    // The server on this computer already answered when it started.
    if !here {
        check_smidvi(address)?;
    }
    navigate_window(app, address)
}

fn not_reached(address: &str, problem: &str) -> String {
    // A local setup URL may contain a private code in its fragment.
    let address = origin_of(address).unwrap_or_default();
    format!(
        "{} {address}. {problem} {}",
        t("Geen verbinding met", "No connection with"),
        t("Staat die computer aan?", "Is that computer on?",)
    )
}

fn update_config(app: &AppHandle, cfg: DesktopConfig) -> Result<(), String> {
    autostart::set(cfg.autostart)?;
    config::save(&cfg)?;
    let state = app.state::<AppState>();
    let mut inner = state.inner.lock().unwrap_or_else(|e| e.into_inner());
    inner.keep_tray = cfg.keep_tray;
    inner.allowed_origin = origin_of(&cfg.url);
    inner.allowed_login_origin = (!cfg.login_origin.is_empty()).then(|| cfg.login_origin.clone());
    inner.initial_target = Some(cfg.url.clone());
    inner.startup_error.clear();
    inner.retry = false;
    inner.config = Some(cfg);
    Ok(())
}

fn set_progress(app: &AppHandle, text: impl Into<String>) {
    if let Some(state) = app.try_state::<AppState>() {
        let mut inner = state.inner.lock().unwrap_or_else(|e| e.into_inner());
        inner.progress = text.into();
    }
}

// Keep native error messages and tray menu in sync with the local wizard.
#[tauri::command]
fn wizard_language(app: AppHandle, language: String) {
    config::set_language(&language);
    let chosen = config::language().to_string();
    if let Some(state) = app.try_state::<AppState>() {
        let mut inner = state.inner.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(cfg) = inner.config.as_mut()
            && cfg.lang != chosen
        {
            cfg.lang = chosen;
            let _ = config::save(cfg);
        }
    }
    if let Some(tray) = app.tray_by_id("main")
        && let Ok(menu) = tray_menu(&app)
    {
        let _ = tray.set_menu(Some(menu));
    }
}

#[tauri::command]
async fn desktop_state(app: AppHandle) -> StateView {
    let (
        mode,
        url,
        rights,
        network,
        keep_tray,
        autostart,
        lang,
        version,
        startup_error,
        retry,
        opening,
        progress,
        notify_text,
    ) = {
        let state = app.state::<AppState>();
        let inner = state.inner.lock().unwrap_or_else(|e| e.into_inner());
        let cfg = inner.config.clone().unwrap_or_default();
        (
            cfg.mode,
            cfg.url,
            cfg.rights,
            cfg.network,
            inner.keep_tray,
            autostart::is_enabled(),
            config::language().to_string(),
            app.package_info().version.to_string(),
            inner.startup_error.clone(),
            inner.retry,
            inner.opening,
            inner.progress.clone(),
            cfg.notify_text,
        )
    };
    let (programs, docker) =
        tauri::async_runtime::spawn_blocking(|| (programs::detect(), programs::docker_status()))
            .await
            .unwrap_or_else(|_| (Vec::new(), programs::docker_status()));
    StateView {
        mode,
        url,
        rights,
        network,
        keep_tray,
        autostart,
        lang,
        version,
        startup_error,
        retry,
        opening,
        progress,
        notify_text,
        programs,
        docker,
    }
}

#[tauri::command]
async fn test_connection(address: String) -> Result<ConnInfo, String> {
    tauri::async_runtime::spawn_blocking(move || check_smidvi(&split_pair(&address, "").0))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn choose_existing(
    app: AppHandle,
    address: String,
    code: String,
    keep_tray: bool,
    autostart: bool,
    allow_login: Option<String>,
    language: Option<String>,
) -> Result<ConnInfo, String> {
    let (address, code) = split_pair(&address, &code);
    let info = tauri::async_runtime::spawn_blocking(move || check_smidvi(&address))
        .await
        .map_err(|e| e.to_string())??;
    if info.needs_login && allow_login.as_deref() != Some(info.login_domain.as_str()) {
        return Err(format!(
            "{} {} {}",
            t(
                "Deze Smidvi stuurt naar het logindomein",
                "This Smidvi redirects to the login domain"
            ),
            info.login_host,
            t(
                "Bevestig eerst dit ene domein.",
                "Confirm this single domain first."
            )
        ));
    }
    stop_local(&app);
    let notify_text = {
        let state = app.state::<AppState>();
        let inner = state.inner.lock().unwrap_or_else(|e| e.into_inner());
        inner
            .config
            .as_ref()
            .is_some_and(|c| c.notify_text && c.mode == "existing" && c.url == info.url)
    };
    let cfg = DesktopConfig {
        mode: "existing".into(),
        url: info.url.clone(),
        rights: String::new(),
        keep_tray,
        autostart,
        login_origin: if info.needs_login {
            info.login_domain.clone()
        } else {
            String::new()
        },
        notify_text,
        ..Default::default()
    };
    update_config(&app, cfg)?;
    // The code goes along once and is never saved.
    let target = if code.is_empty() {
        format!("{}/", info.url)
    } else {
        format!("{}/#pair={code}", info.url)
    };
    navigate_window(&app, &with_language(&target, language.as_deref()))?;
    Ok(info)
}

#[tauri::command]
async fn choose_local(
    app: AppHandle,
    rights: String,
    network: bool,
    keep_tray: bool,
    autostart: bool,
    language: Option<String>,
) -> Result<(), String> {
    if rights != "full" && rights != "shielded" {
        return Err(t(
            "Kies volledige rechten of afgeschermd.",
            "Choose full rights or shielded.",
        )
        .into());
    }
    set_progress(
        &app,
        t("Smidvi start: controleren", "Starting Smidvi: checking"),
    );
    if rights == "shielded" {
        let docker = tauri::async_runtime::spawn_blocking(programs::docker_status)
            .await
            .map_err(|e| e.to_string())?;
        if !docker.available || !docker.image {
            set_progress(&app, "");
            return Err(docker.explanation());
        }
    }
    stop_local(&app);
    let (notify_text, preferred) = {
        let state = app.state::<AppState>();
        let inner = state.inner.lock().unwrap_or_else(|e| e.into_inner());
        (
            inner
                .config
                .as_ref()
                .is_some_and(|c| c.notify_text && c.mode == "local"),
            inner.config.as_ref().map(|c| c.port).unwrap_or(0),
        )
    };
    let app_for_progress = app.clone();
    let rights_for_start = rights.clone();
    let started = tauri::async_runtime::spawn_blocking(move || {
        let detected = if rights_for_start == "shielded" {
            programs::box_programs()
        } else {
            programs::detect()
        };
        local::start(&rights_for_start, &detected, preferred, network, |text| {
            set_progress(&app_for_progress, text);
        })
    })
    .await
    .map_err(|e| e.to_string())?;
    let server = match started {
        Ok(server) => server,
        Err(e) => {
            set_progress(&app, "");
            return Err(e);
        }
    };
    let url = server.url.clone();
    let port = server.port;
    let cfg = DesktopConfig {
        mode: "local".into(),
        url: origin_of(&url).unwrap_or_default(),
        rights,
        network,
        keep_tray,
        autostart,
        port,
        notify_text,
        ..Default::default()
    };
    if let Err(e) = autostart::set(cfg.autostart) {
        let mut server = server;
        server.stop();
        set_progress(&app, "");
        return Err(e);
    }
    if let Err(e) = config::save(&cfg) {
        let mut server = server;
        server.stop();
        set_progress(&app, "");
        return Err(e);
    }
    {
        let state = app.state::<AppState>();
        let mut inner = state.inner.lock().unwrap_or_else(|e| e.into_inner());
        inner.config = Some(cfg);
        inner.local = Some(server);
        inner.allowed_origin = origin_of(&url);
        inner.allowed_login_origin = None;
        inner.initial_target = Some(url.clone());
        inner.keep_tray = keep_tray;
        inner.startup_error.clear();
        inner.progress = String::new();
    }
    navigate_window(&app, &with_language(&url, language.as_deref()))
}

#[tauri::command]
async fn prepare_shielded(app: AppHandle) -> Result<(), String> {
    if cfg!(windows) {
        return Err(t(
            "Afgeschermd draaien op Windows is nog niet getest met Docker Desktop.",
            "Shielded mode on Windows has not been tested with Docker Desktop.",
        )
        .into());
    }
    if cfg!(target_os = "macos") {
        return Err(t(
            "Afgeschermd draaien op macOS is nog niet getest met Docker Desktop.",
            "Shielded mode on macOS has not been tested with Docker Desktop.",
        )
        .into());
    }
    let app_for_progress = app.clone();
    let result = tauri::async_runtime::spawn_blocking(move || {
        buildbox::prepare_shielded(|text| set_progress(&app_for_progress, text))
    })
    .await
    .map_err(|e| e.to_string())?;
    match result {
        Ok(()) => {
            set_progress(&app, "");
            Ok(())
        }
        Err(e) => {
            set_progress(&app, "");
            Err(e)
        }
    }
}

/// The start screen asks this while the saved Smidvi does not answer.
#[tauri::command]
async fn open_saved(app: AppHandle) -> Result<(), String> {
    let url = {
        let state = app.state::<AppState>();
        let inner = state.inner.lock().unwrap_or_else(|e| e.into_inner());
        inner
            .config
            .as_ref()
            .filter(|c| inner.retry && c.mode == "existing")
            .map(|c| c.url.clone())
    }
    .ok_or("nothing to open")?;
    let handle = app.clone();
    let address = url.clone();
    tauri::async_runtime::spawn_blocking(move || check_smidvi(&address))
        .await
        .map_err(|e| e.to_string())??;
    {
        let state = handle.state::<AppState>();
        let mut inner = state.inner.lock().unwrap_or_else(|e| e.into_inner());
        if !inner.retry {
            return Err("stopped".into());
        }
        inner.retry = false;
        inner.startup_error.clear();
    }
    navigate_window(&handle, &url)
}

/// The user is busy on the start screen, so the page stays where it is.
#[tauri::command]
fn stop_retry(app: AppHandle) {
    let state = app.state::<AppState>();
    let mut inner = state.inner.lock().unwrap_or_else(|e| e.into_inner());
    inner.retry = false;
}

#[tauri::command]
fn show_wizard(app: AppHandle) {
    open_wizard(&app);
}

fn startup(app: &tauri::App) {
    let state = app.state::<AppState>();
    let mut saved = {
        let inner = state.inner.lock().unwrap_or_else(|e| e.into_inner());
        inner.config.clone()
    };
    let mut initial_target = None;
    let mut allowed_origin = None;
    let mut local = None;
    let mut startup_error = {
        let inner = state.inner.lock().unwrap_or_else(|e| e.into_inner());
        inner.startup_error.clone()
    };
    if let Some(cfg) = &saved {
        if cfg.mode == "local" {
            let rights = if cfg.rights == "shielded" {
                "shielded"
            } else {
                "full"
            };
            let detected = if rights == "shielded" {
                programs::box_programs()
            } else {
                programs::detect()
            };
            let preferred = saved.as_ref().map(|c| c.port).unwrap_or(0);
            match local::start(rights, &detected, preferred, cfg.network, |_| {}) {
                Ok(server) => {
                    initial_target = Some(server.url.clone());
                    allowed_origin = origin_of(&server.url);
                    if let Some(current) = &mut saved
                        && let Some(origin) = &allowed_origin
                    {
                        current.url = origin.clone();
                        current.port = server.port;
                        let _ = config::save(current);
                    }
                    local = Some(server);
                }
                Err(e) => {
                    startup_error = e;
                    saved = None;
                }
            }
        } else if cfg.mode == "existing" {
            if let Some(origin) = origin_of(&cfg.url) {
                initial_target = Some(cfg.url.clone());
                allowed_origin = Some(origin);
            } else {
                startup_error = t(
                    "Het bewaarde adres is niet geldig.",
                    "The saved address is not valid.",
                )
                .into();
                saved = None;
            }
        }
    }
    let mut inner = state.inner.lock().unwrap_or_else(|e| e.into_inner());
    inner.keep_tray = saved.as_ref().is_some_and(|c| c.keep_tray);
    inner.config = saved;
    inner.local = local;
    inner.allowed_login_origin = inner
        .config
        .as_ref()
        .map(|c| c.login_origin.clone())
        .filter(|v| !v.is_empty());
    inner.allowed_origin = allowed_origin;
    inner.opening = initial_target.is_some();
    inner.initial_target = initial_target;
    inner.startup_error = startup_error;
    inner.progress.clear();
}

fn desktop_init_script(notify_text: bool) -> String {
    let lang = config::language();
    let kind = updater::self_update_kind();
    let version = env!("CARGO_PKG_VERSION");
    let q = |text: &str| serde_json::to_string(text).unwrap_or_else(|_| "\"\"".into());
    format!(
        "(function(){{window.__SMIDVI_DESKTOP__=true;window.__SMIDVI_DESKTOP_LANG__={};window.__SMIDVI_DESKTOP_NOTIFY_TEXT__={notify_text};window.__SMIDVI_DESKTOP_SELF_UPDATE__={};window.__SMIDVI_DESKTOP_VERSION__={};}})();",
        q(lang),
        q(kind),
        q(version),
    )
}

fn create_window(app: &tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let handle = app.handle().clone();
    let minimized = std::env::args().any(|a| a == "--minimized");
    let notify_text = {
        let state = app.state::<AppState>();
        let inner = state.inner.lock().unwrap_or_else(|e| e.into_inner());
        inner.config.as_ref().is_some_and(|c| c.notify_text)
    };
    let first_load = Arc::new(AtomicBool::new(false));
    let load_handle = handle.clone();
    let workspace = Arc::new(AtomicBool::new(false));
    let loading_workspace = workspace.clone();
    let current_origin = Arc::new(Mutex::new(None::<String>));
    let load_origin = current_origin.clone();
    let nav_origin = current_origin.clone();
    let builder = WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
        .title("Smidvi")
        .background_color(tauri::webview::Color(19, 17, 22, 255))
        .inner_size(1280.0, 820.0)
        .min_inner_size(640.0, 480.0)
        .visible(!minimized)
        .initialization_script(LINK_SCRIPT)
        .initialization_script(desktop_init_script(notify_text))
        .on_page_load(move |webview, payload| {
            let page_origin = origin_of(payload.url().as_str());
            *load_origin.lock().unwrap_or_else(|e| e.into_inner()) = page_origin.clone();
            let here = load_handle.try_state::<AppState>().is_some_and(|state| {
                let inner = state.inner.lock().unwrap_or_else(|e| e.into_inner());
                inner.allowed_origin.is_some() && inner.allowed_origin == page_origin
            });
            loading_workspace.store(here, Ordering::SeqCst);
            if here && payload.event() == tauri::webview::PageLoadEvent::Finished {
                let enabled = notification_allowed_text(&load_handle);
                let _ = webview.eval(format!("window.__SMIDVI_DESKTOP_NOTIFY_TEXT__={enabled}"));
                let status = load_handle.try_state::<AppState>().and_then(|state| {
                    state
                        .inner
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .update_status
                        .clone()
                });
                if let Some(status) = status
                    && let Some(script) = update_script(&status)
                {
                    let _ = webview.eval(&script);
                }
            }
            if payload.event() == tauri::webview::PageLoadEvent::Finished
                && !first_load.swap(true, Ordering::SeqCst)
            {
                let start_url = webview
                    .url()
                    .map(|u| u.to_string())
                    .unwrap_or_else(|_| "tauri://localhost/index.html".into());
                if let Some(state) = load_handle.try_state::<AppState>() {
                    let mut inner = state.inner.lock().unwrap_or_else(|e| e.into_inner());
                    inner.wizard_url = start_url;
                }
                let app = load_handle.clone();
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_millis(40));
                    let target = {
                        let state = app.state::<AppState>();
                        let mut inner = state.inner.lock().unwrap_or_else(|e| e.into_inner());
                        inner.initial_target.take()
                    };
                    let Some(target) = target else { return };
                    let opened = open_when_ready(&app, &target);
                    app.state::<AppState>()
                        .inner
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .opening = false;
                    let Err(problem) = opened else { return };
                    // A dead address would leave a bare error page. Show the
                    // start screen with the reason, and keep trying from there.
                    let wizard = {
                        let state = app.state::<AppState>();
                        let mut inner = state.inner.lock().unwrap_or_else(|e| e.into_inner());
                        inner.startup_error = not_reached(&target, &problem);
                        inner.retry = inner.config.as_ref().is_some_and(|c| c.mode == "existing");
                        inner.wizard_url.clone()
                    };
                    let _ = navigate_window(&app, &wizard);
                });
            }
        })
        .on_navigation(move |url| {
            if url.host_str() == Some("smidvi-notify.invalid") {
                if !workspace.load(Ordering::SeqCst) {
                    return false;
                }
                let path = url.path().trim_matches('/');
                if path == "wizard" {
                    let app = handle.clone();
                    std::thread::spawn(move || {
                        std::thread::sleep(Duration::from_millis(60));
                        open_wizard(&app);
                    });
                    return false;
                }
                if path == "setting/notify_text" {
                    let value = url
                        .query_pairs()
                        .find(|(k, _)| k == "value")
                        .is_some_and(|(_, v)| v == "1");
                    if let Some(state) = handle.try_state::<AppState>() {
                        let mut inner = state.inner.lock().unwrap_or_else(|e| e.into_inner());
                        if let Some(cfg) = inner.config.as_mut() {
                            cfg.notify_text = value;
                            let _ = config::save(cfg);
                        }
                    }
                    return false;
                }
                if path == "update" {
                    let app = handle.clone();
                    std::thread::spawn(move || start_desktop_update(app));
                    return false;
                }
                let away = handle.get_webview_window("main").is_none_or(|w| {
                    !w.is_visible().unwrap_or(true) || !w.is_focused().unwrap_or(false)
                });
                if away && matches!(path, "answer" | "question") {
                    let param = |key: &str| {
                        url.query_pairs()
                            .find(|(k, _)| k == key)
                            .map(|(_, v)| v.to_string())
                            .unwrap_or_default()
                    };
                    let name = param("name");
                    let chat = param("chat");
                    let text = preview(url, notification_allowed_text(&handle));
                    show_notification(
                        &handle,
                        path == "question",
                        &param("lang"),
                        (!name.is_empty()).then_some(name.as_str()),
                        text.as_deref(),
                        (!chat.is_empty()).then_some(chat.as_str()),
                    );
                }
                return false;
            }
            if navigation_allowed(&handle, url) {
                let next_origin = origin_of(url.as_str());
                // The old page still runs until the new one loads. So only take
                // rights away here; on_page_load gives them to the page that came.
                let mut current = nav_origin.lock().unwrap_or_else(|e| e.into_inner());
                if *current != next_origin {
                    *current = None;
                }
                drop(current);
                let still_workspace = handle.try_state::<AppState>().is_some_and(|state| {
                    let inner = state.inner.lock().unwrap_or_else(|e| e.into_inner());
                    inner.allowed_origin.is_some() && inner.allowed_origin == next_origin
                });
                if !still_workspace {
                    workspace.store(false, Ordering::SeqCst);
                }
                true
            } else {
                if external_allowed(url) {
                    let target = url.as_str().to_string();
                    std::thread::spawn(move || {
                        let _ = open::that(target);
                    });
                }
                false
            }
        });
    #[cfg(not(target_os = "linux"))]
    let builder = {
        let perm_handle = app.handle().clone();
        let perm_origin = current_origin.clone();
        builder.on_permission_request(move |_webview, kind| {
            let page_origin = perm_origin
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .clone();
            let allowed = perm_handle.try_state::<AppState>().and_then(|state| {
                state
                    .inner
                    .lock()
                    .ok()
                    .and_then(|inner| inner.allowed_origin.clone())
            });
            microphone::decision(kind, page_origin.as_deref(), allowed.as_deref())
        })
    };
    let window = builder.build()?;
    #[cfg(target_os = "linux")]
    {
        let app = app.handle().clone();
        window.with_webview(move |platform| microphone::install(platform.inner(), app))?;
    }
    fit_to_screen(&window);
    Ok(())
}

/// The window size that fits in the free part of the screen, in logical pixels.
/// The margin leaves room for the title bar and borders.
fn fitting_size(work_width: f64, work_height: f64) -> (f64, f64) {
    (
        (work_width - 32.0).clamp(640.0, 1280.0),
        (work_height - 64.0).clamp(480.0, 820.0),
    )
}

/// Small laptops (or a large text scale) have less room than the default size:
/// without this the message box ends up behind the taskbar.
fn fit_to_screen(window: &tauri::WebviewWindow) {
    let Ok(Some(monitor)) = window.primary_monitor() else {
        return;
    };
    let scale = monitor.scale_factor();
    let area = monitor.work_area();
    let room: tauri::LogicalSize<f64> = area.size.to_logical(scale);
    let (width, height) = fitting_size(room.width, room.height);
    if (width, height) == (1280.0, 820.0) {
        return;
    }
    let _ = window.set_size(tauri::LogicalSize::new(width, height));
    let x = f64::from(area.position.x) / scale + (room.width - width) / 2.0;
    let y = f64::from(area.position.y) / scale + 8.0;
    let _ = window.set_position(tauri::LogicalPosition::new(x, y));
}

fn tray_menu<R: tauri::Runtime, M: tauri::Manager<R>>(
    app: &M,
) -> Result<Menu<R>, Box<dyn std::error::Error>> {
    let show = MenuItem::with_id(
        app,
        "show",
        t("Smidvi tonen", "Show Smidvi"),
        true,
        None::<&str>,
    )?;
    let wizard = MenuItem::with_id(
        app,
        "wizard",
        t("Verbinding wijzigen...", "Change connection..."),
        true,
        None::<&str>,
    )?;
    let quit = MenuItem::with_id(app, "quit", t("Afsluiten", "Quit"), true, None::<&str>)?;
    let sep = PredefinedMenuItem::separator(app)?;
    Ok(Menu::with_items(app, &[&show, &wizard, &sep, &quit])?)
}

fn create_tray(app: &tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let menu = tray_menu(app)?;
    let mut builder = TrayIconBuilder::with_id("main")
        .menu(&menu)
        .tooltip("Smidvi")
        .on_menu_event(|app, event| menu_action(app, event.id.as_ref()))
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_window(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    Ok(())
}

fn main() {
    let saved = config::load();
    if let Some(lang) = saved
        .as_ref()
        .map(|c| c.lang.as_str())
        .filter(|s| !s.is_empty())
    {
        config::set_language(lang);
    }
    let keep_tray = saved.as_ref().is_some_and(|c| c.keep_tray);
    let state = AppState {
        inner: Mutex::new(Inner {
            config: saved,
            local: None,
            allowed_origin: None,
            allowed_login_origin: None,
            initial_target: None,
            wizard_url: String::new(),
            startup_error: String::new(),
            retry: false,
            opening: false,
            progress: String::new(),
            quitting: false,
            keep_tray,
            update_running: false,
            update_status: None,
        }),
    };
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            show_window(app);
        }))
        .plugin(tauri_plugin_notification::init())
        .manage(state)
        .invoke_handler(tauri::generate_handler![
            desktop_state,
            wizard_language,
            test_connection,
            choose_existing,
            choose_local,
            prepare_shielded,
            show_wizard,
            open_saved,
            stop_retry
        ])
        .setup(|app| {
            startup(app);
            create_tray(app)?;
            create_window(app)?;
            let action_app = app.handle().clone();
            let _ = app.notification().on_action(move |action| {
                if matches!(action.action_id(), "tap" | "default" | "Open") {
                    let chat = action
                        .notification()
                        .and_then(|n| n.extra().get("chat"))
                        .and_then(|v| v.as_str())
                        .map(str::to_string);
                    if let Some(chat) = chat {
                        open_chat(&action_app, &chat);
                    }
                }
            });
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                let app = window.app_handle();
                let state = app.state::<AppState>();
                if state.keep_tray() && !state.quitting() {
                    api.prevent_close();
                    let _ = window.hide();
                } else {
                    api.prevent_close();
                    quit_app(app);
                }
            }
        })
        .build(tauri::generate_context!())
        .expect("Smidvi desktop could not start");
    app.run(|app_handle, event| match event {
        RunEvent::Exit => stop_local(app_handle),
        #[cfg(target_os = "macos")]
        RunEvent::Reopen {
            has_visible_windows: false,
            ..
        } => show_window(app_handle),
        _ => {}
    });
}

#[cfg(test)]
mod window_tests {
    use super::{Url, fitting_size, preview, split_pair, with_language};

    #[test]
    fn wizard_language_preserves_setup_and_pairing() {
        for url in [
            "https://example.test/#pair=DEMO",
            "http://localhost/#code=demo&rights=shielded",
        ] {
            assert_eq!(
                with_language(url, Some("nl")),
                format!("{url}&desktop_lang=nl")
            );
            assert_eq!(with_language(url, None), url);
        }
        assert_eq!(
            with_language("https://example.test/", Some("en")),
            "https://example.test/#desktop_lang=en"
        );
    }

    #[test]
    fn recovery_never_echoes_a_setup_link() {
        let message = super::not_reached("http://localhost:9000/#code=example", "offline");
        assert!(message.contains("localhost:9000"));
        assert!(!message.contains("example"));
    }

    #[test]
    fn previews_require_opt_in_and_an_answer() {
        let mut url =
            Url::parse("https://smidvi-notify.invalid/answer?text=ignored#text=sample%20reply")
                .unwrap();
        assert_eq!(preview(&url, false), None);
        assert_eq!(preview(&url, true).as_deref(), Some("sample reply"));
        url.set_path("/question");
        assert_eq!(preview(&url, true), None);
    }

    #[test]
    fn a_pairing_link_becomes_an_address_and_a_code() {
        let pair = |a: &str, c: &str| {
            let (a, c) = split_pair(a, c);
            format!("{a} {c}")
        };
        let link = "https://smidvi.example.com/#pair=abcd-2345";
        assert_eq!(pair(link, ""), "https://smidvi.example.com ABCD2345");
        assert_eq!(
            pair(" smidvi.example.com ", "ABCD 2345"),
            "https://smidvi.example.com ABCD2345"
        );
        assert_eq!(pair("192.168.1.20:8790", ""), "http://192.168.1.20:8790 ");
        assert_eq!(pair("localhost:8790", ""), "http://localhost:8790 ");
        assert_eq!(pair("8.8.8.8", ""), "https://8.8.8.8 ");
        assert_eq!(pair("", "ABCD-2345"), " ABCD2345");
    }

    #[test]
    fn the_start_page_plays_the_same_show_as_the_web_app() {
        for (web, desktop) in [
            (
                include_str!("../../web/static/awaken.js"),
                include_str!("../dist/awaken.js"),
            ),
            (
                include_str!("../../web/static/boot.js"),
                include_str!("../dist/boot.js"),
            ),
        ] {
            assert!(web == desktop, "copy web/static to desktop/dist again");
        }
    }

    #[test]
    fn window_fits_small_and_large_screens() {
        assert_eq!(fitting_size(2560.0, 1392.0), (1280.0, 820.0));
        assert_eq!(fitting_size(1280.0, 752.0), (1248.0, 688.0));
        assert_eq!(fitting_size(1093.0, 566.0), (1061.0, 502.0));
        assert_eq!(fitting_size(500.0, 300.0), (640.0, 480.0));
    }
}
