//! SSH for agents: one own key per agent, servers with a pinned host key, and
//! per-agent allowed servers. Private keys stay encrypted in the vault.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Arc;
use std::time::Duration;

use base64::Engine;
use smidvi_shared::{Agent, Fault, SshAgentKey, SshHostKey, SshServer};
use tokio::process::Command;

use crate::hub::{Hub, db};
use crate::reply::random;
use crate::{boxes, clock};

fn other(text: impl Into<String>) -> Fault {
    Fault::Other(text.into())
}

fn valid_host(host: &str) -> bool {
    let host = host.trim();
    !host.is_empty()
        && host.len() <= 253
        && !host.starts_with('-')
        && !host.chars().any(|c| {
            c.is_whitespace() || c.is_control() || matches!(c, '/' | '\\' | '@' | '%' | '[' | ']')
        })
}

fn valid_user(user: &str) -> bool {
    let user = user.trim();
    !user.is_empty()
        && user.len() <= 64
        && !user.starts_with('-')
        && !user.chars().any(|c| {
            c.is_whitespace() || c.is_control() || matches!(c, '@' | '/' | '%' | ':' | '\\')
        })
}

fn host_key_fingerprint(kind: &str, data: &str) -> Result<String, String> {
    if !(kind.starts_with("ssh-") || kind.starts_with("ecdsa-sha2-") || kind.starts_with("sk-ssh-"))
    {
        return Err("the host key has an unknown type".into());
    }
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(data)
        .map_err(|_| "the host key is not valid".to_string())?;
    if bytes.len() < 16 || bytes.len() > 8192 {
        return Err("the host key is damaged".into());
    }
    let digest = <sha2::Sha256 as sha2::Digest>::digest(&bytes);
    Ok(format!(
        "SHA256:{}",
        base64::engine::general_purpose::STANDARD_NO_PAD.encode(digest)
    ))
}

fn parse_host_key_line(line: &str) -> Result<(String, String), String> {
    let parts: Vec<&str> = line.split_whitespace().collect();
    let at = parts
        .iter()
        .position(|p| {
            p.starts_with("ssh-") || p.starts_with("ecdsa-sha2-") || p.starts_with("sk-ssh-")
        })
        .ok_or_else(|| "the host key is not valid".to_string())?;
    let kind = *parts.get(at).unwrap_or(&"");
    let data = *parts.get(at + 1).unwrap_or(&"");
    if kind.is_empty() || data.is_empty() {
        return Err("the host key is not valid".into());
    }
    let fp = host_key_fingerprint(kind, data)?;
    Ok((format!("{kind} {data}"), fp))
}

/// Reads all host keys that the server offers now.
async fn scan_host_keys(host: &str, port: u16) -> Result<Vec<(String, String)>, Fault> {
    let host = host.trim();
    if !valid_host(host) || port == 0 {
        return Err(other("the SSH server address is not valid"));
    }
    let mut cmd = Command::new("ssh-keyscan");
    cmd.args(["-T", "8", "-p", &port.to_string(), host])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    let child = cmd
        .spawn()
        .map_err(|e| other(format!("ssh-keyscan is not available: {e}")))?;
    let out = tokio::time::timeout(Duration::from_secs(12), child.wait_with_output())
        .await
        .map_err(|_| other("the SSH server did not answer in time"))?
        .map_err(|e| other(e.to_string()))?;
    let text = String::from_utf8_lossy(&out.stdout);
    let mut list = Vec::new();
    for line in text.lines().map(str::trim) {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Ok(key) = parse_host_key_line(line)
            && !list.iter().any(|(k, _): &(String, String)| k == &key.0)
        {
            list.push(key);
        }
    }
    if list.is_empty() {
        return Err(other("the SSH server gave no host key"));
    }
    // Ed25519 first when the server offers it, so the choice is steady.
    list.sort_by_key(|(key, _)| !key.starts_with("ssh-ed25519"));
    Ok(list)
}

