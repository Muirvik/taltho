//! Talking to a brain: a program that speaks ACP (Agent Client Protocol) as lines of
//! JSON over its stdin and stdout.

use std::borrow::Cow;
use std::collections::HashMap;
use std::path::Path;
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Value, json};
use smidvi_shared::Time;
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, Command};
use tokio::sync::{Notify, OwnedSemaphorePermit, Semaphore, mpsc, oneshot};

#[cfg(unix)]
use crate::boxes;
use crate::config;

/// One line from a brain is this long at most: enough for a large picture.
const LINE_MOST: u64 = 16 << 20;
/// What waits to be handled is this much together. Then the brain has to wait too.
const WAITING_MOST: usize = 32 << 20;

type Waiting = Arc<Mutex<Option<HashMap<i64, oneshot::Sender<Result<Value, Problem>>>>>>;

#[derive(Clone, Debug, PartialEq)]
pub struct Problem {
    pub code: i64,
    pub text: String,
    /// With `LIMIT`: when the limit ends, if the service told it.
    pub until: Option<Time>,
}

/// The code with which an AI says that a limit of its account is reached.
pub const LIMIT: i64 = -32003;

/// What a brain told about its session, kept for the work after an answer.
#[derive(Default)]
pub struct Session {
    /// Slash commands without the slash.
    pub commands: Vec<String>,
    pub used: u64,
    pub size: u64,
    /// Currency and amount of the whole session.
    pub cost: Option<(String, f64)>,
    pub suggestion: String,
}

/// What a brain says without being asked, in the order in which it said it.
#[derive(Debug)]
pub enum Heard {
    Update {
        session: String,
        update: Value,
        /// Its share of `WAITING_MOST`, free again once this is handled.
        _held: OwnedSemaphorePermit,
    },
    Permission {
        id: Value,
        params: Value,
        _held: OwnedSemaphorePermit,
    },
}

enum Kill {
    Local(Child),
    #[cfg(unix)]
    Box(boxes::ExecGuard),
}

pub struct Client {
    kill: Kill,
    lines: mpsc::Sender<String>,
    waiting: Waiting,
    next: i64,
    pub heard: mpsc::Receiver<Heard>,
    errors: Arc<Mutex<String>>,
    /// The `agentCapabilities` it answered with.
    pub can: Value,
    /// What it told about each of its sessions.
    pub told: HashMap<String, Session>,
}

/// Antigravity only looks for its login in the home of the user, unless an argument names
/// another folder. So the login of an account goes along as an argument too.
fn with_login_folder<'a>(
    brain: &'a config::Brain,
    env: &[(String, String)],
) -> Cow<'a, config::Brain> {
    let folder = env
        .iter()
        .find(|(name, _)| name == "ANTIGRAVITY_GEMINI_DIR");
    let (Some((_, folder)), true) = (folder, brain.args.first().is_some_and(|a| a == "acp")) else {
        return Cow::Borrowed(brain);
    };
    let named = |a: &String| a.starts_with("--gemini-dir") || a.starts_with("--gemini_dir");
    if brain.args.iter().any(named) {
        return Cow::Borrowed(brain);
    }
    let mut brain = brain.clone();
    brain.args.extend(["--gemini-dir".into(), folder.clone()]);
    Cow::Owned(brain)
}

fn base_command(brain: &config::Brain) -> Command {
    let mut command = Command::new(&brain.command);
    command.args(&brain.args);
    command
}

#[cfg(windows)]
fn is_script(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    lower.ends_with(".cmd") || lower.ends_with(".bat")
}

#[cfg(windows)]
fn script_command(brain: &config::Brain) -> Command {
    use std::os::windows::process::CommandExt;
    let quote = |text: &str| format!("\"{}\"", text.replace('"', "\\\""));
    let mut line = quote(&brain.command);
    for arg in &brain.args {
        line.push(' ');
        line.push_str(&quote(arg));
    }
    let mut command = Command::new("cmd.exe");
    command.raw_arg(format!("/D /S /C \"{line}\""));
    command
}

