//! Settings and paths of the desktop app, kept in the user's own home folder.

use std::path::PathBuf;
use std::sync::LazyLock;
use std::sync::atomic::{AtomicUsize, Ordering};

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct DesktopConfig {
    /// "local" or "existing".
    pub mode: String,
    pub url: String,
    /// "full" or "shielded" for a local server.
    pub rights: String,
    /// Whether other devices in the home network may reach the local server.
    pub network: bool,
    pub keep_tray: bool,
    pub autostart: bool,
    /// Port the local server last used, so browser settings stay on the same address.
    pub port: u16,
    /// Extra login domain the user allowed in the window, such as Authelia.
    pub login_origin: String,
    /// Whether notification bodies include the answer text.
    pub notify_text: bool,
    /// Preferred desktop UI language ("en", "nl", "de", "fr", "es").
    pub lang: String,
}

fn env_path(name: &str) -> Option<PathBuf> {
    std::env::var_os(name)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

pub fn home_dir() -> PathBuf {
    env_path("HOME")
        .or_else(|| env_path("USERPROFILE"))
        .unwrap_or_else(|| PathBuf::from("."))
}

pub fn config_dir() -> PathBuf {
    if cfg!(windows) {
        env_path("APPDATA")
            .unwrap_or_else(home_dir)
            .join("smidvi-desktop")
    } else if cfg!(target_os = "macos") {
        home_dir()
            .join("Library")
            .join("Application Support")
            .join("smidvi-desktop")
    } else {
        env_path("XDG_CONFIG_HOME")
            .unwrap_or_else(|| home_dir().join(".config"))
            .join("smidvi-desktop")
    }
}

pub fn config_file() -> PathBuf {
    env_path("SMIDVI_DESKTOP_CONFIG").unwrap_or_else(|| config_dir().join("config.json"))
}

pub fn data_dir() -> PathBuf {
    if cfg!(windows) {
        env_path("LOCALAPPDATA")
            .or_else(|| env_path("APPDATA"))
            .unwrap_or_else(home_dir)
            .join("Smidvi")
    } else if cfg!(target_os = "macos") {
        home_dir()
            .join("Library")
            .join("Application Support")
            .join("Smidvi")
    } else {
        env_path("XDG_DATA_HOME")
            .unwrap_or_else(|| home_dir().join(".local").join("share"))
            .join("smidvi")
    }
}

pub fn web_dir() -> PathBuf {
    if let Some(given) = env_path("SMIDVI_DESKTOP_WEB") {
        return given;
    }
    if cfg!(target_os = "macos")
        && let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        if let Some(contents) = dir.parent() {
            let bundled = contents.join("Resources").join("web");
            if bundled.join("index.html").is_file() {
                return bundled;
            }
        }
        let next = dir.join("web");
        if next.join("index.html").is_file() {
            return next;
        }
    }
    if cfg!(windows)
        && let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        let next = dir.join("web");
        if next.join("index.html").is_file() {
            return next;
        }
    }
    PathBuf::from("/usr/share/smidvi/web")
}

pub fn deploy_dir() -> PathBuf {
    if let Some(given) = env_path("SMIDVI_DESKTOP_DEPLOY") {
        return given;
    }
    if cfg!(target_os = "macos")
        && let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        if let Some(contents) = dir.parent() {
            let bundled = contents.join("Resources").join("deploy");
            if bundled.is_dir() {
                return bundled;
            }
        }
        let next = dir.join("deploy");
        if next.is_dir() {
            return next;
        }
    }
    if cfg!(windows)
        && let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        let next = dir.join("deploy");
        if next.is_dir() {
            return next;
        }
    }
    PathBuf::from("/usr/share/smidvi/deploy")
}

/// The installed web app next to the package; on Windows a sibling folder is used.
pub fn appdata_dir() -> Option<PathBuf> {
    env_path("APPDATA")
}

pub fn localappdata_dir() -> Option<PathBuf> {
    env_path("LOCALAPPDATA")
}

