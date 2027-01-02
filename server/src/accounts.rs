//! AI accounts: official login commands in a fresh home, keys, and bringing only the
//! login files to an agent without sharing its settings folder.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Arc;
use std::time::Duration;

use base64::Engine;
use serde::{Deserialize, Serialize};
use smidvi_shared::{Account, AccountKind, AccountStatus, Agent, Fault, RightsMode, Service};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt};
use tokio::process::{Child, ChildStdin, Command};
use tokio::sync::{mpsc, oneshot};

use crate::hub::{Hub, db};
use crate::reply::random;
use crate::store::Store;
use crate::vault::Vault;
use crate::{boxes, clock};

pub struct LoginHandle {
    pub stdin: Option<ChildStdin>,
    pub kill: Option<oneshot::Sender<()>>,
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum Payload {
    Files {
        files: BTreeMap<String, String>,
    },
    Key {
        key: String,
        #[serde(default)]
        base_url: String,
        #[serde(default)]
        model: String,
        #[serde(default)]
        models: Vec<String>,
        #[serde(default)]
        provider: String,
    },
}

fn strip_ansi(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' {
            if chars.peek() == Some(&'[') {
                chars.next();
                for n in chars.by_ref() {
                    if ('@'..='~').contains(&n) {
                        break;
                    }
                }
            }
            continue;
        }
        if c == '\r' || ('\u{2800}'..='\u{28ff}').contains(&c) {
            continue;
        }
        out.push(c);
    }
    out
}

/// Login programs write their progress to the page, so hide credential fields before storing
/// or publishing their output. Some CLIs print JSON, others print `access_token=...` lines.
fn sanitize_login_output(text: &str) -> String {
    let clean = strip_ansi(text);
    if let Ok(mut value) = serde_json::from_str::<serde_json::Value>(&clean) {
        fn hide(value: &mut serde_json::Value, field: Option<&str>) {
            if field.is_some_and(token_field) {
                *value = serde_json::Value::String("[hidden]".into());
                return;
            }
            match value {
                serde_json::Value::Array(items) => {
                    for item in items {
                        hide(item, field);
                    }
                }
                serde_json::Value::Object(items) => {
                    for (key, item) in items {
                        hide(item, Some(key));
                    }
                }
                _ => {}
            }
        }
        hide(&mut value, None);
        return serde_json::to_string(&value).unwrap_or_else(|_| "[login output hidden]".into());
    }

    let mut out = String::with_capacity(clean.len());
    let mut copied = 0;
    let chars: Vec<(usize, char)> = clean.char_indices().collect();
    for (index, (at, ch)) in chars.iter().enumerate() {
        if *ch != '=' && *ch != ':' {
            continue;
        }
        let start = chars[..index]
            .iter()
            .rposition(|(_, c)| c.is_whitespace() || "{[(,;?".contains(*c))
            .map_or(0, |n| chars[n].0 + chars[n].1.len_utf8());
        let field = clean[start..*at].trim_matches(['"', '\'', '`']);
        if !token_field(field) || start < copied {
            continue;
        }
        let mut value_start = at + ch.len_utf8();
        while clean[value_start..].starts_with([' ', '\t', '"', '\'', '`']) {
            value_start += clean[value_start..].chars().next().unwrap().len_utf8();
        }
        let is_header = matches!(
            field
                .chars()
                .filter(char::is_ascii_alphanumeric)
                .collect::<String>()
                .to_ascii_lowercase()
                .as_str(),
            "authorization" | "cookie" | "setcookie"
        );
        let value_end = clean[value_start..]
            .char_indices()
            .find(|(_, c)| {
                if is_header {
                    *c == ',' || *c == ';' || *c == '\n' || *c == '\r'
                } else {
                    c.is_whitespace() || "&;,}]".contains(*c) || *c == '"' || *c == '\''
                }
            })
            .map_or(clean.len(), |(n, _)| value_start + n);
        if value_start == value_end {
            continue;
        }
        out.push_str(&clean[copied..value_start]);
        out.push_str("[hidden]");
        copied = value_end;
    }
    out.push_str(&clean[copied..]);
    out
}

fn last_chars(text: &str, most: usize) -> String {
    if text.len() <= most {
        return text.to_string();
    }
    let mut at = text.len() - most;
    while !text.is_char_boundary(at) {
        at += 1;
    }
    text[at..].to_string()
}

fn private_environment_name(name: &std::ffi::OsStr) -> bool {
    let name = name.to_string_lossy().to_ascii_uppercase();
    name.starts_with("SMIDVI_")
        || [
            "_KEY",
            "KEY_",
            "TOKEN",
            "SECRET",
            "PASSWORD",
            "CREDENTIAL",
            "AUTH",
            "COOKIE",
            "SSH_AUTH_SOCK",
            "HTTP_PROXY",
            "HTTPS_PROXY",
            "ALL_PROXY",
        ]
        .iter()
        .any(|part| name.contains(part))
}

fn inherit_account_environment(cmd: &mut Command) {
    for (name, value) in std::env::vars_os() {
        if !private_environment_name(&name) {
            cmd.env(name, value);
        }
    }
}

#[cfg(windows)]
fn quote_cmd_arg(text: &str) -> String {
    format!("\"{}\"", text.replace('"', "\\\""))
}

#[cfg(windows)]
fn program_command(program: &str, args: &[&str]) -> Command {
    use std::os::windows::process::CommandExt;
    let path_env = std::env::var_os("PATH").unwrap_or_default();
    let mut found: Option<PathBuf> = None;
    let has_sep = program.contains('\\') || program.contains('/');
    let candidates: Vec<PathBuf> = if has_sep {
        let base = PathBuf::from(program);
        let has_known_ext = base.extension().and_then(|e| e.to_str()).is_some_and(|e| {
            ["exe", "cmd", "bat"]
                .iter()
                .any(|k| e.eq_ignore_ascii_case(k))
        });
        if has_known_ext {
            vec![base]
        } else {
            ["exe", "cmd", "bat"]
                .iter()
                .map(|ext| PathBuf::from(format!("{program}.{ext}")))
                .collect()
        }
    } else {
        std::env::split_paths(&path_env)
            .flat_map(|dir| {
                ["exe", "cmd", "bat"]
                    .iter()
                    .map(move |ext| dir.join(format!("{program}.{ext}")))
            })
            .collect()
    };
    for c in candidates {
        if c.is_file() {
            found = Some(c);
            break;
        }
    }
    let Some(path) = found else {
        let mut cmd = Command::new(program);
        cmd.args(args);
        return cmd;
    };
    let is_script = path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("cmd") || e.eq_ignore_ascii_case("bat"));
    if is_script {
        let path_text = path.to_string_lossy().to_string();
        let mut line = quote_cmd_arg(&path_text);
        for a in args {
            line.push(' ');
            line.push_str(&quote_cmd_arg(a));
        }
        let mut cmd = Command::new("cmd.exe");
        cmd.raw_arg(format!("/D /S /C \"{line}\""));
        cmd.creation_flags(0x0800_0000);
        cmd
    } else {
        let mut cmd = Command::new(&path);
        cmd.args(args);
        cmd.creation_flags(0x0800_0000);
        cmd
    }
}

#[cfg(not(windows))]
fn program_command(program: &str, args: &[&str]) -> Command {
    let mut cmd = Command::new(program);
    cmd.args(args);
    cmd
}

#[cfg(windows)]
fn windows_login_program(service: Service) -> bool {
    let _ = service;
    true
}

fn login_command(service: Service) -> Result<(&'static str, Vec<&'static str>), String> {
    match service.canonical() {
        Service::Claude => Ok(("claude", vec!["auth", "login"])),
        Service::Codex => Ok(("codex", vec!["login", "--device-auth"])),
        Service::Antigravity => Ok(("antigravity", vec!["login", "--no-browser"])),
        Service::Opencode => Ok((
            "opencode",
            vec![
                "auth",
                "login",
                "opencode",
                "--method",
                "device",
                "--standalone",
            ],
        )),
        Service::Qwen | Service::QwenTokenPlan => Err(
            "this service uses an API key in Smidvi; add a key instead of a browser login".into(),
        ),
    }
}

fn workspace(hub: &Hub, id: &str) -> PathBuf {
    hub.config.data.join("accounts").join(id)
}

fn login_home(hub: &Hub, id: &str) -> PathBuf {
    workspace(hub, id).join("home")
}

fn make_private_dir(path: &Path) -> Result<(), String> {
    std::fs::create_dir_all(path).map_err(|e| format!("{}: {e}", path.display()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o700));
    }
    Ok(())
}

fn write_private(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        make_private_dir(dir)?;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(path)
            .map_err(|e| format!("{}: {e}", path.display()))?;
        use std::io::Write;
        file.write_all(bytes)
            .and_then(|_| file.flush())
            .map_err(|e| e.to_string())
    }
    #[cfg(not(unix))]
    {
        std::fs::write(path, bytes).map_err(|e| e.to_string())
    }
}

fn b64(bytes: &[u8]) -> String {
    base64::engine::general_purpose::STANDARD.encode(bytes)
}

fn unb64(text: &str) -> Result<Vec<u8>, String> {
    base64::engine::general_purpose::STANDARD
        .decode(text)
        .map_err(|_| "the login data is damaged".to_string())
}

/// How long one interactive login may take.
const LOGIN_LIMIT: Duration = Duration::from_secs(15 * 60);

/// Marks logins that a restart cut off as failed, removes their temporary folders,
/// and merges legacy `qwen_token_plan` accounts/agents into the unified `qwen` service.
pub fn recover_startup(hub: &Hub) -> Result<(), Fault> {
    for mut a in db(hub.store.all::<Account>())? {
        if a.service == Service::QwenTokenPlan {
            a.service = Service::Qwen;
            db(hub.store.put(&a))?;
            hub.live().publish(smidvi_shared::Event::Account(a.clone()));
        }
        if a.kind != AccountKind::Login {
            continue;
        }
        if a.status == AccountStatus::Pending {
            a.status = AccountStatus::Problem;
            a.problem = "the login was stopped by a restart; start it again".into();
            a.detail.clear();
            db(hub.store.put(&a))?;
            hub.live().publish(smidvi_shared::Event::Account(a.clone()));
        }
        if a.status == AccountStatus::Problem {
            let _ = std::fs::remove_dir_all(workspace(hub, &a.id));
        }
    }
    if hub.find_brain("qwen").is_some() {
        for mut ag in db(hub.store.all::<Agent>())? {
            let mut changed = false;
            if ag.brain == "qwen_token_plan" {
                ag.brain = "qwen".into();
                changed = true;
            }
            for fb in &mut ag.fallbacks {
                if fb.brain == "qwen_token_plan" {
                    fb.brain = "qwen".into();
                    changed = true;
                }
            }
            if changed {
                db(hub.store.put(&ag))?;
                hub.live().publish(smidvi_shared::Event::Agent(ag));
            }
        }
    }
    let _ = std::fs::remove_dir_all(hub.config.data.join("checks"));
    Ok(())
}

