//! Local status for speech, providers and connections. No external action is taken here.

use std::sync::Arc;
use std::time::Duration;

use smidvi_shared::*;
use tokio::process::Command;

use crate::clock;
use crate::hub::{Hub, db};

fn now() -> Time {
    clock::now()
}

pub async fn check_provider(hub: &Arc<Hub>, id: &str) -> Result<ProviderCheck, Fault> {
    if id.is_empty() || id.chars().count() > 80 || id.chars().any(char::is_control) {
        return Err(Fault::Gone);
    }
    let settings = crate::settings::provider_settings(hub)?;
    let info = settings
        .providers
        .iter()
        .find(|p| p.id == id)
        .cloned()
        .ok_or(Fault::Gone)?;
    let at = now();
    let check = if let Some(brain) = hub.config.brain.iter().find(|b| b.id == id).cloned() {
        let mut cmd = Command::new(&brain.command);
        cmd.arg("--version")
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .kill_on_drop(true);
        cmd.env_clear();
        if let Ok(path) = std::env::var("PATH") {
            cmd.env("PATH", path);
        }
        cmd.current_dir(&hub.config.data);
        match tokio::time::timeout(Duration::from_secs(2), cmd.output()).await {
            Ok(Ok(out)) => {
                let first = String::from_utf8_lossy(&out.stdout)
                    .lines()
                    .next()
                    .unwrap_or("")
                    .trim()
                    .chars()
                    .filter(|c| !c.is_control())
                    .take(120)
                    .collect::<String>();
                let version = hub.redact(&first);
                let status = if out.status.success() || !version.is_empty() {
                    "present"
                } else {
                    "unknown"
                };
                ProviderCheck {
                    id: id.to_string(),
                    name: info.name.clone(),
                    version,
                    status: status.into(),
                    detail: "Local version probe only; no installer or external catalog was used."
                        .into(),
                    checked_at: at,
                }
            }
            Ok(Err(e)) if e.kind() == std::io::ErrorKind::NotFound => ProviderCheck {
                id: id.to_string(),
                name: info.name.clone(),
                version: String::new(),
                status: "missing".into(),
                detail: "The configured command was not found on this computer.".into(),
                checked_at: at,
            },
            _ => ProviderCheck {
                id: id.to_string(),
                name: info.name.clone(),
                version: String::new(),
                status: "unknown".into(),
                detail: "The local version probe failed or timed out.".into(),
                checked_at: at,
            },
        }
    } else if info.kind == "account" || Service::parse(id).is_some() {
        let connected = info.connected;
        ProviderCheck {
            id: id.to_string(),
            name: info.name.clone(),
            version: String::new(),
            status: if connected {
                "connected".into()
            } else {
                "missing".into()
            },
            detail: format!(
                "{} configured account(s). Account checks never print keys or tokens.",
                info.accounts
            ),
            checked_at: at,
        }
    } else {
        ProviderCheck {
            id: id.to_string(),
            name: info.name.clone(),
            version: String::new(),
            status: "not_local".into(),
            detail: "This provider is configured locally from settings or a loopback scan; there is no external catalog.".into(),
            checked_at: at,
        }
    };
    let text = serde_json::to_string(&check).map_err(|e| Fault::Other(e.to_string()))?;
    db(hub.store.set(&format!("provider_check:{id}"), Some(&text)))?;
    crate::settings::audit(
        hub,
        "provider.check",
        &check.name,
        "previous check",
        &format!("status {} version {}", check.status, check.version),
    )?;
    Ok(check)
}

pub fn speech_status(hub: &Hub, device: &str) -> Result<SpeechStatus, Fault> {
    let prefs = crate::settings::preferences(hub, device)?;
    let defaults = crate::settings::agent_defaults(hub)?;
    let key = db(hub.store.setting("gemini_live_key"))?.is_some();
    let available = prefs.live_codex || (prefs.live_gemini && key);
    Ok(SpeechStatus {
        live_codex: prefs.live_codex,
        live_gemini: prefs.live_gemini,
        gemini_key_set: key,
        speech_to_text_model: "tinyasr".into(),
        voices: defaults.voices,
        available,
        note: "TinyASR runs on the device. The server receives no microphone audio and calls no live speech provider.".into(),
    })
}