/// Reads the preferred host key that the server offers now.
pub async fn scan_host_key(host: &str, port: u16) -> Result<SshHostKey, Fault> {
    let list = scan_host_keys(host, port).await?;
    let (host_key, fingerprint) = list
        .into_iter()
        .next()
        .ok_or_else(|| other("the SSH server gave no host key"))?;
    Ok(SshHostKey {
        host: host.trim().to_string(),
        port,
        host_key,
        fingerprint,
    })
}

/// Saves a server, pins its host key and refuses when an existing server changed its key.
pub async fn save_server(hub: &Arc<Hub>, mut s: SshServer) -> Result<SshServer, Fault> {
    s.name = s.name.trim().chars().take(60).collect();
    if s.name.is_empty() {
        return Err(Fault::Empty);
    }
    s.host = s.host.trim().to_string();
    s.user = s.user.trim().to_string();
    if !valid_host(&s.host) {
        return Err(other("the SSH server address is not valid"));
    }
    if !valid_user(&s.user) {
        return Err(other("the SSH user name is not valid"));
    }
    if s.port == 0 {
        return Err(other("the SSH port is not valid"));
    }
    let known: Vec<String> = db(hub.store.all::<Agent>())?
        .into_iter()
        .map(|a| a.id)
        .collect();
    s.agents.retain(|a| known.contains(a));
    s.agents.sort();
    s.agents.dedup();
    let now = clock::now();
    let old = if s.id.is_empty() {
        None
    } else {
        Some(db(hub.store.get::<SshServer>(&s.id))?.ok_or(Fault::Gone)?)
    };
    if s.id.is_empty() {
        s.id = random(8);
        s.at = now;
    } else if let Some(prev) = &old {
        s.at = prev.at;
    }
    let given = if s.host_key.trim().is_empty() {
        None
    } else {
        Some(parse_host_key_line(s.host_key.trim()).map_err(other)?.0)
    };
    let same_place = old
        .as_ref()
        .is_some_and(|prev| prev.host.eq_ignore_ascii_case(&s.host) && prev.port == s.port);
    let old_key = old
        .as_ref()
        .filter(|_| same_place)
        .map(|prev| prev.host_key.clone())
        .filter(|k| !k.is_empty());
    let (pinned, verified) = match given {
        Some(given) => match scan_host_keys(&s.host, s.port).await {
            Ok(scanned) => {
                if !scanned.iter().any(|(key, _)| key == &given) {
                    return Err(other(
                        "the host key does not match what the server offers; check the fingerprint",
                    ));
                }
                if let Some(prev_key) = &old_key
                    && prev_key != &given
                {
                    return Err(other(
                        "the server key changed; do not connect until you checked the new key",
                    ));
                }
                (given, true)
            }
            Err(_) => {
                if let Some(prev_key) = &old_key
                    && prev_key != &given
                {
                    return Err(other(
                        "the server key changed; do not connect until you checked the new key",
                    ));
                }
                let already = old
                    .as_ref()
                    .is_some_and(|prev| prev.verified && prev.host_key == given);
                (given, already)
            }
        },
        None => match scan_host_key(&s.host, s.port).await {
            Ok(scanned) => (scanned.host_key, true),
            Err(_) => {
                if let Some(prev_key) = old_key {
                    let already = old.as_ref().is_some_and(|p| p.verified);
                    (prev_key, already)
                } else {
                    (String::new(), false)
                }
            }
        },
    };
    let (host_key, fingerprint) = if pinned.is_empty() {
        (String::new(), String::new())
    } else {
        let (key, fp) = parse_host_key_line(&pinned).map_err(other)?;
        (key, fp)
    };
    s.host_key = host_key;
    s.fingerprint = fingerprint;
    s.verified = verified;
    s.updated = now;
    db(hub.store.put(&s))?;
    hub.live()
        .publish(smidvi_shared::Event::SshServer(s.clone()));
    Ok(s)
}