pub async fn start_login(hub: &Arc<Hub>, service: Service, name: &str) -> Result<Account, Fault> {
    if let Err(why) = login_command(service) {
        return Err(Fault::Other(why));
    }
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 60 {
        return Err(Fault::Empty);
    }
    let id = random(8);
    let home = login_home(hub, &id);
    for sub in [
        "",
        ".claude",
        ".codex",
        ".config",
        ".local/share",
        ".local/state",
        ".cache",
        ".qwen",
        ".gemini",
    ] {
        make_private_dir(&home.join(sub)).map_err(Fault::Other)?;
    }
    let now = clock::now();
    let account = Account {
        id: id.clone(),
        service,
        name: name.to_string(),
        kind: AccountKind::Login,
        status: AccountStatus::Pending,
        at: now,
        generation: 0,
        ..Default::default()
    };
    db(hub.store.put(&account))?;
    hub.live()
        .publish(smidvi_shared::Event::Account(account.clone()));

    let (program, args) = login_command(service).map_err(Fault::Other)?;
    let mut cmd = program_command(program, &args);
    cmd.env_clear();
    inherit_account_environment(&mut cmd);
    cmd.env("HOME", &home)
        .env("TERM", "dumb")
        .env("NO_BROWSER", "1")
        .env("XDG_CONFIG_HOME", home.join(".config"))
        .env("XDG_DATA_HOME", home.join(".local/share"))
        .env("XDG_STATE_HOME", home.join(".local/state"))
        .env("XDG_CACHE_HOME", home.join(".cache"))
        .env("CLAUDE_CONFIG_DIR", home.join(".claude"))
        .env("CODEX_HOME", home.join(".codex"))
        .env("ANTIGRAVITY_GEMINI_DIR", home.join(".gemini"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    #[cfg(unix)]
    cmd.process_group(0);
    let mut child = match cmd.spawn() {
        Ok(child) => child,
        Err(e) => {
            let _ = std::fs::remove_dir_all(workspace(hub, &id));
            if db(hub.store.drop_pending_account(&id, account.generation)).unwrap_or(false) {
                hub.live().publish(smidvi_shared::Event::AccountGone { id });
            }
            return Err(Fault::Other(format!("{program}: {e}")));
        }
    };
    let stdin = child.stdin.take();
    let (kill_tx, kill_rx) = oneshot::channel();
    if let Some(handle) = hub.logins.lock().await.insert(
        id.clone(),
        LoginHandle {
            stdin,
            kill: Some(kill_tx),
        },
    ) {
        if let Some(mut old) = handle.stdin {
            let _ = old.shutdown().await;
        }
        if let Some(k) = handle.kill {
            let _ = k.send(());
        }
    }
    let hub2 = hub.clone();
    tokio::spawn(async move {
        let outcome = run_login(&hub2, &id, service, child, &home, kill_rx, LOGIN_LIMIT).await;
        if let Some(result) = outcome {
            let workspace_dir = workspace(&hub2, &id);
            let payload = result.and_then(|files| {
                let data =
                    serde_json::to_vec(&Payload::Files { files }).map_err(|e| e.to_string())?;
                hub2.vault
                    .seal("account", &data)
                    .map_err(|f| format!("{f:?}"))
            });
            if let Some(mut a) = db(hub2.store.get::<Account>(&id)).ok().flatten() {
                let expected_generation = a.generation;
                match &payload {
                    Ok(_) => {
                        a.status = AccountStatus::Connected;
                        a.detail.clear();
                        a.problem.clear();
                        a.note.clear();
                        a.checked = Some(clock::now());
                        a.generation = a.generation.saturating_add(1);
                    }
                    Err(e) => {
                        a.status = AccountStatus::Problem;
                        a.problem = hub2.redact(&last_chars(e, 500));
                    }
                }
                if db(hub2.store.finish_pending_account(
                    &a,
                    expected_generation,
                    payload.as_deref().ok(),
                ))
                .unwrap_or(false)
                {
                    hub2.refresh_redactions();
                    let _ = crate::pool::wake(&hub2, &id);
                    hub2.live().publish(smidvi_shared::Event::Account(a));
                }
            }
            let _ = std::fs::remove_dir_all(workspace_dir);
        }
    });
    crate::push::signin_request(hub, &account);
    Ok(account)
}

async fn run_login(
    hub: &Arc<Hub>,
    id: &str,
    service: Service,
    mut child: Child,
    home: &Path,
    mut kill_rx: oneshot::Receiver<()>,
    limit: Duration,
) -> Option<Result<BTreeMap<String, String>, String>> {
    #[cfg(unix)]
    let pid = child.id().and_then(rustix_pid);
    #[cfg(windows)]
    let task_pid = child.id();
    let (tx, mut rx) = mpsc::channel::<String>(128);
    let mut reads = Vec::new();
    if let Some(out) = child.stdout.take() {
        let tx = tx.clone();
        reads.push(tokio::spawn(async move {
            let mut lines = tokio::io::BufReader::new(out).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                if tx.send(line).await.is_err() {
                    break;
                }
            }
        }));
    }
    if let Some(err) = child.stderr.take() {
        let tx = tx.clone();
        reads.push(tokio::spawn(async move {
            let mut lines = tokio::io::BufReader::new(err).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                if tx.send(line).await.is_err() {
                    break;
                }
            }
        }));
    }
    drop(tx);
    let mut detail = String::new();
    let mut update = |line: String| {
        let clean = sanitize_login_output(&line);
        if clean.trim().is_empty() {
            return;
        }
        detail.push_str(clean.trim_end());
        detail.push('\n');
        detail = last_chars(&detail, 8000);
        if let Some(mut a) = db(hub.store.get::<Account>(id)).ok().flatten() {
            if a.status != AccountStatus::Pending {
                return;
            }
            a.detail = detail.clone();
            if db(hub.store.update_pending_account(&a)).unwrap_or(false) {
                hub.live().publish(smidvi_shared::Event::Account(a));
            }
        }
    };
    let wait = child.wait();
    tokio::pin!(wait);
    let mut killed = false;
    let mut timed_out = false;
    let mut status = None;
    let deadline = tokio::time::Instant::now() + limit;
    loop {
        tokio::select! {
            got = &mut wait => {
                status = Some(got.map_err(|e| e.to_string()));
                break;
            }
            line = rx.recv() => {
                if let Some(line) = line {
                    update(line);
                }
            }
            _ = &mut kill_rx => {
                killed = true;
                #[cfg(unix)]
                if let Some(pid) = pid {
                    let _ = rustix::process::kill_process_group(
                        pid,
                        rustix::process::Signal::KILL,
                    );
                }
                #[cfg(windows)]
                if let Some(pid) = task_pid {
                    use std::os::windows::process::CommandExt;
                    let _ = std::process::Command::new("taskkill")
                        .args(["/PID", &pid.to_string(), "/T", "/F"])
                        .stdout(Stdio::null())
                        .stderr(Stdio::null())
                        .creation_flags(0x0800_0000)
                        .status();
                }
                let _ = wait.await;
                break;
            }
            _ = tokio::time::sleep_until(deadline) => {
                timed_out = true;
                #[cfg(unix)]
                if let Some(pid) = pid {
                    let _ = rustix::process::kill_process_group(
                        pid,
                        rustix::process::Signal::KILL,
                    );
                }
                #[cfg(windows)]
                if let Some(pid) = task_pid {
                    use std::os::windows::process::CommandExt;
                    let _ = std::process::Command::new("taskkill")
                        .args(["/PID", &pid.to_string(), "/T", "/F"])
                        .stdout(Stdio::null())
                        .stderr(Stdio::null())
                        .creation_flags(0x0800_0000)
                        .status();
                }
                let _ = wait.await;
                break;
            }
        }
    }
    let _ = tokio::time::timeout(Duration::from_millis(500), async {
        for r in reads {
            let _ = r.await;
        }
    })
    .await;
    while let Ok(line) = rx.try_recv() {
        update(line);
    }
    hub.logins.lock().await.remove(id);
    if killed {
        return None;
    }
    if timed_out {
        return Some(Err("the login took too long; start it again".into()));
    }
    let status = match status {
        Some(Ok(s)) => s,
        Some(Err(e)) => return Some(Err(format!("the login program failed: {e}"))),
        None => return Some(Err("the login program stopped".into())),
    };
    if !status.success() {
        let why = detail
            .lines()
            .rev()
            .find(|l| !l.trim().is_empty())
            .unwrap_or("the login program stopped");
        return Some(Err(last_chars(why, 400)));
    }
    Some(capture(service, home).await)
}

#[cfg(unix)]
fn rustix_pid(pid: u32) -> Option<rustix::process::Pid> {
    rustix::process::Pid::from_raw(pid as i32)
}

fn read_auth_file(path: &Path) -> Option<String> {
    let bytes = std::fs::read(path).ok()?;
    (bytes.len() <= (256 << 10)).then(|| b64(&bytes))
}

async fn export_opencode_auth(home: &Path) -> Option<Vec<u8>> {
    let mut cmd = program_command("opencode", &["auth", "export", "--standalone"]);
    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    command_env(&mut cmd, home, Service::Opencode);
    #[cfg(unix)]
    cmd.process_group(0);
    let child = cmd.spawn().ok()?;
    let output = tokio::time::timeout(Duration::from_secs(15), child.wait_with_output())
        .await
        .ok()?
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let parsed: serde_json::Value = serde_json::from_slice(&output.stdout).ok()?;
    if parsed.as_array().is_some_and(|list| !list.is_empty()) && output.stdout.len() <= (256 << 10)
    {
        Some(output.stdout)
    } else {
        None
    }
}

async fn import_opencode_auth(home: &Path, export_file: &Path) -> Result<(), String> {
    let arg = export_file.display().to_string();
    let mut cmd = program_command("opencode", &["auth", "import", "--standalone", &arg]);
    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    command_env(&mut cmd, home, Service::Opencode);
    #[cfg(unix)]
    cmd.process_group(0);
    let child = cmd
        .spawn()
        .map_err(|e| format!("opencode is not available: {e}"))?;
    let output = match tokio::time::timeout(Duration::from_secs(15), child.wait_with_output()).await
    {
        Ok(Ok(output)) => output,
        Ok(Err(e)) => return Err(format!("opencode: {e}")),
        Err(_) => return Err("opencode auth import did not answer in time".into()),
    };
    if output.status.success() {
        Ok(())
    } else {
        let why = clean_command_output(&output.stdout, &output.stderr);
        Err(format!(
            "opencode could not import its login: {}",
            last_chars(why.trim(), 200)
        ))
    }
}

