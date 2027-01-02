//! `smidvi.toml`: every setting in one place, checked at the start.

use std::collections::HashMap;
use std::net::{IpAddr, SocketAddr};
use std::path::{Path, PathBuf};

use serde::Deserialize;
use smidvi_shared::RightsMode;

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    pub listen: SocketAddr,
    pub data: PathBuf,
    pub web: PathBuf,
    pub zone: String,
    pub trusted_proxy: IpAddr,
    #[serde(default = "sixty_four")]
    pub max_upload_mb: u64,
    #[serde(default)]
    pub work: Work,
    #[serde(default)]
    pub rights: Rights,
    #[serde(default)]
    pub boxes: Boxes,
    #[serde(default)]
    pub push: Push,
    #[serde(default)]
    pub updates: Updates,
    #[serde(default)]
    pub brain: Vec<Brain>,
}

/// How much AI programs may reach. The owner chooses this at the first start and can
/// change it later; this is only the suggestion shown to them.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Rights {
    pub mode: Option<RightsMode>,
    /// True in the shipped Docker compose setups, where full rights stay inside the container.
    #[serde(default)]
    pub container: bool,
}

/// The settings of `smidvi boxes`. The web server never sends images or mounts itself:
/// only this small separate part knows them.
#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Boxes {
    pub image: String,
    /// The start of the names of containers, volumes and networks that boxes makes.
    pub name_prefix: String,
    pub memory_mb: u64,
    pub cpus: f64,
    pub pids: u64,
    pub disk_mb: u64,
    /// How often boxes checks the space of a running computer, in milliseconds.
    pub guard_ms: u64,
    /// A Docker volume with the tools socket, mounted read-only in each computer.
    pub tools_volume: Option<String>,
    /// Where `smidvi boxes` listens. Without this it is next to the data folder.
    pub socket: Option<PathBuf>,
}

impl Default for Boxes {
    fn default() -> Self {
        Boxes {
            image: concat!("smidvi-box:", env!("CARGO_PKG_VERSION")).into(),
            name_prefix: "smidvi-box".into(),
            memory_mb: 1024,
            cpus: 2.0,
            pids: 256,
            disk_mb: 1024,
            guard_ms: 2000,
            tools_volume: None,
            socket: None,
        }
    }
}

/// Settings for the local or hosted Smidvi update manifest check.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Updates {
    /// Empty uses the official release feed. Loopback http is allowed for a local mirror or test.
    pub url: Option<String>,
}