pub async fn delete_server(hub: &Arc<Hub>, id: &str) -> Result<(), Fault> {
    db(hub.store.drop_one::<SshServer>(id))?;
    hub.live()
        .publish(smidvi_shared::Event::SshServerGone { id: id.into() });
    Ok(())
}

fn key_fingerprint(public: &str) -> Result<String, String> {
    parse_host_key_line(public).map(|(_, fp)| fp)
}

/// Makes the agent's own key when it has none yet, and returns the public part.
pub async fn agent_key(hub: &Arc<Hub>, agent_id: &str) -> Result<(SshAgentKey, String), Fault> {
    db(hub.store.get::<Agent>(agent_id))?.ok_or(Fault::Gone)?;
    ensure_key(hub, agent_id).await
}

/// Removes the private key of an agent and takes it off every server list.
pub async fn delete_agent(hub: &Hub, agent_id: &str) -> Result<(), Fault> {
    db(hub.store.drop_ssh_key(agent_id))?;
    for mut s in db(hub.store.all::<SshServer>())? {
        if s.agents.iter().any(|a| a == agent_id) {
            s.agents.retain(|a| a != agent_id);
            s.updated = clock::now();
            db(hub.store.put(&s))?;
            hub.live().publish(smidvi_shared::Event::SshServer(s));
        }
    }
    Ok(())
}

fn ssh_alias(server: &SshServer) -> String {
    server.id.clone()
}

fn known_hosts_line(server: &SshServer) -> String {
    let host = if server.port != 22 {
        format!("[{}]:{}", server.host, server.port)
    } else {
        server.host.clone()
    };
    format!("{host} {}", server.host_key)
}

fn ssh_config(root: &Path, servers: &[SshServer]) -> String {
    let mut text = String::new();
    for s in servers {
        text.push_str(&format!(
            "Host {}\n  HostName {}\n  Port {}\n  User {}\n  IdentityFile {}/id_ed25519\n  IdentitiesOnly yes\n  StrictHostKeyChecking yes\n  UserKnownHostsFile {}/known_hosts\n\n",
            ssh_alias(s),
            s.host,
            s.port,
            s.user,
            root.display(),
            root.display()
        ));
    }
    text
}

/// Puts the agent's key and allowed-server config into its home or own folder.
pub async fn prepare(
    hub: &Hub,
    agent: &Agent,
    boxed: bool,
) -> Result<Vec<(String, String)>, Fault> {
    let servers: Vec<SshServer> = db(hub.store.all::<SshServer>())?
        .into_iter()
        .filter(|s| s.agents.iter().any(|a| a == &agent.id))
        .collect();
    let private = match ensure_key(hub, &agent.id).await {
        Ok((_, private)) => private,
        // An agent without servers does not need a key: a computer without
        // the SSH programs must not keep it from answering.
        Err(_) if servers.is_empty() => return Ok(Vec::new()),
        Err(fault) => return Err(fault),
    };
    let public = db(hub.store.ssh_key(&agent.id))?
        .map(|(p, _, _)| p)
        .unwrap_or_default();
    if boxed {
        let root = PathBuf::from(boxes::BOX_HOME).join(".ssh");
        let mut files = BTreeMap::new();
        files.insert("id_ed25519".into(), private);
        files.insert("id_ed25519.pub".into(), public);
        files.insert("config".into(), ssh_config(&root, &servers));
        files.insert(
            "known_hosts".into(),
            servers
                .iter()
                .map(known_hosts_line)
                .collect::<Vec<_>>()
                .join("\n")
                + if servers.is_empty() { "" } else { "\n" },
        );
        boxes::put_ssh(&hub.config, &agent.id, &files)
            .await
            .map_err(|e| other(format!("#box {e}")))?;
        Ok(vec![
            (
                "AGENT_SSH_CONFIG".into(),
                PathBuf::from(boxes::BOX_HOME)
                    .join(".ssh/config")
                    .display()
                    .to_string(),
            ),
            (
                "AGENT_SSH_KEY".into(),
                PathBuf::from(boxes::BOX_HOME)
                    .join(".ssh/id_ed25519")
                    .display()
                    .to_string(),
            ),
        ])
    } else {
        let root = hub.folder(&agent.id).join("ssh");
        std::fs::create_dir_all(&root).map_err(|e| other(e.to_string()))?;
        write_private(&root.join("id_ed25519"), private.as_bytes())?;
        write_private(&root.join("id_ed25519.pub"), public.as_bytes())?;
        write_private(&root.join("config"), ssh_config(&root, &servers).as_bytes())?;
        let known = servers
            .iter()
            .map(known_hosts_line)
            .collect::<Vec<_>>()
            .join("\n")
            + if servers.is_empty() { "" } else { "\n" };
        write_private(&root.join("known_hosts"), known.as_bytes())?;
        Ok(vec![
            (
                "AGENT_SSH_CONFIG".into(),
                root.join("config").display().to_string(),
            ),
            (
                "AGENT_SSH_KEY".into(),
                root.join("id_ed25519").display().to_string(),
            ),
        ])
    }
}