async fn capture(service: Service, home: &Path) -> Result<BTreeMap<String, String>, String> {
    let mut files = BTreeMap::new();
    match service {
        Service::Claude => {
            let path = home.join(".claude/.credentials.json");
            let data = read_auth_file(&path)
                .ok_or("the login finished but Claude wrote no credentials")?;
            files.insert(".credentials.json".into(), data);
        }
        Service::Codex => {
            let path = home.join(".codex/auth.json");
            let data =
                read_auth_file(&path).ok_or("the login finished but Codex wrote no auth.json")?;
            files.insert("auth.json".into(), data);
        }
        Service::Opencode => {
            let path = home.join(".local/share/opencode/auth.json");
            if let Some(data) = read_auth_file(&path) {
                files.insert("auth.json".into(), data);
            } else if let Some(exported) = export_opencode_auth(home).await {
                files.insert("auth-export.json".into(), b64(&exported));
            } else {
                return Err("the login finished but OpenCode wrote no credentials".into());
            }
        }
        Service::Antigravity => {
            let mut stack = vec![(home.to_path_buf(), 0usize)];
            while let Some((dir, depth)) = stack.pop() {
                if depth > 5 {
                    continue;
                }
                let Ok(list) = std::fs::read_dir(&dir) else {
                    continue;
                };
                for entry in list.flatten() {
                    let path = entry.path();
                    let name = entry.file_name().to_string_lossy().to_string();
                    if path.is_dir() {
                        if !matches!(
                            name.as_str(),
                            "cache" | "conversations" | "logs" | "brain" | "node_modules"
                        ) {
                            stack.push((path, depth + 1));
                        }
                    } else if let Ok(rel) = path.strip_prefix(home) {
                        let key = rel.to_string_lossy().replace('\\', "/");
                        let lower = key.to_lowercase();
                        if key == ".gemini/antigravity-cli/settings.json"
                            || key == ".gemini/antigravity-cli/hooks.json"
                        {
                            continue;
                        }
                        if ["auth", "cred", "oauth", "token", "keyring"]
                            .iter()
                            .any(|w| lower.contains(w))
                            && let Some(data) = read_auth_file(&path)
                        {
                            files.insert(key, data);
                        }
                    }
                }
            }
            if files.is_empty() {
                return Err("the login finished but no credentials were found".into());
            }
        }
        Service::Qwen | Service::QwenTokenPlan => {
            return Err("this service uses an API key".into());
        }
    }
    Ok(files)
}

/// The providers for which a key account can be added for OpenCode.
pub fn provider_env(provider: &str) -> Option<&'static str> {
    match provider.trim().to_ascii_lowercase().as_str() {
        "opencode" => Some("OPENCODE_API_KEY"),
        "openai" => Some("OPENAI_API_KEY"),
        "anthropic" => Some("ANTHROPIC_API_KEY"),
        "google" => Some("GEMINI_API_KEY"),
        "openrouter" => Some("OPENROUTER_API_KEY"),
        "deepseek" => Some("DEEPSEEK_API_KEY"),
        "xai" => Some("XAI_API_KEY"),
        "groq" => Some("GROQ_API_KEY"),
        "mistral" => Some("MISTRAL_API_KEY"),
        "together" => Some("TOGETHER_API_KEY"),
        "fireworks" => Some("FIREWORKS_API_KEY"),
        "cerebras" => Some("CEREBRAS_API_KEY"),
        "cohere" => Some("COHERE_API_KEY"),
        _ => None,
    }
}

fn clean_base_url(text: &str) -> Result<String, Fault> {
    let url = text.trim().trim_end_matches('/').to_string();
    if url.is_empty() {
        return Ok(url);
    }
    let ok = (url.starts_with("https://") || url.starts_with("http://"))
        && url.len() <= 500
        && !url.chars().any(char::is_whitespace)
        && !url.chars().any(char::is_control);
    if !ok {
        return Err(Fault::Other(
            "the service address must start with https:// or http://".into(),
        ));
    }
    Ok(url)
}

fn normalize_models(model: &str, models: &[String]) -> Result<(String, Vec<String>), Fault> {
    let mut default_model = model.trim().to_string();
    if default_model.len() > 200 || default_model.chars().any(char::is_control) {
        return Err(Fault::Other("the model name is not valid".into()));
    }
    let mut list = Vec::new();
    for raw in models {
        let item = raw.trim();
        if item.is_empty() {
            continue;
        }
        if item.len() > 200 || item.chars().any(char::is_control) {
            return Err(Fault::Other("the model name is not valid".into()));
        }
        if !list.iter().any(|existing: &String| existing == item) {
            list.push(item.to_string());
        }
        if list.len() > 100 {
            return Err(Fault::Other("choose at most 100 models".into()));
        }
    }
    if !default_model.is_empty() && !list.iter().any(|m| m == &default_model) {
        if list.len() == 100 {
            return Err(Fault::Other(
                "choose at most 100 models including the default".into(),
            ));
        }
        list.insert(0, default_model.clone());
    }
    if default_model.is_empty()
        && let Some(first) = list.first()
    {
        default_model = first.clone();
    }
    Ok((default_model, list))
}

#[allow(clippy::too_many_arguments)]
pub async fn add_key(
    hub: &Arc<Hub>,
    service: Service,
    name: &str,
    key: &str,
    base_url: &str,
    model: &str,
    models: &[String],
    provider: &str,
) -> Result<Account, Fault> {
    let raw_service = service;
    let service = service.canonical();
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 60 {
        return Err(Fault::Empty);
    }
    let key = key.trim();
    if key.is_empty() || key.len() > 16_384 || key.chars().any(char::is_control) {
        return Err(Fault::Empty);
    }
    let base_url = clean_base_url(base_url)?;
    let (model, models) = normalize_models(model, models)?;
    let provider = if service == Service::Opencode {
        let p = if provider.trim().is_empty() {
            "opencode".to_string()
        } else {
            provider.trim().to_ascii_lowercase()
        };
        if provider_env(&p).is_none() {
            return Err(Fault::Other("choose one of the known providers".into()));
        }
        p
    } else {
        String::new()
    };
    if raw_service == Service::Qwen && (base_url.is_empty() || model.is_empty()) {
        return Err(Fault::Other(
            "Qwen needs both a service address and a model".into(),
        ));
    }
    let id = random(8);
    let data = serde_json::to_vec(&Payload::Key {
        key: key.into(),
        base_url: base_url.clone(),
        model: model.clone(),
        models: models.clone(),
        provider: provider.clone(),
    })
    .map_err(|e| Fault::Other(e.to_string()))?;
    let sealed = hub.vault.seal("account", &data)?;
    let now = clock::now();
    let account = Account {
        id: id.clone(),
        service,
        name: name.to_string(),
        kind: AccountKind::Key,
        status: AccountStatus::Connected,
        at: now,
        checked: Some(now),
        generation: 1,
        base_url,
        model,
        models,
        provider,
        note:
            "Only the stored key was checked; the service was not asked yet. Press Check to ask it."
                .into(),
        ..Default::default()
    };
    db(hub.store.put_account_data(&id, &sealed))?;
    db(hub.store.put(&account))?;
    hub.refresh_redactions();
    hub.live()
        .publish(smidvi_shared::Event::Account(account.clone()));
    Ok(account)
}

pub async fn update_key(
    hub: &Arc<Hub>,
    id: &str,
    key: &str,
    base_url: &str,
    model: &str,
    models: &[String],
    provider: &str,
) -> Result<Account, Fault> {
    let mut account: Account = db(hub.store.get(id))?.ok_or(Fault::Gone)?;
    if account.kind != AccountKind::Key {
        return Err(Fault::Other("only a key account can be edited".into()));
    }
    let existing_key = match load_payload(hub, id)? {
        Payload::Key { key, .. } => key,
        Payload::Files { .. } => {
            return Err(Fault::Other("only a key account can be edited".into()));
        }
    };
    let trimmed_key = key.trim();
    let final_key = if trimmed_key.is_empty() {
        existing_key
    } else {
        if trimmed_key.len() > 16_384 || trimmed_key.chars().any(char::is_control) {
            return Err(Fault::Empty);
        }
        trimmed_key.to_string()
    };
    let base_url = clean_base_url(base_url)?;
    let (model, models) = normalize_models(model, models)?;
    let service = account.service.canonical();
    let provider = if service == Service::Opencode {
        let p = if provider.trim().is_empty() {
            if account.provider.is_empty() {
                "opencode".to_string()
            } else {
                account.provider.clone()
            }
        } else {
            provider.trim().to_ascii_lowercase()
        };
        if provider_env(&p).is_none() {
            return Err(Fault::Other("choose one of the known providers".into()));
        }
        p
    } else {
        String::new()
    };
    if service == Service::Qwen && (base_url.is_empty() || model.is_empty()) {
        return Err(Fault::Other(
            "Qwen needs both a service address and a model".into(),
        ));
    }
    let data = serde_json::to_vec(&Payload::Key {
        key: final_key,
        base_url: base_url.clone(),
        model: model.clone(),
        models: models.clone(),
        provider: provider.clone(),
    })
    .map_err(|e| Fault::Other(e.to_string()))?;
    let sealed = hub.vault.seal("account", &data)?;
    account.service = service;
    account.base_url = base_url;
    account.model = model;
    account.models = models;
    account.provider = provider;
    account.generation = account.generation.saturating_add(1);
    account.status = AccountStatus::Connected;
    account.problem.clear();
    account.checked = Some(clock::now());
    account.note = "Settings saved. Press Check to verify the endpoint and models.".into();
    db(hub.store.put_account_data(id, &sealed))?;
    db(hub.store.put(&account))?;
    for agent in db(hub.store.all::<Agent>())? {
        if agent.account.as_deref() == Some(id)
            || agent
                .fallbacks
                .iter()
                .any(|f| f.account.as_deref() == Some(id))
        {
            crate::run::reset_agent(hub, &agent.id);
        }
    }
    hub.refresh_redactions();
    let _ = crate::pool::wake(hub, id);
    hub.live()
        .publish(smidvi_shared::Event::Account(account.clone()));
    Ok(account)
}

pub async fn fetch_models(
    hub: &Arc<Hub>,
    service: Service,
    base_url: &str,
    key: &str,
    account_id: Option<&str>,
) -> Result<Vec<String>, Fault> {
    let base_url = clean_base_url(base_url)?;
    if base_url.is_empty() {
        return Err(Fault::Other(
            "Enter an endpoint URL starting with https:// or http://".into(),
        ));
    }
    let trimmed_key = key.trim();
    let api_key = if !trimmed_key.is_empty() {
        if trimmed_key.len() > 16_384 || trimmed_key.chars().any(char::is_control) {
            return Err(Fault::Empty);
        }
        trimmed_key.to_string()
    } else if let Some(id) = account_id.filter(|s| !s.is_empty()) {
        let account: Account = db(hub.store.get(id))?.ok_or(Fault::Gone)?;
        if account.service.canonical() != service.canonical() || account.kind != AccountKind::Key {
            return Err(Fault::Other(
                "this account does not match the selected service".into(),
            ));
        }
        match load_payload(hub, id)? {
            Payload::Key { key, .. } => key,
            Payload::Files { .. } => return Err(Fault::Empty),
        }
    } else {
        return Err(Fault::Empty);
    };
    fetch_models_http(&base_url, &api_key)
        .await
        .map_err(|why| Fault::Other(hub.redact(&why)))
}