impl Client {
    /// Starts the program in `folder` and shakes hands. It gets only the environment
    /// it needs, never that of Smidvi itself.
    pub async fn start(
        brain: &config::Brain,
        home: &Path,
        folder: &Path,
        extra_env: &[(String, String)],
        restricted_env: bool,
    ) -> Result<Client, Problem> {
        let trouble = |text: String| Problem {
            code: 0,
            until: None,
            text,
        };
        let brain = &*with_login_folder(brain, extra_env);
        #[cfg(windows)]
        let mut command = if is_script(&brain.command) {
            script_command(brain)
        } else {
            base_command(brain)
        };
        #[cfg(not(windows))]
        let mut command = base_command(brain);
        command.current_dir(folder).env_clear();
        if restricted_env {
            // Member chats get only a minimal environment, never the server's secrets.
            for name in ["PATH", "LANG", "LC_ALL", "TZ", "SSL_CERT_FILE"] {
                if let Some(value) = std::env::var_os(name) {
                    command.env(name, value);
                }
            }
        } else {
            // Full rights means the real environment of the user, without Smidvi's own
            // connection details. The brain may use local programs and its home.
            for (name, value) in std::env::vars_os() {
                if !name
                    .to_string_lossy()
                    .to_ascii_uppercase()
                    .starts_with("SMIDVI_")
                {
                    command.env(name, value);
                }
            }
        }
        command
            .env("HOME", home)
            .env("TERM", "dumb")
            .envs(&brain.env)
            .envs(brain.secrets().map_err(trouble)?)
            .envs(extra_env.iter().map(|(k, v)| (k.as_str(), v.as_str())));
        command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        #[cfg(unix)]
        command.process_group(0);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            // No black console window for a brain started through cmd.exe.
            command.as_std_mut().creation_flags(0x0800_0000);
        }
        let mut child = command
            .spawn()
            .map_err(|e| trouble(format!("{}: {e}", brain.command)))?;