async fn ensure_key(hub: &Hub, agent_id: &str) -> Result<(SshAgentKey, String), Fault> {
    if let Some((public, sealed, at)) = db(hub.store.ssh_key(agent_id))? {
        let private = hub
            .vault
            .open("ssh", &sealed)
            .map_err(|_| other("the SSH key of this agent cannot be opened"))?;
        let private = String::from_utf8(private).map_err(|_| other("the SSH key is damaged"))?;
        let fingerprint = key_fingerprint(&public).map_err(other)?;
        return Ok((
            SshAgentKey {
                agent: agent_id.into(),
                public,
                fingerprint,
                at,
            },
            private,
        ));
    }
    // A missing executable, timeout or failed read also leaves this scope.
    struct TemporaryKey(PathBuf);
    impl Drop for TemporaryKey {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    let dir = hub.config.data.join("keys").join("gen").join(random(6));
    std::fs::create_dir_all(&dir).map_err(|e| other(e.to_string()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700));
    }
    let _cleanup = TemporaryKey(dir.clone());
    let path = dir.join("id_ed25519");
    let mut cmd = Command::new("ssh-keygen");
    cmd.args([
        "-q",
        "-t",
        "ed25519",
        "-N",
        "",
        "-C",
        &format!("smidvi-agent-{agent_id}"),
        "-f",
        &path.to_string_lossy(),
    ])
    .stdin(Stdio::null())
    .stdout(Stdio::piped())
    .stderr(Stdio::piped())
    .kill_on_drop(true);
    let child = cmd
        .spawn()
        .map_err(|e| other(format!("ssh-keygen is not available: {e}")))?;
    let out = tokio::time::timeout(Duration::from_secs(20), child.wait_with_output())
        .await
        .map_err(|_| other("ssh-keygen did not answer in time"))?
        .map_err(|e| other(e.to_string()))?;
    if out.status.success() {
        let private = std::fs::read_to_string(&path).map_err(|e| other(e.to_string()))?;
        let public = std::fs::read_to_string(dir.join("id_ed25519.pub"))
            .map_err(|e| other(e.to_string()))?
            .trim()
            .to_string();
        let (_, fingerprint) = parse_host_key_line(&public).map_err(other)?;
        let sealed = hub.vault.seal("ssh", private.as_bytes())?;
        let now = clock::now();
        db(hub.store.put_ssh_key(agent_id, &public, &sealed, now))?;
        Ok((
            SshAgentKey {
                agent: agent_id.into(),
                public,
                fingerprint,
                at: now,
            },
            private,
        ))
    } else {
        Err(other("ssh-keygen could not make an agent key"))
    }
}