pub async fn send_code(hub: &Arc<Hub>, id: &str, code: &str) -> Result<(), Fault> {
    let account: Account = db(hub.store.get(id))?.ok_or(Fault::Gone)?;
    if account.status != AccountStatus::Pending || account.kind != AccountKind::Login {
        return Err(Fault::Gone);
    }
    let mut logins = hub.logins.lock().await;
    let handle = logins.get_mut(id).ok_or(Fault::Gone)?;
    let stdin = handle.stdin.as_mut().ok_or(Fault::Gone)?;
    let line = format!("{}\n", code.trim());
    stdin
        .write_all(line.as_bytes())
        .await
        .map_err(|_| Fault::Other("the login program is not waiting for a code".into()))?;
    stdin
        .flush()
        .await
        .map_err(|_| Fault::Other("the login program is not waiting for a code".into()))?;
    Ok(())
}

pub async fn cancel(hub: &Arc<Hub>, id: &str) -> Result<(), Fault> {
    if let Some(handle) = hub.logins.lock().await.remove(id)
        && let Some(k) = handle.kill
    {
        let _ = k.send(());
    }
    if db(hub.store.drop_pending_account(id, 0))? {
        hub.live()
            .publish(smidvi_shared::Event::AccountGone { id: id.into() });
    }
    let _ = std::fs::remove_dir_all(workspace(hub, id));
    hub.refresh_redactions();
    Ok(())
}

/// Starts a fresh login with the same service and name after a failure.
pub async fn retry(hub: &Arc<Hub>, id: &str) -> Result<Account, Fault> {
    let old: Account = db(hub.store.get(id))?.ok_or(Fault::Gone)?;
    if old.kind != AccountKind::Login {
        return Err(Fault::Other("only a login can be retried".into()));
    }
    if let Some(handle) = hub.logins.lock().await.remove(id)
        && let Some(k) = handle.kill
    {
        let _ = k.send(());
    }
    let _ = std::fs::remove_dir_all(workspace(hub, id));
    db(hub.store.drop_account(id))?;
    crate::pool::forget(hub, id);
    hub.refresh_redactions();
    hub.live()
        .publish(smidvi_shared::Event::AccountGone { id: id.into() });
    start_login(hub, old.service, &old.name).await
}

pub async fn check(hub: &Arc<Hub>, id: &str) -> Result<Account, Fault> {
    // A running agent can refresh the login (generation +1) or the account can be
    // renamed while the check runs. Then the check result belongs to an old row, so
    // read the account again and check once more instead of failing the button.
    for _ in 0..4 {
        if let Some(account) = check_once(hub, id).await? {
            return Ok(account);
        }
    }
    Err(Fault::Other(
        "the account kept changing while it was being checked; check it again".into(),
    ))
}

/// One check round. `Ok(None)` means the row changed meanwhile and nothing was written.
async fn check_once(hub: &Arc<Hub>, id: &str) -> Result<Option<Account>, Fault> {
    let mut a: Account = db(hub.store.get(id))?.ok_or(Fault::Gone)?;
    let before = a.clone();
    if a.status == AccountStatus::Pending {
        return Err(Fault::Other("this login is still waiting".into()));
    }
    let result = match load_payload(hub, id) {
        Ok(payload) => check_payload(hub, &mut a, payload).await,
        Err(e) => Err(match e {
            Fault::Other(t) => t,
            other => format!("{other:?}"),
        }),
    };
    a.checked = Some(clock::now());
    match result {
        Ok(note) => {
            a.status = AccountStatus::Connected;
            a.problem.clear();
            a.note = note;
        }
        Err(why) => {
            a.status = AccountStatus::Problem;
            a.problem = hub.redact(&last_chars(&why, 500));
            a.note.clear();
        }
    }
    if !db(hub.store.put_account_if_unchanged(&before, &a))? {
        return if db(hub.store.get::<Account>(id))?.is_none() {
            Err(Fault::Gone)
        } else {
            Ok(None)
        };
    }
    if a.status == AccountStatus::Connected {
        crate::pool::signed_in(hub, id);
    }
    hub.live().publish(smidvi_shared::Event::Account(a.clone()));
    Ok(Some(a))
}

/// Only the name changes: the generation stays, so no agent starts again or signs in again.
pub fn rename(hub: &Hub, id: &str, name: &str) -> Result<Account, Fault> {
    let name = name.trim();
    if name.is_empty() {
        return Err(Fault::Empty);
    }
    if name.chars().count() > 60 || name.chars().any(char::is_control) {
        return Err(Fault::TooLong);
    }
    let before: Account = db(hub.store.get(id))?.ok_or(Fault::Gone)?;
    if before.status == AccountStatus::Pending {
        return Err(Fault::Other("this login is still waiting".into()));
    }
    let account = db(hub.store.rename_account(id, name))?.ok_or(Fault::Gone)?;
    hub.live()
        .publish(smidvi_shared::Event::Account(account.clone()));
    Ok(account)
}

fn check_command(service: Service) -> Option<(&'static str, Vec<&'static str>)> {
    match service {
        Service::Claude => Some(("claude", vec!["auth", "status", "--json"])),
        Service::Codex => Some(("codex", vec!["login", "status"])),
        Service::Opencode => Some((
            "opencode",
            vec!["auth", "list", "--format", "json", "--standalone"],
        )),
        Service::Antigravity => Some(("antigravity", vec!["login", "--status"])),
        Service::Qwen | Service::QwenTokenPlan => None,
    }
}

/// Antigravity moved its login to another file. A login from before gets that name too,
/// and what the program renews later is found under it.
fn both_names(service: Service, files: &mut BTreeMap<String, String>) {
    const OLD: &str = ".gemini/antigravity-cli/antigravity-oauth-token-unified";
    const NEW: &str = ".gemini/antigravity-cli/antigravity-oauth-token";
    if service == Service::Antigravity
        && !files.contains_key(NEW)
        && let Some(data) = files.get(OLD).cloned()
    {
        files.insert(NEW.into(), data);
    }
}

fn command_env(cmd: &mut Command, home: &Path, service: Service) {
    cmd.env_clear();
    inherit_account_environment(cmd);
    cmd.env("HOME", home)
        .env("TERM", "dumb")
        .env("NO_BROWSER", "1")
        .env("XDG_CONFIG_HOME", home.join(".config"))
        .env("XDG_DATA_HOME", home.join(".local/share"))
        .env("XDG_STATE_HOME", home.join(".local/state"))
        .env("XDG_CACHE_HOME", home.join(".cache"))
        .env("CLAUDE_CONFIG_DIR", home.join(".claude"))
        .env("CODEX_HOME", home.join(".codex"))
        .env("ANTIGRAVITY_GEMINI_DIR", home.join(".gemini"));
    let _ = service;
}

async fn run_check_command(service: Service, home: &Path) -> Result<(bool, String), String> {
    let (program, args) = check_command(service).ok_or("no status command")?;
    let mut cmd = program_command(program, &args);
    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    command_env(&mut cmd, home, service);
    #[cfg(unix)]
    cmd.process_group(0);
    let child = cmd
        .spawn()
        .map_err(|e| format!("{program} is not available: {e}"))?;
    let output = match tokio::time::timeout(Duration::from_secs(25), child.wait_with_output()).await
    {
        Ok(Ok(output)) => output,
        Ok(Err(e)) => return Err(format!("{program}: {e}")),
        Err(_) => return Err(format!("{program} did not answer in time")),
    };
    let text = clean_command_output(&output.stdout, &output.stderr);
    Ok((output.status.success(), text))
}

/// What `antigravity login --status` says. It names the person, so its words stay here.
fn antigravity_status(ok: bool, output: &str) -> Result<String, String> {
    let lower = output.to_lowercase();
    if lower.contains("not signed in") || lower.contains("not logged in") {
        return Err("Antigravity reports that nobody is logged in".into());
    }
    if ok && lower.contains("signed in") {
        return Ok("Antigravity confirmed the login with `antigravity login --status`.".into());
    }
    // An older program does not know the question. The first message shows whether it works.
    Ok("Only the stored credential files were checked. This version of Antigravity gave no clear status; this does not prove the login works.".into())
}

fn clean_command_output(stdout: &[u8], stderr: &[u8]) -> String {
    sanitize_login_output(&format!(
        "{}\n{}",
        String::from_utf8_lossy(stdout),
        String::from_utf8_lossy(stderr)
    ))
}

fn parse_models_json(body: &str) -> Vec<String> {
    let Ok(val) = serde_json::from_str::<serde_json::Value>(body) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut push = |raw: &str| {
        let item = raw.trim();
        if !item.is_empty()
            && item.len() <= 200
            && !item.chars().any(char::is_control)
            && !out.iter().any(|existing: &String| existing == item)
            && out.len() < 500
        {
            out.push(item.to_string());
        }
    };
    let extract_arr = |arr: &[serde_json::Value], push: &mut dyn FnMut(&str)| {
        for item in arr {
            if let Some(s) = item.as_str() {
                push(s);
            } else if let Some(s) = item.get("id").and_then(|v| v.as_str()) {
                push(s);
            } else if let Some(s) = item.get("name").and_then(|v| v.as_str()) {
                push(s);
            }
        }
    };
    if let Some(arr) = val.get("data").and_then(|v| v.as_array()) {
        extract_arr(arr, &mut push);
    } else if let Some(arr) = val.get("models").and_then(|v| v.as_array()) {
        extract_arr(arr, &mut push);
    } else if let Some(arr) = val.as_array() {
        extract_arr(arr, &mut push);
    }
    out
}

async fn fetch_models_http(base_url: &str, key: &str) -> Result<Vec<String>, String> {
    let trimmed = base_url.trim().trim_end_matches('/');
    if !(trimmed.starts_with("https://") || trimmed.starts_with("http://")) {
        return Err("the service address must start with https:// or http://".into());
    }
    let url = if trimmed.ends_with("/models") {
        trimmed.to_string()
    } else {
        format!("{trimmed}/models")
    };
    let auth = format!("Bearer {}", key.trim());
    tokio::task::spawn_blocking(move || {
        let agent = ureq::AgentBuilder::new()
            .timeout(Duration::from_secs(15))
            .redirects(3)
            .build();
        let response = agent
            .get(&url)
            .set("Authorization", &auth)
            .set("Accept", "application/json")
            .call();
        match response {
            Ok(resp) => {
                use std::io::Read;
                let mut body = String::new();
                resp.into_reader()
                    .take(2 * 1024 * 1024)
                    .read_to_string(&mut body)
                    .map_err(|e| format!("could not read model list: {e}"))?;
                Ok(parse_models_json(&body))
            }
            Err(ureq::Error::Status(code, resp)) => {
                let snippet = resp.into_string().unwrap_or_default();
                let detail = snippet
                    .lines()
                    .find(|l| !l.trim().is_empty())
                    .map(|l| last_chars(l.trim(), 180))
                    .unwrap_or_default();
                if detail.is_empty() {
                    Err(format!("The service returned HTTP {code} for {url}."))
                } else {
                    Err(format!("The service returned HTTP {code}: {detail}"))
                }
            }
            Err(ureq::Error::Transport(err)) => {
                Err(format!("The service could not be reached: {err}"))
            }
        }
    })
    .await
    .map_err(|e| format!("the service could not be asked: {e}"))?
}