        let stdin = child.stdin.take().expect("piped");
        let stdout = child.stdout.take().expect("piped");
        let stderr = child.stderr.take().expect("piped");
        let (lines, mut to_write) = mpsc::channel::<String>(64);
        tokio::spawn(async move {
            let mut stdin = stdin;
            while let Some(line) = to_write.recv().await {
                if stdin.write_all(line.as_bytes()).await.is_err() || stdin.flush().await.is_err() {
                    break;
                }
            }
        });
        let errors = Arc::new(Mutex::new(String::new()));
        let stderr_done = Arc::new(AtomicBool::new(false));
        let stderr_wake = Arc::new(Notify::new());
        {
            let errors = errors.clone();
            let stderr_done = stderr_done.clone();
            let stderr_wake = stderr_wake.clone();
            tokio::spawn(async move {
                tail(stderr, errors).await;
                stderr_done.store(true, Ordering::SeqCst);
                stderr_wake.notify_waiters();
            });
        }
        let waiting: Waiting = Arc::new(Mutex::new(Some(HashMap::new())));
        let (say, heard) = mpsc::channel(1024);
        tokio::spawn(listen(
            stdout,
            waiting.clone(),
            say,
            lines.clone(),
            stderr_done,
            stderr_wake,
        ));
        ready(
            Client {
                kill: Kill::Local(child),
                lines,
                waiting,
                next: 0,
                heard,
                errors,
                can: Value::Null,
                told: HashMap::new(),
            },
            brain.suggest,
        )
        .await
    }

    /// Starts the brain inside the computer of one agent. The ACP stream is the same;
    /// only the way the program is started differs.
    #[cfg(unix)]
    pub async fn start_boxed(
        brain: &config::Brain,
        config: &config::Config,
        agent: &str,
        extra_env: &[(String, String)],
    ) -> Result<Client, Problem> {
        let trouble = |text: String| Problem {
            code: 0,
            until: None,
            text,
        };
        let brain = &*with_login_folder(brain, extra_env);
        let mut env: Vec<(String, String)> = vec![
            (
                "PATH".into(),
                "/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin".into(),
            ),
            ("HOME".into(), boxes::BOX_HOME.into()),
            ("TERM".into(), "dumb".into()),
            ("LANG".into(), "C.UTF-8".into()),
        ];
        for name in ["TZ", "SSL_CERT_FILE"] {
            if let Some(v) = std::env::var_os(name) {
                env.push((name.into(), v.to_string_lossy().into_owned()));
            }
        }
        for (k, v) in &brain.env {
            env.push((k.clone(), v.clone()));
        }
        for (k, v) in brain.secrets().map_err(trouble)? {
            env.push((k, v));
        }
        env.extend(extra_env.iter().cloned());
        let (channels, guard) = boxes::exec(config, agent, &brain.command, &brain.args, &env)
            .await
            .map_err(trouble)?;
        let boxes::ExecChannels { input, out, err } = channels;
        let (lines, mut to_write) = mpsc::channel::<String>(64);
        tokio::spawn(async move {
            while let Some(line) = to_write.recv().await {
                if input.send(line.into_bytes()).await.is_err() {
                    break;
                }
            }
        });
        let errors = Arc::new(Mutex::new(String::new()));
        let stderr_done = Arc::new(AtomicBool::new(false));
        let stderr_wake = Arc::new(Notify::new());
        {
            let errors = errors.clone();
            let stderr_done = stderr_done.clone();
            let stderr_wake = stderr_wake.clone();
            tokio::spawn(async move {
                tail(err, errors).await;
                stderr_done.store(true, Ordering::SeqCst);
                stderr_wake.notify_waiters();
            });
        }
        let waiting: Waiting = Arc::new(Mutex::new(Some(HashMap::new())));
        let (say, heard) = mpsc::channel(1024);
        tokio::spawn(listen(
            out,
            waiting.clone(),
            say,
            lines.clone(),
            stderr_done,
            stderr_wake,
        ));
        ready(
            Client {
                kill: Kill::Box(guard),
                lines,
                waiting,
                next: 0,
                heard,
                errors,
                can: Value::Null,
                told: HashMap::new(),
            },
            brain.suggest,
        )
        .await
    }

    /// Asks something. The future does not hold on to the client, so that updates can
    /// be read while it waits.
    pub fn ask(
        &mut self,
        method: &str,
        params: Value,
    ) -> impl Future<Output = Result<Value, Problem>> + Send + 'static {
        self.next += 1;
        let id = self.next;
        let (say, answer) = oneshot::channel();
        let gone = || Problem {
            code: 0,
            until: None,
            text: "the program stopped".into(),
        };
        let open = match self
            .waiting
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_mut()
        {
            Some(w) => w.insert(id, say).is_none(),
            None => false,
        };
        let line = line(&json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }));
        let lines = self.lines.clone();
        async move {
            if !open || lines.send(line).await.is_err() {
                return Err(gone());
            }
            answer.await.unwrap_or_else(|_| Err(gone()))
        }
    }

    pub async fn tell(&self, method: &str, params: Value) {
        let _ = self
            .lines
            .send(line(
                &json!({ "jsonrpc": "2.0", "method": method, "params": params }),
            ))
            .await;
    }

    /// Remembers what an update says about its session.
    pub fn note(&mut self, session: &str, u: &Value) {
        let kind = u["sessionUpdate"].as_str().unwrap_or("");
        if !matches!(
            kind,
            "available_commands_update" | "usage_update" | "prompt_suggestions_update"
        ) {
            return;
        }
        let told = self.told.entry(session.to_string()).or_default();
        match kind {
            "available_commands_update" => {
                told.commands = u["availableCommands"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|c| c["name"].as_str())
                    .map(|n| n.trim_start_matches('/').to_string())
                    .take(500)
                    .collect();
            }
            "usage_update" => {
                told.used = u["used"].as_u64().unwrap_or(told.used);
                told.size = u["size"].as_u64().unwrap_or(told.size);
                if let (Some(c), Some(n)) =
                    (u["cost"]["currency"].as_str(), u["cost"]["amount"].as_f64())
                {
                    told.cost = Some((c.into(), n));
                }
            }
            _ => {
                let first = u["suggestions"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .find_map(|s| {
                        s["prompt"]
                            .as_array()?
                            .iter()
                            .find_map(|p| p["text"].as_str())
                    });
                told.suggestion = first.unwrap_or("").into();
            }
        }
    }

    /// Answers a question of the brain. `None` means that the turn was stopped.
    pub fn decide(
        &self,
        id: Value,
        choice: Option<String>,
    ) -> impl Future<Output = ()> + Send + 'static {
        let (say, decided) = oneshot::channel();
        let _ = say.send(choice);
        self.decide_later(id, decided)
    }

    /// The same, once the person has chosen. A question that is dropped was stopped.
    pub fn decide_later(
        &self,
        id: Value,
        decided: oneshot::Receiver<Option<String>>,
    ) -> impl Future<Output = ()> + Send + 'static {
        let lines = self.lines.clone();
        async move {
            let outcome = match decided.await.ok().flatten() {
                Some(c) => json!({ "outcome": "selected", "optionId": c }),
                None => json!({ "outcome": "cancelled" }),
            };
            let _ = lines
                .send(line(
                    &json!({ "jsonrpc": "2.0", "id": id, "result": { "outcome": outcome } }),
                ))
                .await;
        }
    }

    /// Adds the last words of a program that stopped, since those say why.
    pub fn explain(&self, mut p: Problem) -> Problem {
        if p.code == 0 {
            let errors = self.errors.lock().unwrap_or_else(|e| e.into_inner());
            let last: Vec<&str> = errors.lines().filter(|l| !l.trim().is_empty()).collect();
            if !last.is_empty() {
                p.text = format!(
                    "{}: {}",
                    p.text,
                    last[last.len().saturating_sub(3)..].join("\n")
                );
            }
        }
        p
    }
}