fn write_private(path: &Path, bytes: &[u8]) -> Result<(), Fault> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| other(e.to_string()))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700));
        }
    }
    #[cfg(unix)]
    {
        use std::io::Write;
        use std::os::unix::fs::OpenOptionsExt;
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(path)
            .map_err(|e| other(e.to_string()))?;
        file.write_all(bytes)
            .and_then(|_| file.flush())
            .map_err(|e| other(e.to_string()))
    }
    #[cfg(not(unix))]
    {
        std::fs::write(path, bytes).map_err(|e| other(e.to_string()))
    }
}

/// Marks a server as checked once a connection test works.
fn mark_verified(hub: &Arc<Hub>, id: &str) {
    if let Ok(Some(mut fresh)) = hub.store.get::<SshServer>(id)
        && !fresh.verified
    {
        fresh.verified = true;
        fresh.updated = clock::now();
        let _ = db(hub.store.put(&fresh));
        hub.live().publish(smidvi_shared::Event::SshServer(fresh));
    }
}

fn disconnected(why: &str) -> bool {
    let lower = why.to_lowercase();
    [
        "connection refused",
        "no route to host",
        "network is unreachable",
        "connection timed out",
        "operation timed out",
        "connection reset",
    ]
    .iter()
    .any(|needle| lower.contains(needle))
}

/// Removes command prefixes from SSH errors so they read as ordinary sentences.
pub fn clean_ssh_error(raw: &str) -> String {
    let mut out = String::new();
    for line in raw.lines() {
        let mut line = line.trim();
        for prefix in ["smidvi:", "ssh:"] {
            while let Some(rest) = line.strip_prefix(prefix) {
                line = rest.trim_start();
            }
        }
        if line.is_empty() {
            continue;
        }
        if !out.is_empty() {
            out.push('\n');
        }
        out.push_str(line);
    }
    out
}

/// Connects to a saved server with the key of one allowed agent and runs `true`.
pub async fn test_server(hub: &Arc<Hub>, id: &str, agent_id: &str) -> Result<String, Fault> {
    let server: SshServer = db(hub.store.get(id))?.ok_or(Fault::Gone)?;
    let agent: Agent = db(hub.store.get(agent_id))?.ok_or(Fault::Gone)?;
    if !server.agents.iter().any(|a| a.as_str() == agent_id) {
        return Err(other("this agent may not use this SSH server"));
    }
    if server.host_key.is_empty() {
        return Err(other(
            "the server key is not checked yet; fetch the key of the server first",
        ));
    }
    let boxed = hub.rights_of(&agent.id)? == smidvi_shared::RightsMode::Shielded;
    if boxed {
        let lim = crate::members::effective(&agent, None);
        boxes::prepare(hub, &agent.id, lim.lan, lim.offline)
            .await
            .map_err(|e| other(format!("#box {e}")))?;
        prepare(hub, &agent, true).await?;
        let outcome = boxes::ssh_test(&hub.config, &agent.id, &server.id).await;
        match outcome {
            Ok(()) => {
                mark_verified(hub, id);
                return Ok(format!(
                    "Connection works from the computer of {}: the server accepted the key of {}.",
                    agent.name, agent.name
                ));
            }
            Err(why) => {
                let mut text = hub.redact(&clean_ssh_error(&why));
                if lim.offline && disconnected(&text) {
                    text.push_str(". The agent has no internet access; turn on 'Internet' and 'Local network' for this agent to reach servers on your local network.");
                } else if !lim.lan && disconnected(&text) {
                    text.push_str(". The agent's own network is closed; turn on 'Local network' for this agent to reach servers on your local network.");
                }
                return Err(other(text));
            }
        }
    }
    let (_, private) = agent_key(hub, agent_id).await?;
    let dir = hub
        .config
        .data
        .join("checks")
        .join(format!("ssh-{}", random(6)));
    std::fs::create_dir_all(&dir).map_err(|e| other(e.to_string()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700));
    }
    let key_path = dir.join("id_ed25519");
    let known_path = dir.join("known_hosts");
    write_private(&key_path, private.as_bytes())?;
    write_private(&known_path, known_hosts_line(&server).as_bytes())?;
    let target = format!("{}@{}", server.user, server.host);
    let mut cmd = Command::new("ssh");
    cmd.args([
        "-F",
        "/dev/null",
        "-i",
        &key_path.to_string_lossy(),
        "-p",
        &server.port.to_string(),
        "-o",
        "BatchMode=yes",
        "-o",
        "IdentitiesOnly=yes",
        "-o",
        "StrictHostKeyChecking=yes",
        "-o",
        &format!("UserKnownHostsFile={}", known_path.display()),
        "-o",
        "ConnectTimeout=8",
        &target,
        "true",
    ])
    .stdin(Stdio::null())
    .stdout(Stdio::piped())
    .stderr(Stdio::piped())
    .kill_on_drop(true);
    #[cfg(unix)]
    cmd.process_group(0);
    let child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            let _ = std::fs::remove_dir_all(&dir);
            return Err(other(format!("ssh is not available: {e}")));
        }
    };
    let out = tokio::time::timeout(Duration::from_secs(25), child.wait_with_output()).await;
    let _ = std::fs::remove_dir_all(&dir);
    let out = out
        .map_err(|_| other("the SSH connection did not answer in time"))?
        .map_err(|e| other(e.to_string()))?;
    if out.status.success() {
        mark_verified(hub, id);
        Ok(format!(
            "Connection works: the server accepted the key of {}.",
            agent.name
        ))
    } else {
        let why = String::from_utf8_lossy(&out.stderr)
            .lines()
            .rev()
            .find(|l| !l.trim().is_empty())
            .unwrap_or("the SSH server refused the connection")
            .trim()
            .to_string();
        Err(other(hub.redact(&clean_ssh_error(&why))))
    }
}