async fn check_models(base_url: &str, key: &str) -> Result<(String, Vec<String>), String> {
    let url = format!("{}/models", base_url.trim_end_matches('/'));
    let models = fetch_models_http(base_url, key).await?;
    let note = if models.is_empty() {
        format!("The service answered the model list request at {url} (no models listed).")
    } else {
        format!(
            "The service answered the model list request at {url} ({} models available).",
            models.len()
        )
    };
    Ok((note, models))
}

async fn check_payload(hub: &Hub, a: &mut Account, payload: Payload) -> Result<String, String> {
    match payload {
        Payload::Key {
            key,
            base_url,
            model: _,
            models: _,
            provider: _,
        } => {
            if key.trim().is_empty() {
                return Err("the key is empty".into());
            }
            if !base_url.trim().is_empty() {
                let (note, _found) = check_models(&base_url, &key).await?;
                return Ok(note);
            }
            Ok("Only the stored key was checked. No service address was set, so the service itself was not asked; this does not prove the key works.".into())
        }
        Payload::Files { mut files } => {
            if files.is_empty() {
                return Err("the login is empty".into());
            }
            both_names(a.service, &mut files);
            let mut bytes_map = BTreeMap::new();
            for (name, value) in &files {
                let bytes = unb64(value)?;
                if bytes.is_empty() {
                    return Err("the login is empty".into());
                }
                bytes_map.insert(name.clone(), bytes);
            }
            let temp = hub.config.data.join("checks").join(random(6));
            make_private_dir(&temp)?;
            for (name, bytes) in &bytes_map {
                let path = full_file_path(&temp, a.service, name)?;
                write_private(&path, bytes)?;
            }
            if a.service == Service::Opencode && bytes_map.contains_key("auth-export.json") {
                let export_path = full_file_path(&temp, Service::Opencode, "auth-export.json")?;
                if let Err(e) = import_opencode_auth(&temp, &export_path).await {
                    let _ = std::fs::remove_dir_all(&temp);
                    return Err(e);
                }
            }
            let result = run_check_command(a.service, &temp).await;
            let _ = std::fs::remove_dir_all(&temp);
            let (ok, output) = result?;
            let trimmed = output.trim();
            if a.service == Service::Antigravity {
                return antigravity_status(ok, trimmed);
            }
            if !ok {
                let why = trimmed
                    .lines()
                    .rev()
                    .find(|l| !l.trim().is_empty())
                    .unwrap_or("the program refused the login");
                return Err(format!("the program refused the login: {why}"));
            }
            match a.service {
                Service::Claude => {
                    let value: serde_json::Value = serde_json::from_str(trimmed)
                        .map_err(|_| "Claude gave no clear status".to_string())?;
                    if value["loggedIn"] != true {
                        return Err("Claude reports that nobody is logged in".into());
                    }
                    Ok("Claude confirmed the login with `claude auth status`.".into())
                }
                Service::Codex => {
                    let lower = trimmed.to_lowercase();
                    if lower.contains("error") || lower.contains("not logged") {
                        return Err(format!("Codex reports a problem: {trimmed}"));
                    }
                    Ok("Codex confirmed the login with `codex login status`.".into())
                }
                Service::Opencode => {
                    let value: serde_json::Value = serde_json::from_str(trimmed)
                        .map_err(|_| "OpenCode gave no clear status".to_string())?;
                    let Some(list) = value.as_array().filter(|l| !l.is_empty()) else {
                        return Err("OpenCode has no stored login".into());
                    };
                    let mut saw_connections = false;
                    let mut has_ok = false;
                    let mut first_msg = String::new();
                    for item in list {
                        if let Some(conns) = item.get("connections").and_then(|v| v.as_array()) {
                            saw_connections = true;
                            for conn in conns {
                                let st = conn
                                    .get("status")
                                    .and_then(|s| s.get("status"))
                                    .and_then(|v| v.as_str())
                                    .unwrap_or("ok");
                                if st == "needs_auth" || st == "error" || st == "expired" {
                                    if first_msg.is_empty() {
                                        first_msg = conn
                                            .get("status")
                                            .and_then(|s| s.get("message"))
                                            .and_then(|v| v.as_str())
                                            .unwrap_or("reconnect required")
                                            .to_string();
                                    }
                                } else {
                                    has_ok = true;
                                }
                            }
                        }
                    }
                    if saw_connections && !has_ok {
                        return Err(format!(
                            "OpenCode reports that the login needs attention: {first_msg}"
                        ));
                    }
                    Ok("OpenCode confirmed the login with `opencode auth list`.".into())
                }
                _ => Ok("The stored login was checked.".into()),
            }
        }
    }
}

pub async fn delete(hub: &Arc<Hub>, id: &str) -> Result<(), Fault> {
    if let Some(handle) = hub.logins.lock().await.remove(id)
        && let Some(k) = handle.kill
    {
        let _ = k.send(());
    }
    let account: Account = db(hub.store.get(id))?.ok_or(Fault::Gone)?;
    db(hub.store.drop_account(id))?;
    let _ = std::fs::remove_dir_all(workspace(hub, id));
    let mut used = Vec::new();
    for mut agent in db(hub.store.all::<Agent>())? {
        let before = agent.clone();
        if agent.account.as_deref() == Some(id) {
            agent.account = None;
        }
        // A fallback that names this account would fail each time it is needed.
        agent.fallbacks.retain(|f| f.account.as_deref() != Some(id));
        if agent != before {
            db(hub.store.put(&agent))?;
            hub.live()
                .publish(smidvi_shared::Event::Agent(agent.clone()));
        }
        used.push((
            agent.id.clone(),
            before.account.as_deref() == Some(id),
            agent != before,
        ));
    }
    // Agents of the pool go on with their other accounts. Only the chats that are with
    // this account right now stop.
    for (chat, agent) in crate::pool::seats_of(hub, id) {
        crate::run::reset_one(hub, &chat, &agent);
        if crate::pool::seat(hub, &chat, &agent).as_deref() == Some(id) {
            crate::pool::take_seat(hub, &chat, &agent, None);
        }
    }
    for (agent, chosen, changed) in used {
        if changed {
            crate::run::reset_agent(hub, &agent);
        }
        if chosen {
            clear_agent_login(hub, &agent, account.service).await;
        } else {
            clear_account_login(hub, &agent, &account).await;
        }
    }
    crate::pool::forget(hub, id);
    hub.refresh_redactions();
    hub.live()
        .publish(smidvi_shared::Event::AccountGone { id: id.into() });
    Ok(())
}

fn load_payload(hub: &Hub, id: &str) -> Result<Payload, Fault> {
    let sealed = db(hub.store.account_data(id))?
        .ok_or_else(|| Fault::Other("this account has no login".into()))?;
    let bytes = hub.vault.open("account", &sealed)?;
    serde_json::from_slice(&bytes).map_err(|_| Fault::Other("the account data is damaged".into()))
}

fn env_name(service: Service) -> &'static str {
    match service {
        Service::Claude => "ANTHROPIC_API_KEY",
        Service::Codex | Service::Opencode | Service::Qwen => "OPENAI_API_KEY",
        Service::Antigravity => "ANTIGRAVITY_API_KEY",
        Service::QwenTokenPlan => "QWEN_TOKEN_PLAN_API_KEY",
    }
}

fn key_env(service: Service, provider: &str) -> &'static str {
    if service == Service::Opencode
        && let Some(name) = provider_env(provider)
    {
        return name;
    }
    env_name(service)
}

/// The name of the folder with the login of one account for one agent. The chosen account
/// of an agent has the plain folder. Accounts of a pool and of fallbacks each have their
/// own, since two chats can use two accounts at the same time, and a program that renews
/// its login would otherwise write over the other one.
fn login_slot(hub: &Hub, agent_id: &str, account: &Account) -> String {
    let service = account.service.as_str();
    match hub.store.get::<Agent>(agent_id) {
        Ok(Some(a)) if a.account.as_deref() != Some(account.id.as_str()) => {
            format!("{service}@{}", account.id)
        }
        _ => service.into(),
    }
}

fn service_env_dirs(root: &Path, service: Service) -> Vec<(String, String)> {
    let p = |name: &str| root.join(name).display().to_string();
    match service {
        Service::Claude => vec![("CLAUDE_CONFIG_DIR".into(), p(".claude"))],
        Service::Codex => vec![("CODEX_HOME".into(), p(".codex"))],
        Service::Opencode => vec![
            ("XDG_DATA_HOME".into(), p(".local/share")),
            ("XDG_CONFIG_HOME".into(), p(".config")),
            ("XDG_STATE_HOME".into(), p(".local/state")),
            ("XDG_CACHE_HOME".into(), p(".cache")),
        ],
        Service::Antigravity => vec![("ANTIGRAVITY_GEMINI_DIR".into(), p(".gemini"))],
        Service::Qwen | Service::QwenTokenPlan => vec![],
    }
}

fn full_file_path(root: &Path, service: Service, key: &str) -> Result<PathBuf, String> {
    let ok = match service {
        Service::Claude => key == ".credentials.json",
        Service::Codex => key == "auth.json",
        Service::Opencode => key == "auth.json" || key == "auth-export.json",
        Service::QwenTokenPlan | Service::Qwen => key == ".qwen/settings.json",
        Service::Antigravity => {
            (key.starts_with(".gemini/")
                || key.starts_with(".config/antigravity/")
                || key.starts_with(".local/share/antigravity/"))
                && !key
                    .split('/')
                    .any(|p| p.is_empty() || p == "." || p == "..")
                && key
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "._-/".contains(c))
        }
    };
    if !ok {
        return Err("a login file with a name that is not allowed".into());
    }
    Ok(match service {
        Service::Claude => root.join(".claude").join(key),
        Service::Codex => root.join(".codex").join(key),
        Service::Opencode => root.join(".local/share/opencode").join(key),
        Service::Antigravity => root.join(key),
        Service::QwenTokenPlan => root.join(key),
        Service::Qwen => root.join(key),
    })
}

fn write_full_at(
    ai: &Path,
    service: Service,
    files: &BTreeMap<String, String>,
) -> Result<Vec<(String, String)>, Fault> {
    for (key, data) in files {
        let path = full_file_path(ai, service, key).map_err(Fault::Other)?;
        let bytes = unb64(data).map_err(Fault::Other)?;
        write_private(&path, &bytes).map_err(Fault::Other)?;
    }
    let mut env = service_env_dirs(ai, service);
    for (_, value) in &mut env {
        make_private_dir(Path::new(value)).map_err(Fault::Other)?;
    }
    Ok(env)
}

fn read_full(root: &Path, service: Service, keys: &[String]) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for key in keys {
        if let Ok(path) = full_file_path(root, service, key)
            && let Some(data) = read_auth_file(&path)
        {
            out.insert(key.clone(), data);
        }
    }
    out
}

fn remove_dir_tree(path: &Path) -> Result<(), Fault> {
    match std::fs::remove_dir_all(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(Fault::Other(format!("{}: {e}", path.display()))),
    }
}

/// The plain folder of a service and those of single accounts.
fn remove_logins(folder: &Path, service: Service) {
    let ai = folder.join("ai");
    let more = format!("{}@", service.as_str());
    for entry in std::fs::read_dir(&ai).into_iter().flatten().flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if (name == service.as_str() || name.starts_with(&more))
            && let Err(e) = remove_dir_tree(&entry.path())
        {
            eprintln!("smidvi: account login cleanup: {e:?}");
        }
    }
}