pub fn smidvi_bin() -> PathBuf {
    if let Some(given) = env_path("SMIDVI_DESKTOP_SMIDVI_BIN") {
        return given;
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        let next = dir.join(if cfg!(windows) {
            "smidvi.exe"
        } else {
            "smidvi"
        });
        if next.exists() {
            return next;
        }
    }
    PathBuf::from("smidvi")
}

pub fn load() -> Option<DesktopConfig> {
    let text = std::fs::read_to_string(config_file()).ok()?;
    serde_json::from_str(&text).ok()
}

pub fn save(config: &DesktopConfig) -> Result<(), String> {
    let path = config_file();
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700));
        }
    }
    let text = serde_json::to_string_pretty(config).map_err(|e| e.to_string())?;
    let temp = path.with_extension("json.tmp");
    std::fs::write(&temp, text).map_err(|e| format!("{}: {e}", temp.display()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&temp, std::fs::Permissions::from_mode(0o600));
    }
    std::fs::rename(&temp, &path).map_err(|e| format!("{}: {e}", path.display()))
}

#[path = "../../locales/lookup.rs"]
mod catalog;
static LANGUAGE: LazyLock<AtomicUsize> = LazyLock::new(|| {
    let raw = std::env::var("SMIDVI_DESKTOP_LANG")
        .ok()
        .filter(|v| !v.trim().is_empty())
        .or_else(|| {
            std::env::var("LC_ALL")
                .ok()
                .filter(|v| !v.trim().is_empty())
        })
        .or_else(|| std::env::var("LANG").ok().filter(|v| !v.trim().is_empty()))
        .unwrap_or_default();
    AtomicUsize::new(index(&raw))
});
fn index(tag: &str) -> usize {
    let code = catalog::normalize(tag);
    catalog::LANGUAGES
        .iter()
        .position(|v| *v == code)
        .unwrap_or_default()
}
pub fn language() -> &'static str {
    catalog::LANGUAGES[LANGUAGE.load(Ordering::Relaxed)]
}
pub fn set_language(tag: &str) {
    LANGUAGE.store(index(tag), Ordering::Relaxed);
}
pub fn translate_message(en: &str) -> Option<&'static str> {
    catalog::lookup(language(), en)
}
pub fn dutch() -> bool {
    language() == "nl"
}
pub fn translated(lang: &str, nl: &'static str, en: &'static str) -> &'static str {
    if lang == "nl" {
        nl
    } else {
        catalog::lookup(lang, en).unwrap_or(en)
    }
}
pub fn t(nl: &'static str, en: &'static str) -> &'static str {
    translated(language(), nl, en)
}

pub fn system_zone() -> String {
    zone_from(
        std::env::var("TZ").ok().as_deref(),
        iana_time_zone::get_timezone().ok().as_deref(),
    )
}

pub fn zone_from(tz: Option<&str>, from_system: Option<&str>) -> String {
    if let Some(raw) = tz {
        let name = raw.trim().trim_start_matches(':');
        if !name.is_empty()
            && !name.starts_with('/')
            && name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "/_-+".contains(c))
        {
            return name.to_string();
        }
    }
    if let Some(name) = from_system {
        let name = name.trim();
        if !name.is_empty() {
            return name.to_string();
        }
    }
    "UTC".into()
}

/// Makes a path safe to put in a TOML string.
pub fn toml_string(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_are_escaped_for_toml() {
        assert_eq!(toml_string("a\"b\\c"), "\"a\\\"b\\\\c\"");
    }

    #[test]
    fn system_time_zone_is_used_with_safe_fallback() {
        assert_eq!(
            zone_from(Some("America/New_York"), Some("Europe/Berlin")),
            "America/New_York"
        );
        assert_eq!(
            zone_from(Some(":/etc/localtime"), Some("Europe/Berlin")),
            "Europe/Berlin"
        );
        assert_eq!(zone_from(None, Some("Asia/Tokyo")), "Asia/Tokyo");
        assert_eq!(zone_from(None, None), "UTC");
        let zone = system_zone();
        assert!(!zone.is_empty() && !zone.contains(' '));
    }
}
