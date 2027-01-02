//! Version check for Smidvi. It reads one small manifest and never downloads or installs.

use std::io::Read;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

static CHECKING: AtomicBool = AtomicBool::new(false);

use smidvi_shared::*;

use crate::clock;
use crate::hub::{Hub, db};

const DEFAULT_URL: &str = "https://api.github.com/repos/Muirvik/smidvi/releases/latest";

fn now() -> Time {
    clock::now()
}

pub fn source(hub: &Hub) -> String {
    hub.config
        .updates
        .url
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(DEFAULT_URL)
        .to_string()
}

/// Allows https anywhere, or plain http only on loopback for a local mirror or test.
fn safe_url(raw: &str) -> Result<String, String> {
    let url = url::Url::parse(raw).map_err(|_| "update url is not valid".to_string())?;
    if !url.username().is_empty() || url.password().is_some() {
        return Err("update url must not contain credentials".into());
    }
    let host = url.host_str().ok_or("update url has no host")?;
    match url.scheme() {
        "https" => {}
        "http" if matches!(host, "127.0.0.1" | "localhost") => {}
        _ => return Err("update url must be https or a loopback mirror".into()),
    }
    if url.path().contains(char::is_control) {
        return Err("update url is not valid".into());
    }
    Ok(url.to_string())
}

/// Four numbers, release stage (0 = prerelease, 1 = final/post-release), and revision.
/// `0.3.1-r2` and `0.3.1-linux.2` come after `0.3.1`; `0.10.1-rc1` comes before `0.10.1`.
fn version_parts(text: &str) -> Vec<u64> {
    let raw = text.trim().trim_start_matches('v');
    let raw = raw.split('+').next().unwrap_or("");
    let (main, extra) = raw.split_once('-').unwrap_or((raw, ""));
    let mut parts: Vec<u64> = main
        .split('.')
        .take(4)
        .map(|p| p.parse::<u64>().unwrap_or(0))
        .collect();
    parts.resize(4, 0);
    let lower = extra.to_ascii_lowercase();
    let prerelease = !lower.is_empty()
        && ["alpha", "beta", "rc", "pre", "dev"]
            .iter()
            .any(|k| lower.starts_with(k) || lower.contains(&format!(".{k}")));
    parts.push(if prerelease { 0 } else { 1 });
    parts.push(revision(extra));
    parts
}

/// The number at the end of a release suffix such as `r2` or `linux.2`; 0 when there is none.
fn revision(extra: &str) -> u64 {
    let digits: String = extra
        .chars()
        .rev()
        .take_while(char::is_ascii_digit)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    digits.parse().unwrap_or(0)
}

fn newer(latest: &str, current: &str) -> bool {
    version_parts(latest) > version_parts(current)
}

pub fn compare(latest: &str, current: &str) -> bool {
    let a = latest.trim().trim_start_matches('v');
    if a.is_empty() || !a.chars().next().is_some_and(|c| c.is_ascii_digit()) {
        return false;
    }
    newer(a, current)
}

struct Checked {
    latest: String,
    available: bool,
    release_url: String,
}

fn fetch(url: &str) -> Result<Checked, String> {
    let safe = safe_url(url)?;
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(3))
        .timeout(Duration::from_secs(4))
        .redirects(0)
        .user_agent(concat!("smidvi/", env!("CARGO_PKG_VERSION")))
        .build();
    let resp = agent
        .get(&safe)
        .call()
        .map_err(|e| format!("update check failed: {e}"))?;
    if !(200..300).contains(&resp.status()) {
        return Err(format!("update server answered {}", resp.status()));
    }
    let mut buf = Vec::new();
    resp.into_reader()
        .take(256 * 1024 + 1)
        .read_to_end(&mut buf)
        .map_err(|e| format!("update response could not be read: {e}"))?;
    if buf.len() > 256 * 1024 {
        return Err("update response is too large".into());
    }
    let value: serde_json::Value =
        serde_json::from_slice(&buf).map_err(|_| "update response is not JSON".to_string())?;
    let latest = value["tag_name"]
        .as_str()
        .or_else(|| value["version"].as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or("update response has no version")?
        .trim_start_matches('v')
        .to_string();
    if latest.chars().count() > 60 || latest.chars().any(char::is_control) {
        return Err("update version is not valid".into());
    }
    let release_url = value["html_url"]
        .as_str()
        .map(str::trim)
        .and_then(|s| url::Url::parse(s).ok())
        .filter(|u| u.scheme() == "https" && u.username().is_empty() && u.password().is_none())
        .map(|u| u.to_string())
        .unwrap_or_default();
    let current = env!("CARGO_PKG_VERSION");
    Ok(Checked {
        available: compare(&latest, current),
        latest,
        release_url,
    })
}