/// Removes the login files of one service from an agent's own folders, all member copies
/// and the matching shielded computers.
pub async fn clear_agent_login(hub: &Hub, agent_id: &str, service: Service) {
    remove_logins(&hub.folder(agent_id), service);
    if matches!(service, Service::Qwen | Service::QwenTokenPlan) {
        let _ = std::fs::remove_file(hub.folder(agent_id).join(".qwen/settings.json"));
    }
    let _ = boxes::clear_login(&hub.config, agent_id, service.as_str()).await;
    for member in crate::members::all(hub)
        .unwrap_or_default()
        .into_iter()
        .filter(|m| !m.owner)
    {
        let folder = hub.member_folder(&member.id, agent_id);
        remove_logins(&folder, service);
        if matches!(service, Service::Qwen | Service::QwenTokenPlan) {
            let _ = std::fs::remove_file(folder.join(".qwen/settings.json"));
        }
        let key = hub.member_box_key(&member.id, agent_id);
        let _ = boxes::clear_login(&hub.config, &key, service.as_str()).await;
    }
}

/// Removes the folders that one account has with an agent because of a pool or a fallback.
async fn clear_account_login(hub: &Hub, agent_id: &str, account: &Account) {
    let slot = format!("{}@{}", account.service.as_str(), account.id);
    let mut places = vec![(hub.folder(agent_id), agent_id.to_string())];
    for m in crate::members::all(hub).unwrap_or_default() {
        if !m.owner {
            places.push((
                hub.member_folder(&m.id, agent_id),
                hub.member_box_key(&m.id, agent_id),
            ));
        }
    }
    for (folder, key) in places {
        if let Err(e) = remove_dir_tree(&folder.join("ai").join(&slot)) {
            eprintln!("smidvi: account login cleanup: {e:?}");
        }
        let _ = boxes::clear_login(&hub.config, &key, &slot).await;
    }
}

/// Removes a member's copied AI logins and private home for one agent after access is revoked.
pub async fn clear_member_access(hub: &Hub, member_id: &str, agent_id: &str) -> Result<(), Fault> {
    let folder = hub.member_folder(member_id, agent_id);
    remove_dir_tree(&folder.join("ai"))?;
    remove_dir_tree(&hub.member_home(member_id, agent_id))?;
    let key = hub.member_box_key(member_id, agent_id);
    if let Err(e) = boxes::remove(&hub.config, &key).await
        && !e.contains("not available")
    {
        eprintln!("smidvi: boxes: remove {key}: {e}");
    }
    Ok(())
}

/// Removes every member workspace for an agent that is being deleted and returns the member
/// computer keys whose Docker resources still need to be removed.
pub fn clear_member_agent_files(hub: &Hub, agent_id: &str) -> Result<Vec<String>, Fault> {
    let mut keys = Vec::new();
    for member in crate::members::all(hub)?.into_iter().filter(|m| !m.owner) {
        let path = hub
            .config
            .data
            .join("members")
            .join(&member.id)
            .join("agents")
            .join(agent_id);
        remove_dir_tree(&path)?;
        remove_dir_tree(&hub.member_home(&member.id, agent_id))?;
        keys.push(hub.member_box_key(&member.id, agent_id));
    }
    Ok(keys)
}

/// Removes shielded member computers after their database access has already been revoked.
pub async fn remove_member_boxes(config: &crate::config::Config, keys: &[String]) {
    for key in keys {
        if let Err(e) = boxes::remove(config, key).await
            && !e.contains("not available")
        {
            eprintln!("smidvi: boxes: remove {key}: {e}");
        }
    }
}

const QWEN_TOKEN_PLAN_DEFAULT_URL: &str =
    "https://token-plan.ap-southeast-1.maas.aliyuncs.com/compatible-mode/v1";
const QWEN_TOKEN_PLAN_DEFAULT_JSON: &str = include_str!("../../deploy/qwen-token-plan.json");

fn qwen_token_plan_template() -> String {
    let path = Path::new("/etc/smidvi/qwen-token-plan.json");
    std::fs::read_to_string(path).unwrap_or_else(|_| QWEN_TOKEN_PLAN_DEFAULT_JSON.to_string())
}

fn build_qwen_settings_json(
    service: Service,
    base_url: &str,
    active_model: &str,
    models: &[String],
) -> Option<String> {
    let env_key = env_name(service);
    let url = base_url.trim().trim_end_matches('/');
    if !url.is_empty() {
        let mut all = Vec::new();
        for m in models {
            let trimmed = m.trim();
            if !trimmed.is_empty() && !all.iter().any(|x: &String| x == trimmed) {
                all.push(trimmed.to_string());
            }
        }
        let active = active_model.trim();
        if !active.is_empty() && !all.iter().any(|x| x == active) {
            all.insert(0, active.to_string());
        }
        if all.is_empty() {
            return None;
        }
        let chosen = if !active.is_empty() {
            active.to_string()
        } else {
            all[0].clone()
        };
        let providers: Vec<serde_json::Value> = all
            .iter()
            .map(|id| {
                serde_json::json!({
                    "id": id,
                    "name": id,
                    "baseUrl": url,
                    "envKey": env_key,
                })
            })
            .collect();
        let doc = serde_json::json!({
            "modelProviders": {
                "openai": providers,
            },
            "security": {
                "auth": {
                    "selectedType": "openai",
                }
            },
            "model": {
                "name": chosen,
            }
        });
        return serde_json::to_string_pretty(&doc).ok();
    }
    if service.canonical() == Service::Qwen {
        let raw = qwen_token_plan_template();
        if let Ok(mut doc) = serde_json::from_str::<serde_json::Value>(&raw) {
            let active = active_model.trim();
            if !active.is_empty() {
                doc["model"]["name"] = serde_json::Value::String(active.to_string());
                if let Some(arr) = doc["modelProviders"]["openai"].as_array_mut()
                    && !arr.iter().any(|m| m["id"].as_str() == Some(active))
                {
                    let fallback_url = arr
                        .first()
                        .and_then(|m| m["baseUrl"].as_str())
                        .unwrap_or(QWEN_TOKEN_PLAN_DEFAULT_URL)
                        .to_string();
                    arr.insert(
                        0,
                        serde_json::json!({
                            "id": active,
                            "name": active,
                            "baseUrl": fallback_url,
                            "envKey": env_key,
                        }),
                    );
                }
            }
            return serde_json::to_string_pretty(&doc).ok();
        }
        return Some(raw);
    }
    None
}

/// Returns the default model and selectable models configured on a Qwen account.
pub fn configured_models(
    hub: &Hub,
    brain: &str,
    account_id: Option<&str>,
) -> Option<(String, Vec<String>)> {
    let service = Service::of_brain(brain)?;
    if service.canonical() != Service::Qwen {
        return None;
    }
    let account: Account = if let Some(id) = account_id.filter(|s| !s.is_empty()) {
        hub.store.get::<Account>(id).ok().flatten().filter(|a| {
            a.service.canonical() == Service::Qwen && a.status == AccountStatus::Connected
        })?
    } else {
        hub.store.all::<Account>().ok()?.into_iter().find(|a| {
            a.service.canonical() == Service::Qwen && a.status == AccountStatus::Connected
        })?
    };
    let mut list = account.models.clone();
    if !account.model.is_empty() && !list.iter().any(|m| m == &account.model) {
        list.insert(0, account.model.clone());
    }
    if list.is_empty() {
        return None;
    }
    let default = if !account.model.is_empty() {
        account.model
    } else {
        list[0].clone()
    };
    Some((default, list))
}

/// Everything an agent needs from the vault and its AI account, and the env lines to
/// start its brain with. In shielded mode the login goes only into its own computer.
pub async fn prepare(
    hub: &Hub,
    agent: &Agent,
    wanted_model: Option<&str>,
    boxed: bool,
    member_chat: bool,
    run_key: &str,
    folder: &Path,
) -> Result<Vec<(String, String)>, Fault> {
    let mut env: Vec<(String, String)> = Vec::new();
    if !member_chat {
        env.extend(crate::vault_items::agent_env(hub, &agent.id)?);
    }
    let service = Service::of_brain(&agent.brain);
    if let Some(id) = &agent.account {
        let account: Account = db(hub.store.get(id))?.ok_or(Fault::Gone)?;
        let slot = login_slot(hub, &agent.id, &account);
        if account.status != AccountStatus::Connected {
            return Err(Fault::Other("this AI account is not connected".into()));
        }
        if let Some(svc) = service
            && svc.canonical() != account.service.canonical()
        {
            return Err(Fault::Other(
                "this AI account does not fit this brain".into(),
            ));
        }
        let payload = load_payload(hub, id)?;
        let (key, mut files, base_url, model, models) = match payload {
            Payload::Key {
                key,
                base_url,
                model,
                models,
                provider,
            } => (
                Some((key, provider)),
                BTreeMap::new(),
                base_url,
                model,
                models,
            ),
            Payload::Files { files } => (None, files, String::new(), String::new(), Vec::new()),
        };
        let active_model = wanted_model
            .map(str::trim)
            .filter(|m| !m.is_empty())
            .map(str::to_string)
            .or_else(|| (!model.is_empty()).then_some(model.clone()))
            .or_else(|| models.first().cloned())
            .unwrap_or_default();
        let is_qwen_svc = account.service.canonical() == Service::Qwen;
        if let Some((key, provider)) = key {
            env.push((key_env(account.service, &provider).into(), key.clone()));
            if is_qwen_svc {
                // Supply both OPENAI_API_KEY and QWEN_TOKEN_PLAN_API_KEY so both standard Qwen
                // and Qwen Token Plan / Coding Plan configs work under the single Qwen service.
                let other_key = if account.service == Service::QwenTokenPlan {
                    "OPENAI_API_KEY"
                } else {
                    "QWEN_TOKEN_PLAN_API_KEY"
                };
                env.push((other_key.into(), key));
                if !base_url.is_empty() {
                    env.push(("OPENAI_BASE_URL".into(), base_url.clone()));
                }
                if !active_model.is_empty() {
                    env.push(("OPENAI_MODEL".into(), active_model.clone()));
                }
            }
        }
        if is_qwen_svc
            && !files.contains_key(".qwen/settings.json")
            && let Some(json) =
                build_qwen_settings_json(account.service, &base_url, &active_model, &models)
        {
            files.insert(".qwen/settings.json".into(), b64(json.as_bytes()));
        }
        both_names(account.service, &mut files);
        if !files.is_empty() {
            if boxed {
                boxes::put_login(&hub.config, run_key, &slot, &files)
                    .await
                    .map_err(|e| Fault::Other(format!("#box {e}")))?;
                let root = boxes::login_root(&slot);
                let svc_dirs = service_env_dirs(&root, account.service);
                for (name, value) in &svc_dirs {
                    env.push((name.clone(), value.clone()));
                }
                if account.service == Service::Opencode && files.contains_key("auth-export.json") {
                    let mut import_env = vec![
                        (
                            "PATH".into(),
                            "/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin".into(),
                        ),
                        ("HOME".into(), boxes::BOX_HOME.into()),
                        ("TERM".into(), "dumb".into()),
                    ];
                    import_env.extend(svc_dirs);
                    let import_path = root
                        .join(".local/share/opencode/auth-export.json")
                        .display()
                        .to_string();
                    let args = vec![
                        "auth".to_string(),
                        "import".to_string(),
                        "--standalone".to_string(),
                        import_path,
                    ];
                    if let Ok((mut ch, _guard)) =
                        boxes::exec(&hub.config, run_key, "opencode", &args, &import_env).await
                    {
                        let _ = tokio::time::timeout(Duration::from_secs(15), async {
                            let mut out_sink = tokio::io::sink();
                            let mut err_sink = tokio::io::sink();
                            let _ = tokio::join!(
                                tokio::io::copy(&mut ch.out, &mut out_sink),
                                tokio::io::copy(&mut ch.err, &mut err_sink),
                            );
                        })
                        .await;
                    }
                }
                if is_qwen_svc && files.contains_key(".qwen/settings.json") {
                    env.push((
                        "QWEN_CODE_SYSTEM_DEFAULTS_PATH".into(),
                        root.join(".qwen/settings.json").display().to_string(),
                    ));
                }
            } else {
                let ai = folder.join("ai").join(&slot);
                let dirs = write_full_at(&ai, account.service, &files)?;
                env.extend(dirs);
                if account.service == Service::Opencode && files.contains_key("auth-export.json") {
                    let export_path = full_file_path(&ai, Service::Opencode, "auth-export.json")
                        .map_err(Fault::Other)?;
                    import_opencode_auth(&ai, &export_path)
                        .await
                        .map_err(Fault::Other)?;
                }
                if is_qwen_svc
                    && let Some(data) = files.get(".qwen/settings.json")
                    && let Ok(bytes) = unb64(data)
                {
                    let ai_settings = ai.join(".qwen/settings.json");
                    env.push((
                        "QWEN_CODE_SYSTEM_DEFAULTS_PATH".into(),
                        ai_settings.display().to_string(),
                    ));
                    // Project-local settings in cwd so `qwen --acp` always picks up the configured
                    // endpoint and model list in full mode (Linux, macOS and Windows) without altering HOME.
                    let local_settings = folder.join(".qwen/settings.json");
                    write_private(&local_settings, &bytes).map_err(Fault::Other)?;
                }
            }
        }
    } else if !boxed
        && !agent.local_login
        && let Some(svc) = service
        && !matches!(svc, Service::Qwen | Service::QwenTokenPlan)
    {
        // Full mode without a chosen account or local login: an empty per-agent folder,
        // so the AI program does not pick up another login or settings by accident.
        let ai = folder.join("ai").join(svc.as_str());
        let env_dirs = service_env_dirs(&ai, svc);
        for (_, value) in &env_dirs {
            make_private_dir(Path::new(value)).map_err(Fault::Other)?;
        }
        env.extend(env_dirs);
    }
    Ok(env)
}