pub fn connections_status(hub: &Hub) -> Result<ConnectionsView, Fault> {
    let accounts = db(hub.store.all::<Account>())?;
    let connected = accounts
        .iter()
        .filter(|a| a.status == AccountStatus::Connected)
        .count() as u32;
    let server = crate::settings::server_general(hub)?;
    let google = crate::settings::google_apps(hub)?;
    let profiles = crate::settings::browser_profiles(hub)?.len() as u32;
    let sites = crate::settings::sites(hub)?.len() as u32;
    let mcp = crate::settings::mcp_access(hub)?.rules.len() as u32;
    let ext = crate::settings::external_desktop(hub)?;
    let checked = db(hub.store.setting("update_checked_at"))?.and_then(|s| s.parse::<Time>().ok());
    Ok(ConnectionsView {
        accounts_connected: connected,
        accounts_total: accounts.len() as u32,
        ssh_servers: db(hub.store.all::<SshServer>())?.len() as u32,
        browser_profiles: profiles,
        sites,
        mcp_rules: mcp,
        google_enabled: google.enabled,
        email_enabled: server.email_enabled,
        signal_server: server.signal_server,
        external_desktop: ext.access,
        update_checked_at: checked,
        note: "Status only. No external connection is opened, no data is sent and no payment is started.".into(),
    })
}

/// Refreshes loopback Ollama and OpenAI-compatible model lists. Never contacts non-loopback hosts.
pub fn refresh_local_models(hub: &Hub) -> Result<Vec<LocalModel>, String> {
    let p: ProviderSettings =
        crate::settings::provider_settings(hub).map_err(|e| format!("{e:?}"))?;
    let mut found: Vec<LocalModel> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for host in p.scan_hosts {
        let Some((name, port)) = split_host(&host) else {
            continue;
        };
        let base = format!("{name}:{port}");
        let agent = ureq::AgentBuilder::new()
            .timeout_connect(Duration::from_millis(600))
            .timeout(Duration::from_millis(800))
            .redirects(0)
            .build();
        // Ollama native tags.
        let ollama = format!("http://{base}/api/tags");
        if let Ok(resp) = agent.get(&ollama).call()
            && let Ok(text) = resp.into_string()
            && let Ok(value) = serde_json::from_str::<serde_json::Value>(&text)
        {
            for m in value["models"].as_array().into_iter().flatten() {
                let model = m["name"].as_str().unwrap_or("").trim();
                if model.is_empty() || model.chars().count() > 120 || found.len() >= 500 {
                    continue;
                }
                let id = format!("ollama:{host}:{model}");
                if seen.insert(id.clone()) {
                    found.push(LocalModel {
                        id,
                        provider: "ollama".into(),
                        name: model.into(),
                        endpoint: ollama.clone(),
                    });
                }
            }
        }
        // OpenAI compatible model list (LM Studio, vLLM, local gateways).
        let openai = format!("http://{base}/v1/models");
        if let Ok(resp) = agent.get(&openai).call()
            && let Ok(text) = resp.into_string()
            && let Ok(value) = serde_json::from_str::<serde_json::Value>(&text)
        {
            for m in value["data"].as_array().into_iter().flatten() {
                let model = m["id"].as_str().unwrap_or("").trim();
                if model.is_empty() || model.chars().count() > 120 || found.len() >= 500 {
                    continue;
                }
                let id = format!("openai:{host}:{model}");
                if seen.insert(id.clone()) {
                    found.push(LocalModel {
                        id,
                        provider: "openai".into(),
                        name: model.into(),
                        endpoint: openai.clone(),
                    });
                }
            }
        }
    }
    Ok(found)
}

pub fn split_host(host: &str) -> Option<(String, u16)> {
    let host = host.trim();
    if host.is_empty() || host.len() > 100 {
        return None;
    }
    if let Some(rest) = host.strip_prefix('[') {
        let (h, port) = rest.split_once("]:")?;
        let port = port.parse::<u16>().ok().filter(|p| *p > 0)?;
        return Some((format!("[{h}]"), port));
    }
    if host.matches(':').count() == 1 {
        let (h, p) = host.split_once(':')?;
        let port = p.parse::<u16>().ok().filter(|p| *p > 0)?;
        return Some((h.to_string(), port));
    }
    if host == "::1" {
        return Some(("[::1]".into(), 11434));
    }
    Some((host.to_string(), 11434))
}