fn store_result(hub: &Hub, result: Result<Checked, String>) {
    let at = now();
    let _ = hub.store.set("update_checked_at", Some(&at.to_string()));
    match result {
        Ok(c) => {
            let _ = hub.store.set("update_latest_version", Some(&c.latest));
            let _ = hub.store.set(
                "update_available",
                Some(if c.available { "true" } else { "false" }),
            );
            let _ = hub.store.set("update_check_error", None);
            let _ = hub.store.set("update_release_url", Some(&c.release_url));
            let _ = crate::settings::audit(
                hub,
                "updates.check",
                "updates",
                &format!("checked at {at}"),
                &format!(
                    "latest {}; update available {}; no download or install",
                    c.latest, c.available
                ),
            );
        }
        Err(err) => {
            let _ = hub.store.set("update_latest_version", None);
            let _ = hub.store.set("update_available", Some("false"));
            let _ = hub.store.set("update_check_error", Some(&err));
            let _ = hub.store.set("update_release_url", None);
            let _ = crate::settings::audit(
                hub,
                "updates.check_failed",
                "updates",
                &format!("checked at {at}"),
                &err.chars().take(160).collect::<String>(),
            );
        }
    }
}

/// Performs one update check synchronously. Network errors are stored, not returned as a fault.
pub fn check_blocking(hub: &Hub) -> Result<(), Fault> {
    let url = source(hub);
    let result = fetch(&url);
    store_result(hub, result);
    Ok(())
}

/// Starts a one-time background check when the owner turned that on.
pub fn start_if_configured(hub: &Arc<Hub>) {
    if !crate::settings::update_settings(hub)
        .map(|s| s.check_on_start)
        .unwrap_or(false)
    {
        return;
    }
    let hub = hub.clone();
    let _ = std::thread::Builder::new()
        .name("smidvi-update-start".into())
        .spawn(move || {
            let _ = check_blocking(&hub);
        });
}

/// Runs the check on a plain thread so a slow endpoint never holds up the event loop or shutdown.
pub async fn check_async(hub: &Arc<Hub>) -> Result<(), Fault> {
    if CHECKING
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return Ok(());
    }
    let (tx, rx) = tokio::sync::oneshot::channel();
    let hub = hub.clone();
    let spawned = std::thread::Builder::new()
        .name("smidvi-update-check".into())
        .spawn(move || {
            let result = check_blocking(&hub);
            CHECKING.store(false, Ordering::SeqCst);
            let _ = tx.send(result);
        });
    if spawned.is_err() {
        CHECKING.store(false, Ordering::SeqCst);
        return Err(Fault::Other("the update check could not start".into()));
    }
    rx.await
        .map_err(|_| Fault::Other("the update check stopped".into()))?
}

pub fn view(hub: &Hub) -> Result<UpdateView, Fault> {
    let checked: Option<Time> =
        db(hub.store.setting("update_checked_at"))?.and_then(|s| s.parse().ok());
    let latest = db(hub.store.setting("update_latest_version"))?.unwrap_or_default();
    // An update can replace the binary while the previous check remains cached.
    let available = compare(&latest, env!("CARGO_PKG_VERSION"));
    let error = db(hub.store.setting("update_check_error"))?.unwrap_or_default();
    let release_url = db(hub.store.setting("update_release_url"))?.unwrap_or_default();
    let detail = if !error.is_empty() {
        format!("Last check failed: {error}. Nothing was downloaded or installed.")
    } else if !latest.is_empty() {
        if available {
            format!(
                "Update {latest} is available. Update the server on its host with `smidvi update`; the desktop app updates itself with its own button."
            )
        } else {
            format!(
                "Smidvi {latest} is the latest version known to the update source. Nothing was downloaded or installed."
            )
        }
    } else {
        "The server is updated on its host with `smidvi update`. The desktop app updates itself with its own button.".into()
    };
    Ok(UpdateView {
        current_version: env!("CARGO_PKG_VERSION").into(),
        host_managed: true,
        detail,
        checked_at: checked,
        settings: crate::settings::update_settings(hub)?,
        latest_version: latest,
        update_available: available,
        check_error: error,
        release_url,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_compare_numerically() {
        assert!(compare("0.4.0", "0.3.1"));
        assert!(compare("v0.3.10", "0.3.9"));
        assert!(!compare("0.3.1", "0.3.1"));
        assert!(!compare("0.3.0", "0.3.1"));
        assert!(compare("0.3.1-r2", "0.3.1"));
        assert!(compare("0.3.1-linux.2", "0.3.1"));
        assert!(!compare("0.10.1-rc1", "0.10.1"));
        assert!(!compare("0.10.1-beta.1", "0.10.1"));
        assert!(compare("0.10.1", "0.10.1-rc1"));
        assert!(!compare("", "0.3.1"));
        assert!(!compare("nonsense", "0.3.1"));
    }

    #[test]
    fn release_revisions_count() {
        assert!(compare("v0.3.1-r2", "0.3.1"));
        assert!(compare("0.3.1-linux.2", "0.3.1-linux.1"));
        assert!(compare("0.3.2", "0.3.1-r9"));
        assert!(!compare("0.3.1-r2", "0.3.1-r2"));
        assert!(!compare("0.3.1", "0.3.1-r2"));
        assert!(!compare("0.3.1-beta", "0.3.1"));
    }

    #[test]
    fn urls_are_strict() {
        assert!(safe_url("https://api.github.com/repos/Muirvik/smidvi/releases/latest").is_ok());
        assert!(safe_url("http://127.0.0.1:8080/latest.json").is_ok());
        assert!(safe_url("http://example.com/latest.json").is_err());
        assert!(safe_url("https://user:pw@example.com/latest.json").is_err());
        assert!(safe_url("file:///etc/passwd").is_err());
    }
}