/// The first connected account that fits this brain.
pub fn connected(hub: &Hub, brain: &str) -> Result<Option<String>, Fault> {
    let Some(service) = Service::of_brain(brain) else {
        return Ok(None);
    };
    Ok(db(hub.store.all::<Account>())?
        .into_iter()
        .find(|a| {
            a.service.canonical() == service.canonical() && a.status == AccountStatus::Connected
        })
        .map(|a| a.id))
}

/// The account and generation an agent starts a turn with.
pub fn account_stamp(hub: &Hub, agent: &Agent) -> Option<(String, u64)> {
    let id = agent.account.as_ref()?;
    let a: Account = hub.store.get(id).ok().flatten()?;
    Some((a.id, a.generation))
}

/// A short fingerprint for the brain mark, so a changed secret or login restarts it.
pub fn mark_for(hub: &Hub, agent: &Agent) -> String {
    let mut parts = Vec::new();
    if let Ok(secrets) = crate::vault_items::all(hub) {
        for s in secrets {
            if s.agents.iter().any(|a| a == &agent.id) {
                let name = if s.env_name.is_empty() {
                    s.name
                } else {
                    s.env_name
                };
                parts.push(format!("{}:{}", name, s.updated));
            }
        }
    }
    if let Some(id) = &agent.account
        && let Ok(Some(a)) = hub.store.get::<Account>(id)
    {
        parts.push(format!("{}:{}", id, a.generation));
    }
    let options = crate::pool::options(hub, &agent.brain);
    if options.updated > 0 {
        parts.push(format!("options:{}", options.updated));
    }
    parts.push(format!("local:{}", agent.local_login));
    parts.sort();
    parts.join(",")
}

/// Fields whose value is a credential. "state" is left out on purpose: sign-in links need it.
fn token_field(name: &str) -> bool {
    let n = name
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect::<String>();
    matches!(
        n.as_str(),
        "token"
            | "accesstoken"
            | "refreshtoken"
            | "idtoken"
            | "sessiontoken"
            | "bearertoken"
            | "access"
            | "refresh"
            | "key"
            | "apikey"
            | "secret"
            | "clientsecret"
            | "password"
            | "credential"
            | "credentials"
            | "privatekey"
            | "authorization"
            | "authorizationcode"
            | "cookie"
            | "setcookie"
            | "session"
            | "sessionid"
            | "csrf"
    ) || n.ends_with("key")
}

fn collect_tokens(v: &serde_json::Value, field: Option<&str>, out: &mut Vec<String>) {
    match v {
        serde_json::Value::String(s) => {
            // "session" can also hold an ordinary word, which would then vanish from every message.
            if field.is_some_and(|f| token_field(f) && !f.eq_ignore_ascii_case("session"))
                && (8..=8192).contains(&s.len())
            {
                out.push(s.clone());
            }
        }
        serde_json::Value::Array(a) => a.iter().for_each(|x| collect_tokens(x, field, out)),
        serde_json::Value::Object(o) => {
            for (name, value) in o {
                collect_tokens(value, Some(name), out);
            }
        }
        _ => {}
    }
}

/// Real token values from stored logins and keys, so they are also removed from messages.
pub fn secret_values(store: &Store, vault: &Vault) -> Vec<String> {
    let mut out = Vec::new();
    for a in store.all::<Account>().unwrap_or_default() {
        if a.status != AccountStatus::Connected {
            continue;
        }
        let Ok(Some(sealed)) = store.account_data(&a.id) else {
            continue;
        };
        let Ok(bytes) = vault.open("account", &sealed) else {
            continue;
        };
        let Ok(payload) = serde_json::from_slice::<Payload>(&bytes) else {
            continue;
        };
        match payload {
            Payload::Key { key, .. } => {
                if key.len() >= 3 {
                    out.push(key);
                }
            }
            Payload::Files { files } => {
                for (name, data) in files {
                    let Ok(raw) = unb64(&data) else {
                        continue;
                    };
                    if let Ok(v) = serde_json::from_slice::<serde_json::Value>(&raw) {
                        collect_tokens(&v, None, &mut out);
                    } else if let Ok(text) = String::from_utf8(raw) {
                        let trimmed = text.trim();
                        let lower = name.to_lowercase();
                        if (8..=8192).contains(&trimmed.len())
                            && !trimmed.contains('\n')
                            && ["auth", "cred", "oauth", "token", "key"]
                                .iter()
                                .any(|w| lower.contains(w))
                        {
                            out.push(trimmed.to_string());
                        }
                    }
                }
            }
        }
    }
    out
}