/// Settings for phone notifications.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Push {
    /// The public https address of this Smidvi, used as VAPID contact. Never an e-mail address.
    pub public_url: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Work {
    pub most: usize,
    pub idle_minutes: u64,
    pub silent_minutes: u64,
    pub hops: u32,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Brain {
    pub id: String,
    pub name: String,
    pub command: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub env: HashMap<String, String>,
    pub env_file: Option<PathBuf>,
    /// Host declaration that this brain has no own shell or filesystem access.
    #[serde(default)]
    pub member_safe: bool,
    /// Asks for guesses of the next message. The owner chooses this in the app.
    #[serde(skip)]
    pub suggest: bool,
}

impl Default for Work {
    fn default() -> Self {
        Work {
            most: 12,
            idle_minutes: 10,
            silent_minutes: 30,
            hops: 6,
        }
    }
}

fn sixty_four() -> u64 {
    64
}

impl Config {
    pub fn boxes_socket(&self) -> PathBuf {
        self.boxes
            .socket
            .clone()
            .unwrap_or_else(|| self.data.join("boxes.sock"))
    }

    /// The address that other devices in the same network can use. Empty when Smidvi only
    /// listens on this computer, or when a container hides the real address.
    pub fn near(&self) -> String {
        if self.rights.container || self.listen.ip().is_loopback() {
            return String::new();
        }
        let ip = if self.listen.ip().is_unspecified() {
            // This sends nothing: the system only looks up which of its addresses it would use.
            std::net::UdpSocket::bind("0.0.0.0:0")
                .and_then(|s| s.connect("192.0.2.1:9").and_then(|()| s.local_addr()))
                .map(|a| a.ip())
                .ok()
                .filter(|ip| !ip.is_loopback() && !ip.is_unspecified())
        } else {
            Some(self.listen.ip())
        };
        ip.map_or_else(String::new, |ip| {
            format!("http://{}", SocketAddr::new(ip, self.listen.port()))
        })
    }

    pub fn parse(text: &str) -> Result<Config, String> {
        let mut c: Config = toml::from_str(text).map_err(|e| e.to_string())?;
        if !(1..=4096).contains(&c.max_upload_mb) {
            return Err("max_upload_mb is 1 to 4096".into());
        }
        let b = &c.boxes;
        if b.image.is_empty() {
            return Err("boxes.image must not be empty".into());
        }
        if b.name_prefix.is_empty()
            || !b
                .name_prefix
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        {
            return Err("boxes.name_prefix uses letters, numbers, - and _".into());
        }
        if !(32..=65536).contains(&b.memory_mb)
            || !(b.cpus > 0.0 && b.cpus <= 128.0)
            || !(16..=65536).contains(&b.pids)
            || !(4..=1_048_576).contains(&b.disk_mb)
            || !(100..=3_600_000).contains(&b.guard_ms)
        {
            return Err("boxes limits are out of range".into());
        }
        if let Some(vol) = &b.tools_volume
            && (vol.is_empty()
                || !vol
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "_.-".contains(c)))
        {
            return Err("boxes.tools_volume is one Docker volume name".into());
        }
        if c.work.most == 0 || c.work.idle_minutes == 0 || c.work.silent_minutes == 0 {
            return Err("work.most, idle_minutes and silent_minutes are 1 at least".into());
        }
        if let Some(raw) = &c.push.public_url {
            let raw = raw.trim();
            if raw.is_empty() {
                c.push.public_url = None;
            } else {
                let url = url::Url::parse(raw)
                    .map_err(|_| "push.public_url must be an https address".to_string())?;
                if url.scheme() != "https"
                    || url.host_str().is_none()
                    || !url.username().is_empty()
                    || url.password().is_some()
                {
                    return Err("push.public_url must be a plain https address".into());
                }
                c.push.public_url = Some(raw.to_string());
            }
        }
        if let Some(raw) = &c.updates.url {
            let raw = raw.trim();
            if raw.is_empty() {
                c.updates.url = None;
            } else {
                let url = url::Url::parse(raw)
                    .map_err(|_| "updates.url must be a valid address".to_string())?;
                let host = url.host_str().ok_or("updates.url has no host")?;
                if !url.username().is_empty() || url.password().is_some() {
                    return Err("updates.url must not contain credentials".into());
                }
                match url.scheme() {
                    "https" => {}
                    "http" if matches!(host, "127.0.0.1" | "localhost") => {}
                    _ => return Err("updates.url must be https or a loopback mirror".into()),
                }
                c.updates.url = Some(raw.to_string());
            }
        }
        jiff::tz::TimeZone::get(&c.zone)
            .map_err(|_| format!("zone {:?} does not exist, try Europe/Amsterdam", c.zone))?;
        for (n, b) in c.brain.iter().enumerate() {
            if b.id.is_empty() || b.command.is_empty() {
                return Err("every [[brain]] has an id and a command".into());
            }
            if c.brain[..n].iter().any(|o| o.id == b.id) {
                return Err(format!("two brains have the id {:?}", b.id));
            }
        }
        Ok(c)
    }

    /// Reads `path`. SMIDVI_PROXY replaces `trusted_proxy`: that address belongs to one
    /// machine, so it stays out of the file.
    pub fn load(path: &Path) -> Result<Config, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let mut c = Config::parse(&text).map_err(|e| format!("{}: {e}", path.display()))?;
        if let Ok(given) = std::env::var("SMIDVI_PROXY")
            && !given.trim().is_empty()
        {
            c.trusted_proxy = given
                .trim()
                .parse()
                .map_err(|_| "SMIDVI_PROXY is one IP address".to_string())?;
        }
        for b in &c.brain {
            b.secrets()?;
        }
        Ok(c)
    }
}