/// The SSH servers visible to one agent, for the system prompt.
pub fn allowed_servers(hub: &Hub, agent: &Agent) -> Vec<SshServer> {
    hub.store
        .all::<SshServer>()
        .unwrap_or_default()
        .into_iter()
        .filter(|s| s.agents.iter().any(|a| a == &agent.id))
        .collect()
}

pub fn ssh_alias_public(server: &SshServer) -> String {
    ssh_alias(server)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key() -> &'static str {
        "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIOMqqnkVzrm0SdG6UOoqKLsabgH5C9okWi0dh2l9GKJl"
    }

    #[test]
    fn errors_have_no_command_prefix() {
        let clean =
            clean_ssh_error("smidvi: ssh: connect to host 192.0.2.1 port 22: Connection refused");
        assert_eq!(
            clean,
            "connect to host 192.0.2.1 port 22: Connection refused"
        );
        assert!(!clean.contains("smidvi:") && !clean.contains("ssh:"));
        let clean = clean_ssh_error("smidvi: ssh: Permission denied (publickey).");
        assert_eq!(clean, "Permission denied (publickey).");
        assert_eq!(clean_ssh_error("plain error"), "plain error");
    }

    #[test]
    fn host_names_and_known_hosts_are_safe() {
        assert!(!valid_host("bad%host"));
        assert!(!valid_host("bad host"));
        assert!(!valid_user("bad%user"));
        assert!(!valid_user("bad:user"));
        assert!(valid_host("2001:db8::1"));
        let mut s = SshServer {
            host: "2001:db8::1".into(),
            port: 22,
            host_key: key().into(),
            ..Default::default()
        };
        assert!(known_hosts_line(&s).starts_with("2001:db8::1 "));
        s.port = 2222;
        assert!(known_hosts_line(&s).starts_with("[2001:db8::1]:2222 "));
        assert!(!known_hosts_line(&s).starts_with("[2001:db8::1]:22 "));
    }
}