/// After a turn, a program may have refreshed its login. Keep the new login in the
/// encrypted account only while the generation is still the one this turn started with.
pub async fn keep_login(hub: &Arc<Hub>, agent: &Agent, started: Option<(String, u64)>) {
    let agent_id = agent.id.as_str();
    let Some(id) = &agent.account else {
        return;
    };
    let Ok(Some(account)) = hub.store.get::<Account>(id) else {
        return;
    };
    if account.kind != AccountKind::Login || account.status != AccountStatus::Connected {
        return;
    }
    if started.as_ref() != Some(&(account.id.clone(), account.generation)) {
        return;
    }
    let Ok(Payload::Files { mut files }) = load_payload(hub, id) else {
        return;
    };
    both_names(account.service, &mut files);
    let boxed = hub.rights_of(agent_id).ok() == Some(RightsMode::Shielded);
    let slot = login_slot(hub, agent_id, &account);
    let now_files = if boxed {
        match boxes::get_login(&hub.config, agent_id, &slot).await {
            Ok(map) => map,
            Err(_) => return,
        }
    } else {
        let keys: Vec<String> = files.keys().cloned().collect();
        let root = hub.folder(agent_id).join("ai").join(&slot);
        read_full(&root, account.service, &keys)
    };
    if now_files.is_empty() || now_files == files {
        return;
    }
    let Ok(data) = serde_json::to_vec(&Payload::Files { files: now_files }) else {
        return;
    };
    let Ok(sealed) = hub.vault.seal("account", &data) else {
        return;
    };
    let Ok(updated) =
        db(hub
            .store
            .update_account_if_generation(id, account.generation, &sealed, clock::now()))
    else {
        return;
    };
    if let Some(a) = updated {
        hub.refresh_redactions();
        hub.live().publish(smidvi_shared::Event::Account(a));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ansi_and_long_output_are_clean() {
        assert_eq!(strip_ansi("\u{1b}[31mred\u{1b}[0m text"), "red text");
        assert_eq!(strip_ansi("\u{280b} \u{2819} waiting"), "  waiting");
        assert_eq!(last_chars("abcdef", 3), "def");
        assert_eq!(env_name(Service::Claude), "ANTHROPIC_API_KEY");
        assert_eq!(key_env(Service::Opencode, "anthropic"), "ANTHROPIC_API_KEY");
        assert_eq!(key_env(Service::Opencode, "openai"), "OPENAI_API_KEY");
    }

    #[test]
    fn an_older_antigravity_login_gets_the_new_name_too() {
        let old = ".gemini/antigravity-cli/antigravity-oauth-token-unified".to_string();
        let new = ".gemini/antigravity-cli/antigravity-oauth-token".to_string();
        let mut files = BTreeMap::from([(old.clone(), "b2xk".to_string())]);
        both_names(Service::Codex, &mut files);
        assert_eq!(files.len(), 1);
        both_names(Service::Antigravity, &mut files);
        assert_eq!(files[&new], "b2xk");
        files.insert(new.clone(), "bmV3".into());
        both_names(Service::Antigravity, &mut files);
        assert_eq!((&*files[&old], &*files[&new]), ("b2xk", "bmV3"));
    }

    #[test]
    fn the_antigravity_status_never_names_the_person() {
        let told = antigravity_status(true, "Signed in as a@example.test (Google OAuth).");
        assert!(
            told.as_ref()
                .is_ok_and(|t| t.contains("confirmed the login"))
        );
        assert!(!told.unwrap().contains("example"));
        assert!(
            antigravity_status(false, "Error: not signed in; run 'antigravity login'").is_err()
        );
        let old = antigravity_status(false, "error: unexpected argument '--status'");
        assert!(old.is_ok_and(|t| t.starts_with("Only the stored credential files")));
    }

    #[test]
    fn login_output_redacts_plain_and_json_credentials() {
        assert_eq!(
            sanitize_login_output("access_token=super-secret-value"),
            "access_token=[hidden]"
        );
        assert_eq!(
            sanitize_login_output(
                "ANTHROPIC_API_KEY=anthropic-secret AWS_SECRET_ACCESS_KEY=aws-secret"
            ),
            "ANTHROPIC_API_KEY=[hidden] AWS_SECRET_ACCESS_KEY=[hidden]"
        );
        assert_eq!(
            sanitize_login_output(
                r#"{"authorization":"Bearer super-secret-value","code":"ABCD-1234"}"#
            ),
            r#"{"authorization":"[hidden]","code":"ABCD-1234"}"#
        );
        assert_eq!(
            sanitize_login_output("Authorization: Bearer super-secret-value"),
            "Authorization: [hidden]"
        );
    }

    #[test]
    fn login_links_and_ordinary_words_stay_readable() {
        for line in [
            "Open https://login.example.test/authorize?state=abcdefgh123&client_id=smidvi",
            "https://login.example.test/authorize?client_id=smidvi&state=abcdefgh123",
            "state: connected",
        ] {
            assert_eq!(sanitize_login_output(line), line);
        }
        let value = serde_json::json!({
            "state": "connected", "session": "personal", "access_token": "real-access-token"
        });
        let mut out = Vec::new();
        collect_tokens(&value, None, &mut out);
        assert_eq!(out, ["real-access-token"]);
    }

    #[test]
    fn account_check_output_redacts_credentials_from_both_streams() {
        let text = clean_command_output(
            br#"{"account":"person@example.test","access_token":"check-secret"}"#,
            b"ANTHROPIC_API_KEY=check-key-secret",
        );
        assert!(!text.contains("check-secret"));
        assert!(!text.contains("check-key-secret"));
        assert!(text.contains("[hidden]"));
    }

    #[test]
    fn only_real_tokens_are_collected_from_login_json() {
        let value: serde_json::Value = serde_json::from_str(
            r#"{"token":"real-token-value","scope":"chatgpt","email":"person@example.test","tokens":{"access_token":"access-token-value","refresh_token":"refresh-token-value"},"note":"chatgpt"}"#,
        )
        .unwrap();
        let mut out = Vec::new();
        collect_tokens(&value, None, &mut out);
        out.sort();
        assert_eq!(
            out,
            [
                "access-token-value",
                "real-token-value",
                "refresh-token-value"
            ]
        );
        assert!(
            !out.iter()
                .any(|v| v.contains("chatgpt") || v.contains("example.test"))
        );
    }

    #[tokio::test]
    async fn a_login_that_takes_too_long_is_stopped() {
        let dir = std::env::temp_dir().join(format!("smidvi-login-{}", random(6)));
        std::fs::create_dir_all(&dir).unwrap();
        let text = format!(
            "listen='127.0.0.1:1'\ndata='{}'\nweb='/w'\nzone='Europe/Amsterdam'\ntrusted_proxy='127.0.0.1'\n",
            dir.display()
        );
        let hub = Arc::new(
            Hub::new(crate::config::Config::parse(&text).unwrap(), Store::empty()).unwrap(),
        );
        let mut cmd = Command::new("sh");
        cmd.args(["-c", "echo waiting; sleep 5"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        #[cfg(unix)]
        cmd.process_group(0);
        let child = cmd.spawn().unwrap();
        let (_tx, rx) = oneshot::channel();
        let home = dir.join("home");
        let outcome = run_login(
            &hub,
            "missing",
            Service::Claude,
            child,
            &home,
            rx,
            Duration::from_millis(150),
        )
        .await;
        let why = outcome.and_then(|r| r.err()).unwrap_or_default();
        assert!(why.contains("too long"), "{why}");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn opencode_uses_opencode_device_login_and_json_status_check() {
        let (program, args) = login_command(Service::Opencode).unwrap();
        assert_eq!(program, "opencode");
        assert_eq!(
            args,
            vec![
                "auth",
                "login",
                "opencode",
                "--method",
                "device",
                "--standalone"
            ]
        );
        let (program, args) = check_command(Service::Opencode).unwrap();
        assert_eq!(program, "opencode");
        assert_eq!(
            args,
            vec!["auth", "list", "--format", "json", "--standalone"]
        );
    }

    #[test]
    fn qwen_token_plan_is_the_single_qwen_service() {
        assert_eq!(Service::QwenTokenPlan.canonical(), Service::Qwen);
        assert_eq!(Service::parse("qwen_token_plan"), Some(Service::Qwen));
        assert_eq!(Service::parse("qwen-token-plan"), Some(Service::Qwen));
        assert_eq!(Service::of_brain("qwen_token_plan"), Some(Service::Qwen));
    }

    #[test]
    fn qwen_without_endpoint_uses_default_template_config() {
        let raw = build_qwen_settings_json(Service::Qwen, "", "", &[]).expect("settings json");
        let doc: serde_json::Value = serde_json::from_str(&raw).unwrap();
        assert_eq!(doc["security"]["auth"]["selectedType"], "openai");
        assert!(!doc["model"]["name"].as_str().unwrap_or("").is_empty());
        assert!(
            !doc["modelProviders"]["openai"]
                .as_array()
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn model_limit_includes_a_separate_default() {
        let models: Vec<_> = (0..100).map(|i| format!("m{i}")).collect();
        assert!(normalize_models("additional", &models).is_err());
        assert_eq!(normalize_models("m99", &models).unwrap().1.len(), 100);
        let (default, list) = normalize_models("additional", &models[..99]).unwrap();
        assert_eq!(list.len(), 100);
        assert_eq!(list[0], default);
    }

    #[test]
    fn parse_models_json_supports_openai_and_models_shapes() {
        assert_eq!(
            parse_models_json(
                r#"{"object":"list","data":[{"id":"qwen3-coder-plus"},{"id":"qwen3.5-plus"},{"id":"qwen3-coder-plus"}]}"#
            ),
            vec!["qwen3-coder-plus", "qwen3.5-plus"]
        );
        assert_eq!(
            parse_models_json(r#"{"models":[{"name":"glm-5"},{"id":"deepseek-v4"}]}"#),
            vec!["glm-5", "deepseek-v4"]
        );
        assert_eq!(
            parse_models_json(r#"["qwen-max","qwen-turbo"]"#),
            vec!["qwen-max", "qwen-turbo"]
        );
    }

    #[test]
    fn build_qwen_settings_uses_custom_endpoint_and_models() {
        let raw = build_qwen_settings_json(
            Service::QwenTokenPlan,
            "https://coding-intl.dashscope.aliyuncs.com/v1/",
            "qwen3.5-plus",
            &["qwen3-coder-plus".into(), "qwen3.5-plus".into()],
        )
        .expect("settings json");
        let doc: serde_json::Value = serde_json::from_str(&raw).unwrap();
        assert_eq!(doc["security"]["auth"]["selectedType"], "openai");
        assert_eq!(doc["model"]["name"], "qwen3.5-plus");
        let list = doc["modelProviders"]["openai"].as_array().unwrap();
        assert_eq!(list.len(), 2);
        assert_eq!(
            list[0]["baseUrl"],
            "https://coding-intl.dashscope.aliyuncs.com/v1"
        );
        assert_eq!(list[0]["envKey"], "QWEN_TOKEN_PLAN_API_KEY");
    }

    #[tokio::test]
    async fn qwen_token_plan_add_update_and_full_prepare_writes_local_config() {
        let dir = std::env::temp_dir().join(format!("smidvi-qwen-plan-{}", random(6)));
        std::fs::create_dir_all(&dir).unwrap();
        let text = format!(
            "listen='127.0.0.1:1'\ndata='{}'\nweb='/w'\nzone='Europe/Amsterdam'\ntrusted_proxy='127.0.0.1'\n",
            dir.display()
        );
        let hub = Arc::new(
            Hub::new(crate::config::Config::parse(&text).unwrap(), Store::empty()).unwrap(),
        );
        let acc = add_key(
            &hub,
            Service::QwenTokenPlan,
            "Qwen Token Plan",
            "sk-qwen-test-secret-1",
            "https://coding-intl.dashscope.aliyuncs.com/v1",
            "qwen3-coder-plus",
            &["qwen3-coder-plus".into(), "qwen3.5-plus".into()],
            "",
        )
        .await
        .unwrap();
        assert_eq!(
            acc.base_url,
            "https://coding-intl.dashscope.aliyuncs.com/v1"
        );
        assert_eq!(acc.model, "qwen3-coder-plus");
        assert_eq!(acc.models, vec!["qwen3-coder-plus", "qwen3.5-plus"]);

        // Updating with empty key preserves the stored secret and bumps generation.
        let updated = update_key(
            &hub,
            &acc.id,
            "",
            "https://custom.example.test/v1/",
            "qwen3.5-plus",
            &["qwen3.5-plus".into(), "qwen3-max".into()],
            "",
        )
        .await
        .unwrap();
        assert_eq!(updated.generation, 2);
        assert_eq!(updated.base_url, "https://custom.example.test/v1");
        assert_eq!(updated.model, "qwen3.5-plus");
        assert_eq!(updated.models, vec!["qwen3.5-plus", "qwen3-max"]);

        let (def, list) = configured_models(&hub, "qwen_token_plan", Some(&updated.id)).unwrap();
        assert_eq!(def, "qwen3.5-plus");
        assert_eq!(list, vec!["qwen3.5-plus", "qwen3-max"]);

        let agent = Agent {
            id: "ag1".into(),
            brain: "qwen_token_plan".into(),
            account: Some(updated.id.clone()),
            ..Default::default()
        };
        let folder = hub.folder(&agent.id);
        std::fs::create_dir_all(&folder).unwrap();
        let env = prepare(
            &hub,
            &agent,
            Some("qwen3-max"),
            false,
            false,
            &agent.id,
            &folder,
        )
        .await
        .unwrap();
        assert!(
            env.iter()
                .any(|(k, v)| k == "QWEN_TOKEN_PLAN_API_KEY" && v == "sk-qwen-test-secret-1")
        );
        assert!(
            env.iter()
                .any(|(k, v)| k == "OPENAI_API_KEY" && v == "sk-qwen-test-secret-1")
        );
        assert!(
            env.iter()
                .any(|(k, v)| k == "OPENAI_BASE_URL" && v == "https://custom.example.test/v1")
        );
        assert!(
            env.iter()
                .any(|(k, v)| k == "OPENAI_MODEL" && v == "qwen3-max")
        );
        assert!(
            env.iter()
                .any(|(k, _)| k == "QWEN_CODE_SYSTEM_DEFAULTS_PATH")
        );

        let local_cfg = folder.join(".qwen/settings.json");
        let parsed: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&local_cfg).unwrap()).unwrap();
        assert_eq!(parsed["model"]["name"], "qwen3-max");
        assert_eq!(
            parsed["modelProviders"]["openai"][0]["baseUrl"],
            "https://custom.example.test/v1"
        );
        let _ = std::fs::remove_dir_all(dir);
    }
}