impl Brain {
    /// The names and values in `env_file`. An error never shows a value.
    pub fn secrets(&self) -> Result<Vec<(String, String)>, String> {
        let Some(path) = &self.env_file else {
            return Ok(vec![]);
        };
        let text = std::fs::read_to_string(path)
            .map_err(|e| format!("env_file of brain {:?}: {}: {e}", self.id, path.display()))?;
        let mut list = Vec::new();
        for (n, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let (name, value) = line.split_once('=').ok_or(format!(
                "{}: line {} is not NAME=value",
                path.display(),
                n + 1
            ))?;
            list.push((
                name.trim().to_string(),
                value.trim().trim_matches('"').to_string(),
            ));
        }
        Ok(list)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_in_the_repo_works() {
        let c = Config::parse(include_str!("../../smidvi.toml")).unwrap();
        assert_eq!((c.work.most, c.brain.len()), (12, 5));
        assert_eq!(c.rights.mode, Some(RightsMode::Shielded));
        assert!(!c.rights.container);
        assert_eq!(
            c.brain.iter().map(|b| b.id.as_str()).collect::<Vec<_>>(),
            ["claude", "codex", "antigravity", "opencode", "qwen"]
        );
        let boxed = Config::parse(include_str!("../../deploy/smidvi-full.toml")).unwrap();
        assert!(boxed.rights.container);
        assert_eq!(boxed.brain.len(), 5);
    }

    #[test]
    fn rights_and_boxes_are_checked() {
        let good = "listen='0.0.0.0:1'\ndata='/d'\nweb='/w'\nzone='Europe/Amsterdam'\ntrusted_proxy='127.0.0.1'\n";
        assert_eq!(Config::parse(good).unwrap().rights.mode, None);
        assert_eq!(
            Config::parse(good).unwrap().boxes.image,
            format!("smidvi-box:{}", env!("CARGO_PKG_VERSION"))
        );
        let shielded = format!("{good}[rights]\nmode='shielded'\n");
        assert_eq!(
            Config::parse(&shielded).unwrap().rights.mode,
            Some(RightsMode::Shielded)
        );
        assert!(Config::parse(&format!("{good}[rights]\nmode='other'\n")).is_err());
        let boxed = format!(
            "{good}[boxes]\nimage='my-box:1'\nname_prefix='we-test'\nmemory_mb=512\ncpus=1.5\npids=128\ndisk_mb=256\nguard_ms=500\ntools_volume='we-tools'\nsocket='/boxes/b.sock'\n"
        );
        let c = Config::parse(&boxed).unwrap();
        assert_eq!(
            (c.boxes.memory_mb, c.boxes_socket()),
            (512, PathBuf::from("/boxes/b.sock"))
        );
        assert!(Config::parse(&format!("{good}[boxes]\nimage=''\n")).is_err());
        assert!(Config::parse(&format!("{good}[boxes]\nname_prefix='a b'\n")).is_err());
    }

    #[test]
    fn the_address_for_other_devices() {
        let make = |listen: &str, more: &str| {
            Config::parse(&format!(
                "listen='{listen}'\ndata='/d'\nweb='/w'\nzone='Europe/Amsterdam'\ntrusted_proxy='127.0.0.1'\n{more}"
            ))
            .unwrap()
            .near()
        };
        assert_eq!(make("127.0.0.1:80", ""), "");
        assert_eq!(make("192.168.1.20:88", ""), "http://192.168.1.20:88");
        assert_eq!(make("0.0.0.0:88", "[rights]\ncontainer=true"), "");
        assert!(!make("0.0.0.0:88", "").contains("0.0.0.0"));
    }

    #[test]
    fn a_typo_is_an_error() {
        let good = "listen='0.0.0.0:1'\ndata='/d'\nweb='/w'\nzone='Europe/Amsterdam'\ntrusted_proxy='127.0.0.1'\n";
        Config::parse(good).unwrap();
        assert!(
            Config::parse(&format!("{good}max_uplod_mb=3"))
                .unwrap_err()
                .contains("max_uplod_mb")
        );
        assert!(
            Config::parse(&good.replace("Amsterdam", "Amsterdm"))
                .unwrap_err()
                .contains("zone")
        );
        let twice = "[[brain]]\nid='a'\nname='A'\ncommand='a'\n";
        assert!(
            Config::parse(&format!("{good}{twice}{twice}"))
                .unwrap_err()
                .contains("two brains")
        );
    }
}