async fn ready(mut client: Client, suggest: bool) -> Result<Client, Problem> {
    let trouble = |text: String| Problem {
        code: 0,
        until: None,
        text,
    };
    let mut session = json!({ "configOptions": { "boolean": {} }, "notices": {} });
    if suggest {
        session["promptSuggestions"] = json!({});
    }
    let hello = client.ask(
        "initialize",
        json!({
            "protocolVersion": 1,
            "clientCapabilities": { "session": session },
            "clientInfo": { "name": "smidvi", "title": "Smidvi", "version": env!("CARGO_PKG_VERSION") },
        }),
    );
    let hello = tokio::time::timeout(Duration::from_secs(90), hello)
        .await
        .map_err(|_| trouble("it did not answer within 90 seconds".into()))?
        .map_err(|p| client.explain(p))?;
    if hello["protocolVersion"] != 1 {
        return Err(trouble(format!(
            "it speaks ACP version {}, not 1",
            hello["protocolVersion"]
        )));
    }
    client.can = hello["agentCapabilities"].clone();
    Ok(client)
}

impl Drop for Client {
    /// The whole group, since a brain starts programs of its own.
    fn drop(&mut self) {
        match &mut self.kill {
            Kill::Local(child) => {
                #[cfg(unix)]
                if let Some(pid) = child
                    .id()
                    .and_then(|p| rustix::process::Pid::from_raw(p as i32))
                {
                    let _ = rustix::process::kill_process_group(pid, rustix::process::Signal::KILL);
                }
                #[cfg(windows)]
                if let Some(pid) = child.id() {
                    use std::os::windows::process::CommandExt;
                    let _ = std::process::Command::new("taskkill")
                        .args(["/PID", &pid.to_string(), "/T", "/F"])
                        .stdout(Stdio::null())
                        .stderr(Stdio::null())
                        .creation_flags(0x0800_0000)
                        .status();
                }
                let _ = child.start_kill();
            }
            #[cfg(unix)]
            Kill::Box(guard) => {
                // Dropping the guard closes the stream to the box; its wrapper then
                // stops the whole program group inside.
                let _ = guard;
            }
        }
    }
}

fn line(v: &Value) -> String {
    let mut s = v.to_string();
    s.push('\n');
    s
}

async fn tail(from: impl AsyncRead + Unpin, into: Arc<Mutex<String>>) {
    let mut from = BufReader::new(from);
    let mut data = vec![0; 4096];
    while let Ok(n @ 1..) = from.read(&mut data).await {
        let mut kept = into.lock().unwrap_or_else(|e| e.into_inner());
        kept.push_str(&String::from_utf8_lossy(&data[..n]));
        if kept.len() > 8192 {
            let from = kept.ceil_char_boundary(kept.len() - 4096);
            *kept = kept[from..].to_string();
        }
    }
}

/// Reads until the program stops. Every waiting ask then hears that it is gone.
async fn listen(
    out: impl AsyncRead + Unpin,
    waiting: Waiting,
    say: mpsc::Sender<Heard>,
    lines: mpsc::Sender<String>,
    stderr_done: Arc<AtomicBool>,
    stderr_wake: Arc<Notify>,
) {
    let mut out = BufReader::new(out);
    let mut data = Vec::new();
    let room = Arc::new(Semaphore::new(WAITING_MOST >> 10));
    loop {
        data.clear();
        match (&mut out)
            .take(LINE_MOST)
            .read_until(b'\n', &mut data)
            .await
        {
            Ok(1..) if data.last() == Some(&b'\n') => {}
            _ => break,
        }
        // Some programs print a line of their own. That is not for us.
        let Ok(mut m) = serde_json::from_slice::<Value>(&data) else {
            continue;
        };
        let (id, method) = (m["id"].take(), m["method"].take());
        let share = async || {
            let share = room
                .clone()
                .acquire_many_owned((data.len() >> 10) as u32 + 1);
            share.await.expect("it is never closed")
        };
        match (method.as_str(), id.is_null()) {
            (Some("session/update"), true) => {
                let session = m["params"]["sessionId"].as_str().unwrap_or("").to_string();
                let update = m["params"]["update"].take();
                let update = Heard::Update {
                    session,
                    update,
                    _held: share().await,
                };
                if say.send(update).await.is_err() {
                    break;
                }
            }
            (Some("session/request_permission"), false) => {
                if say
                    .send(Heard::Permission {
                        id,
                        params: m["params"].take(),
                        _held: share().await,
                    })
                    .await
                    .is_err()
                {
                    break;
                }
            }
            (Some(_), false) => {
                let no = json!({ "jsonrpc": "2.0", "id": id, "error": { "code": -32601, "message": "Method not found" } });
                // Never wait here: a full queue in both directions would stop everything.
                let _ = lines.try_send(line(&no));
            }
            (None, false) => {
                let asked = id.as_i64().and_then(|id| {
                    waiting
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .as_mut()?
                        .remove(&id)
                });
                if let Some(asked) = asked {
                    let answer = match m.get("error").filter(|e| !e.is_null()) {
                        Some(e) => Err(Problem {
                            code: e["code"].as_i64().unwrap_or(-32603),
                            text: problem(e),
                            until: e["data"]["resetsAt"].as_str().and_then(crate::clock::parse),
                        }),
                        None => Ok(m["result"].take()),
                    };
                    let _ = asked.send(answer);
                }
            }
            _ => {}
        }
    }
    // The child may have written its last words on stderr just before closing stdout.
    let wait = async {
        while !stderr_done.load(Ordering::SeqCst) {
            stderr_wake.notified().await;
        }
    };
    let _ = tokio::time::timeout(Duration::from_millis(500), wait).await;
    waiting.lock().unwrap_or_else(|e| e.into_inner()).take();
}

fn problem(e: &Value) -> String {
    let text = e["message"].as_str().unwrap_or("unknown error");
    match e["data"]["message"]
        .as_str()
        .or(e["data"]["details"].as_str())
        .or(e["data"].as_str())
    {
        Some(more) if more != text => format!("{text}: {more}"),
        _ => text.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn antigravity_is_told_where_its_login_is() {
        let brain = |args: &[&str]| config::Brain {
            id: "antigravity".into(),
            name: "Antigravity".into(),
            command: "antigravity".into(),
            args: args.iter().map(|a| a.to_string()).collect(),
            env: HashMap::new(),
            env_file: None,
            member_safe: false,
            suggest: false,
        };
        let env = [(
            "ANTIGRAVITY_GEMINI_DIR".to_string(),
            "/a/.gemini".to_string(),
        )];
        let args =
            |b: &config::Brain, env: &[(String, String)]| with_login_folder(b, env).args.join(" ");
        assert_eq!(args(&brain(&["acp"]), &env), "acp --gemini-dir /a/.gemini");
        // The login of this computer stays where it is, and an own choice wins.
        assert_eq!(args(&brain(&["acp"]), &[]), "acp");
        assert_eq!(
            args(&brain(&["acp", "--gemini-dir=/b"]), &env),
            "acp --gemini-dir=/b"
        );
        assert_eq!(args(&brain(&["brain.mjs"]), &env), "brain.mjs");
    }
}
