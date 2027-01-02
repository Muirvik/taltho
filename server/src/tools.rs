//! What agents can do in Smidvi itself. A brain starts `smidvi tools`, which speaks MCP with
//! it over stdin and stdout, and passes every call on to the server over a Unix socket.
//! The socket is a file, so nothing of this can be reached over the network.

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Arc;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use smidvi_shared::*;
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, BufReader};
#[cfg(unix)]
use tokio::net::{UnixListener, UnixStream};
use tokio::sync::Semaphore;

use crate::hub::{Hub, db, trimmed};
use crate::reply::random;
use crate::{clock, files, run, skills};

const TOOLS_AT_ONCE: usize = 32;
const REQUEST_LINE_TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Serialize, Deserialize)]
struct Request {
    token: String,
    name: String,
    with: Value,
    /// This many bytes of a file follow after the line.
    #[serde(default)]
    bytes: u64,
}

pub fn socket(data: &Path) -> PathBuf {
    #[cfg(unix)]
    {
        data.join("run").join("tools.sock")
    }
    #[cfg(windows)]
    {
        let name = data.display().to_string().to_lowercase();
        let id = crate::reply::sha(name.as_bytes());
        PathBuf::from(format!(r"\\.\pipe\smidvi-tools-{}", &id[..16]))
    }
}

fn list() -> Value {
    let tool = |name: &str, what: &str, props: Value, need: &[&str]| json!({ "name": name, "description": what, "inputSchema": { "type": "object", "properties": props, "required": need } });
    let text = |what: &str| json!({ "type": "string", "description": what });
    json!([
        tool(
            "remember",
            "Remember a lasting fact or preference, for every later chat. Never passwords or keys.",
            json!({ "text": text("One fact, in one or two sentences"), "everyone": { "type": "boolean", "description": "Also for the other agents" } }),
            &["text"]
        ),
        tool(
            "forget",
            "Forget something that is wrong or no longer needed.",
            json!({ "id": text("The id between brackets, from what you remembered") }),
            &["id"]
        ),
        tool(
            "memories",
            "Read everything that you remember now.",
            json!({}),
            &[]
        ),
        tool(
            "search_messages",
            "Search earlier messages in the chats that you are in.",
            json!({ "words": text("Words that are all in the message") }),
            &["words"]
        ),
        tool(
            "send_file",
            "Send a file from this computer to the person, in this chat.",
            json!({ "path": text("Path of the file") }),
            &["path"]
        ),
        tool(
            "agents",
            "Read which agents there are, what they are for and which subagents belong to you.",
            json!({}),
            &[]
        ),
        tool(
            "start_thread",
            "Give a task to yourself, to one of your subagents or to another agent, in a thread of its own. You go on here. The result comes to this chat when it is done.",
            json!({ "title": text("Short title"), "task": text("The whole task. The thread cannot see this chat"), "agent": text("Name of a subagent or another agent, or leave it out for yourself") }),
            &["title", "task"]
        ),
        tool("routines", "Read the routines there are.", json!({}), &[]),
        tool(
            "make_routine",
            "Make a routine that gives you a task at set times. Give one of: every_minutes, time, or once.",
            json!({
                "name": text("Short name"), "task": text("What to do each time"),
                "every_minutes": { "type": "integer" },
                "time": text("Time of the day, such as 08:30"),
                "days": { "type": "array", "items": { "type": "integer" }, "description": "With time: 1 is Monday, 7 is Sunday. Leave it out for every day" },
                "once": text("One time only, such as 2027-01-31T08:30"),
            }),
            &["name", "task"]
        ),
        tool(
            "delete_routine",
            "Delete a routine of your own.",
            json!({ "id": text("Its id") }),
            &["id"]
        ),
        tool(
            "ask",
            "Ask the owner a question with buttons. The answer comes back here, and the question survives a Smidvi restart.",
            json!({
                "question": text("The short question"),
                "choices": { "type": "array", "items": { "type": "string" }, "description": "2 to 8 button labels" }
            }),
            &["question", "choices"]
        ),
        tool(
            "sudo",
            "Run one command on the real computer with sudo, only when the owner allowed it. The password never reaches you.",
            json!({ "command": text("The exact shell command") }),
            &["command"]
        ),
        tool(
            "skills",
            "Read the names and short descriptions of the skills the owner made available to you.",
            json!({}),
            &[]
        ),
        tool(
            "read_skill",
            "Read the full text of one skill that is available to you. Only read a skill when you need it.",
            json!({ "name": text("The skill name from the skills tool") }),
            &["name"]
        ),
        tool(
            "propose_skill",
            "Suggest a new skill or an improvement to an existing skill. It only counts after the owner keeps it.",
            json!({
                "name": text("Lowercase name with letters, digits and hyphens"),
                "description": text("One short line about when to use it"),
                "body": text("The full Markdown text of the skill"),
                "why": text("Why this is useful, in a line")
            }),
            &["name", "description", "body"]
        ),
    ])
}

// In the server

pub fn listen(hub: &Arc<Hub>) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let path = socket(&hub.config.data);
        let folder = path.parent().expect("it has a folder");
        std::fs::create_dir_all(folder)?;
        // A computer of its own mounts this folder, and its user seldom has the number of the
        // user of Smidvi. Others on this computer cannot pass the data folder, which is
        // closed to them, and every request still needs the token of a running session.
        std::fs::set_permissions(folder, std::fs::Permissions::from_mode(0o711))?;
        let _ = std::fs::remove_file(&path);
        let door = UnixListener::bind(&path)?;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o666))?;
        let hub = hub.clone();
        let permits = Arc::new(Semaphore::new(TOOLS_AT_ONCE));
        tokio::spawn(async move {
            loop {
                match door.accept().await {
                    Ok((line, _)) => {
                        let Ok(permit) = permits.clone().try_acquire_owned() else {
                            continue;
                        };
                        let hub = hub.clone();
                        tokio::spawn(async move {
                            let _permit = permit;
                            let _ = serve(hub, line).await;
                        });
                    }
                    Err(_) => tokio::time::sleep(std::time::Duration::from_millis(100)).await,
                }
            }
        });
        return Ok(());
    }
    #[cfg(windows)]
    {
        use tokio::net::windows::named_pipe::ServerOptions;
        let name = socket(&hub.config.data).display().to_string();
        let hub = hub.clone();
        let permits = Arc::new(Semaphore::new(TOOLS_AT_ONCE));
        tokio::spawn(async move {
            let mut server = match ServerOptions::new().first_pipe_instance(true).create(&name) {
                Ok(server) => server,
                Err(e) => {
                    eprintln!("smidvi: tools pipe: {e}");
                    return;
                }
            };
            loop {
                if server.connect().await.is_err() {
                    tokio::time::sleep(std::time::Duration::from_millis(100)).await;
                    continue;
                }
                let connected = server;
                server = match ServerOptions::new().create(&name) {
                    Ok(next) => next,
                    Err(_) => break,
                };
                let Ok(permit) = permits.clone().try_acquire_owned() else {
                    drop(connected);
                    continue;
                };
                let hub = hub.clone();
                tokio::spawn(async move {
                    let _permit = permit;
                    let _ = serve(hub, connected).await;
                });
            }
        });
        return Ok(());
    }
    #[allow(unreachable_code)]
    Ok(())
}

async fn serve<S: AsyncRead + AsyncWrite + Unpin>(hub: Arc<Hub>, stream: S) -> std::io::Result<()> {
    let mut line = BufReader::new(stream);
    let mut asked = String::new();
    let read = tokio::time::timeout(
        REQUEST_LINE_TIMEOUT,
        (&mut line).take(2 << 20).read_line(&mut asked),
    )
    .await
    .map_err(|_| std::io::Error::new(std::io::ErrorKind::TimedOut, "tool request timed out"))??;
    if read == 0 {
        return Ok(());
    }
    let answer = match serde_json::from_str::<Request>(&asked) {
        Ok(r) => {
            let who = hub.live().tokens.get(&r.token).cloned();
            match who {
                Some((chat, agent)) => {
                    let member_chat = hub
                        .store
                        .chat(&chat)
                        .ok()
                        .flatten()
                        .is_some_and(|c| !c.people.is_empty());
                    if member_chat && r.name != "send_file" {
                        Err("tools are not available in member chats".into())
                    } else if r.bytes > 0 || r.name == "send_file" {
                        send_file(&hub, &chat, &agent, r, &mut line).await
                    } else {
                        call(&hub, &chat, &agent, &r.name, &r.with).await
                    }
                }
                None => Err("this session is over".into()),
            }
        }
        Err(e) => Err(e.to_string()),
    };
    let mut answer = serde_json::to_string(&answer)?;
    answer.push('\n');
    line.get_mut().write_all(answer.as_bytes()).await
}

async fn send_file<S: AsyncRead + Unpin>(
    hub: &Arc<Hub>,
    chat: &str,
    agent: &str,
    r: Request,
    from: &mut BufReader<S>,
) -> Result<String, String> {
    let recipient = || -> Result<Option<String>, String> {
        let c = hub
            .store
            .chat(chat)
            .map_err(|_| "missing chat")?
            .ok_or("missing chat")?;
        let a = hub
            .store
            .get::<Agent>(agent)
            .map_err(|_| "missing agent")?
            .ok_or("missing agent")?;
        if !c.members.iter().any(|id| id == agent)
            || crate::members::for_chat(hub, &c, &a).map_err(say)?.no_files
        {
            return Err(crate::members::FILES_OFF.into());
        }
        if !c.people.is_empty() && hub.rights_of(agent).map_err(say)? != RightsMode::Shielded {
            return Err("tools are not available in member chats".into());
        }
        Ok(c.people.first().cloned())
    };
    let member = recipient()?;
    if r.bytes == 0 || r.bytes > hub.config.max_upload_mb << 20 {
        return Err(format!(
            "a file is 1 byte to {} MB",
            hub.config.max_upload_mb
        ));
    }
    let start = (from.take(r.bytes), r.bytes);
    let pieces = futures_util::stream::try_unfold(start, async |(mut from, left)| {
        let mut piece = Vec::with_capacity(64 << 10);
        let n = from.read_buf(&mut piece).await.map_err(|e| e.to_string())?;
        match n {
            0 if left > 0 => Err("the file was cut off".to_string()),
            0 => Ok(None),
            n => Ok(Some((piece, (from, left - n as u64)))),
        }
    });
    let name = r.with["name"].as_str().unwrap_or("file");
    let file = match &member {
        Some(id) => files::save_owned(hub, name, pieces, Some((id, chat))).await,
        None => files::save(hub, name, pieces).await,
    }
    .map_err(say)?;
    if recipient()? != member {
        return Err("access changed".into());
    }
    let parts = vec![Part::File(file)];
    let m = Message {
        id: random(8),
        chat: chat.into(),
        author: Author::Agent(agent.into()),
        at: clock::now(),
        parts,
        ..Default::default()
    };
    hub.post(m).map_err(say)?;
    Ok("Sent.".into())
}

fn say(f: Fault) -> String {
    match f {
        Fault::Other(t) => t,
        Fault::Gone => "it does not exist".into(),
        Fault::Empty => "a text is missing".into(),
        Fault::TooLong => "that is too long".into(),
        Fault::Most(n) => format!("that is too long, the most is {n} characters"),
        Fault::BadTime => "that time is not possible, or it is over already".into(),
        f => format!("{f:?}"),
    }
}

async fn call(
    hub: &Arc<Hub>,
    chat: &str,
    me: &str,
    name: &str,
    with: &Value,
) -> Result<String, String> {
    if hub
        .store
        .chat(chat)
        .ok()
        .flatten()
        .is_some_and(|c| !c.people.is_empty())
    {
        return Err("tools are not available in member chats".into());
    }
    let text = |key: &str| with[key].as_str().unwrap_or("").to_string();
    let agents = db(hub.store.all::<Agent>()).map_err(say)?;
    let name_of = |id: &str| {
        agents
            .iter()
            .find(|a| a.id == id)
            .map(|a| a.name.as_str())
            .unwrap_or("?")
            .to_string()
    };
    match name {
        "remember" => {
            let text = trimmed(&text("text"), 4000).map_err(say)?;
            let mine = db(hub.store.all::<Memory>()).map_err(say)?;
            let limit = crate::settings::memory_settings(hub)
                .map_err(say)?
                .memories_per_agent as usize;
            let visible = mine
                .iter()
                .filter(|m| m.agent.as_ref().is_none_or(|a| a == me))
                .count();
            if visible >= limit {
                return Err("the memory is full, forget something first".into());
            }
            if mine
                .iter()
                .any(|m| m.text == text && m.agent.as_ref().is_none_or(|a| a == me))
            {
                return Ok("You already knew that.".into());
            }
            let agent = if with["everyone"] == true {
                None
            } else {
                Some(me.to_string())
            };
            let m = Memory {
                id: random(8),
                agent,
                text,
                at: clock::now(),
            };
            db(hub.store.put(&m)).map_err(say)?;
            Ok(format!("Remembered as [{}].", m.id))
        }
        "forget" => {
            let m = db(hub.store.get::<Memory>(&text("id")))
                .map_err(say)?
                .filter(|m| m.agent.as_ref().is_none_or(|a| a == me));
            let m = m.ok_or("you have no memory with that id")?;
            db(hub.store.drop_one::<Memory>(&m.id)).map_err(say)?;
            Ok("Forgotten.".into())
        }
        "memories" => {
            let list = db(hub.store.all::<Memory>()).map_err(say)?;
            let list: Vec<String> = list
                .iter()
                .filter(|m| m.agent.as_ref().is_none_or(|a| a == me))
                .map(|m| format!("[{}] {}", m.id, m.text))
                .collect();
            Ok(if list.is_empty() {
                "Nothing yet.".into()
            } else {
                list.join("\n")
            })
        }
        "search_messages" => {
            let chats = db(hub.store.all::<Chat>()).map_err(say)?;
            // A thread for another agent has to manage with its task: it does not see more.
            let apart = db(hub.store.setting(&format!("report:{chat}"))).map_err(say)?;
            let mine: Vec<String> = chats
                .iter()
                .filter(|c| c.people.is_empty())
                .filter(|c| c.members.iter().any(|m| m == me))
                .filter(|c| apart.is_none() || c.id == chat)
                .map(|c| c.id.clone())
                .collect();
            let found = db(hub.store.search(&text("words"), Some(&mine), 20)).map_err(say)?;
            let lines = found.iter().map(|f| {
                let who = match &f.author {
                    Author::Owner => "owner".into(),
                    Author::Smidvi => "Smidvi".into(),
                    Author::Agent(id) => name_of(id),
                };
                let day = clock::local(f.at, &crate::settings::zone(hub))
                    .map(|t| t.strftime("%Y-%m-%d %H:%M").to_string())
                    .unwrap_or_default();
                let title = chats
                    .iter()
                    .find(|c| c.id == f.chat)
                    .map(|c| c.title.as_str())
                    .unwrap_or("");
                format!("{day} {who} ({title}): {}", f.text.replace('\n', " "))
            });
            let lines: Vec<String> = lines.collect();
            Ok(if lines.is_empty() {
                "Nothing found.".into()
            } else {
                lines.join("\n")
            })
        }
        "agents" => Ok(agents
            .iter()
            .filter(|a| a.parent.is_none() || a.parent.as_deref() == Some(me))
            .map(|a| {
                let parent = a
                    .parent
                    .as_deref()
                    .and_then(|id| agents.iter().find(|p| p.id == id))
                    .map(|p| format!(" [subagent of {}]", p.name))
                    .unwrap_or_default();
                if a.role.trim().is_empty() {
                    format!("{}{}", a.name, parent)
                } else {
                    format!("{}: {}{}", a.name, a.role, parent)
                }
            })
            .collect::<Vec<_>>()
            .join("\n")),
        "start_thread" => {
            if agents.iter().any(|a| a.id == me && a.parent.is_some()) {
                return Err("a subagent cannot start another thread".into());
            }
            if db(hub.store.setting(&format!("report:{chat}")))
                .map_err(say)?
                .is_some()
            {
                return Err("this is such a thread itself, so do the work here".into());
            }
            let other = text("agent");
            let who = if other.is_empty() {
                Some(me)
            } else {
                agents
                    .iter()
                    .find(|a| a.handle() == handle(&other))
                    .map(|a| a.id.as_str())
            };
            let who = who.ok_or("there is no agent with that name")?.to_string();
            if let Some(target) = agents.iter().find(|a| a.id == who)
                && let Some(parent) = target.parent.as_deref()
                && parent != me
            {
                return Err("that agent is a subagent of another agent".into());
            }
            // Otherwise an agent in its own computer could have the work done outside it.
            if hub.per_agent()
                && hub.rights_of(me).map_err(say)? == RightsMode::Shielded
                && hub.rights_of(&who).map_err(say)? == RightsMode::Full
            {
                return Err("that agent has full rights, and an agent in its own computer cannot give it work".into());
            }
            if who != me {
                let access = |id: &str| {
                    agents
                        .iter()
                        .find(|a| a.id == id)
                        .map(|a| crate::members::effective(a, None))
                        .ok_or("unknown agent")
                };
                let from = access(me)?;
                let to = access(&who)?;
                let shielded = hub.rights_of(me).map_err(say)? == RightsMode::Shielded;
                if (from.no_files && !to.no_files)
                    || (shielded && ((from.offline && !to.offline) || (!from.lan && to.lan)))
                {
                    return Err(
                        "cannot delegate to an agent with broader workspace permissions".into(),
                    );
                }
            }
            let (title, task) = (
                trimmed(&text("title"), 80).map_err(say)?,
                trimmed(&text("task"), 60_000).map_err(say)?,
            );
            let thread = Chat {
                kind: ChatKind::Thread,
                title,
                members: vec![who.clone()],
                parent: Some(chat.into()),
                ..Default::default()
            };
            let thread = hub.save_chat(thread).map_err(say)?;
            db(hub.store.set(&format!("report:{}", thread.id), Some(me))).map_err(say)?;
            let task = format!("Task from {}:\n\n{task}", name_of(me));
            let parts = vec![Part::Text(task)];
            let m = Message {
                id: random(8),
                chat: thread.id.clone(),
                author: Author::Smidvi,
                at: clock::now(),
                parts,
                ..Default::default()
            };
            hub.post(m).map_err(say)?;
            run::wake(hub, &thread.id, &who);
            Ok(
                "The thread has started. Its result comes to this chat, so do not wait for it."
                    .into(),
            )
        }
        "routines" => {
            let list = db(hub.store.all::<Routine>()).map_err(say)?;
            let when = |t: Option<Time>| {
                t.and_then(|t| clock::local(t, &crate::settings::zone(hub)).ok())
                    .map(|t| t.strftime("%Y-%m-%d %H:%M").to_string())
            };
            let lines: Vec<String> = list
                .iter()
                .map(|r| {
                    let next = if r.on {
                        when(r.next).unwrap_or("when it is called".into())
                    } else {
                        "off".into()
                    };
                    format!(
                        "[{}] {} ({}), next: {next}",
                        r.id,
                        r.name,
                        name_of(&r.agent)
                    )
                })
                .collect();
            Ok(if lines.is_empty() {
                "None yet.".into()
            } else {
                lines.join("\n")
            })
        }
        "make_routine" => {
            if !crate::settings::may_manage(hub, me) {
                return Err("this agent may not manage".into());
            }
            let when = if let Some(n) = with["every_minutes"].as_u64() {
                if n < 5 {
                    return Err("5 minutes is the shortest".into());
                }
                When::Every {
                    minutes: n.min(u32::MAX.into()) as u32,
                }
            } else if let Some(t) = with["time"].as_str() {
                let (h, m) = t.split_once(':').ok_or("a time is HH:MM")?;
                let days = with["days"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|d| d.as_u64())
                    .map(|d| d.min(99) as u8)
                    .collect();
                When::Daily {
                    hour: h.trim().parse().map_err(|_| "a time is HH:MM")?,
                    minute: m.trim().parse().map_err(|_| "a time is HH:MM")?,
                    days,
                }
            } else if let Some(t) = with["once"].as_str() {
                let at: jiff::civil::DateTime = t
                    .parse()
                    .map_err(|_| "once is a date and time, such as 2027-01-31T08:30")?;
                let at = at
                    .in_tz(&crate::settings::zone(hub))
                    .map_err(|e| e.to_string())?;
                When::Once {
                    at: at.timestamp().as_millisecond(),
                }
            } else {
                return Err("give every_minutes, time or once".into());
            };
            let r = Routine {
                name: text("name"),
                prompt: text("task"),
                agent: me.into(),
                when,
                on: true,
                ..Default::default()
            };
            let r = hub.save_routine(r).map_err(say)?;
            let next = r
                .next
                .and_then(|t| clock::local(t, &crate::settings::zone(hub)).ok())
                .map(|t| t.strftime("%A %-d %B, %H:%M").to_string());
            Ok(format!(
                "Made as [{}]. First time: {}.",
                r.id,
                next.unwrap_or_default()
            ))
        }
        "delete_routine" => {
            if !crate::settings::may_manage(hub, me) {
                return Err("this agent may not manage".into());
            }
            let r = db(hub.store.get::<Routine>(&text("id")))
                .map_err(say)?
                .filter(|r| r.agent == me)
                .ok_or("you have no routine with that id")?;
            hub.delete_routine(&r.id).map_err(say)?;
            Ok("Deleted.".into())
        }
        "skills" => {
            let list = skills::allowed(hub, me).map_err(say)?;
            let lines: Vec<String> = list
                .iter()
                .map(|s| format!("- {}: {}", s.name, s.description))
                .collect();
            Ok(if lines.is_empty() {
                "None yet.".into()
            } else {
                lines.join("\n")
            })
        }
        "read_skill" => skills::read_for(hub, me, &text("name")),
        "propose_skill" => skills::propose(
            hub,
            me,
            &text("name"),
            &text("description"),
            &text("body"),
            &text("why"),
        ),
        "ask" => {
            let title = trimmed(&text("question"), 500).map_err(say)?;
            let mut labels: Vec<String> = Vec::new();
            for v in with["choices"].as_array().into_iter().flatten() {
                let label = v.as_str().unwrap_or("").trim().to_string();
                if label.is_empty() || label.chars().count() > 80 {
                    return Err("each choice needs a short label".into());
                }
                if labels.contains(&label) {
                    return Err("the choices must be different".into());
                }
                labels.push(label);
            }
            if !(2..=8).contains(&labels.len()) {
                return Err("give 2 to 8 choices".into());
            }
            let choices = labels
                .into_iter()
                .map(|name| Choice {
                    id: name.clone(),
                    name,
                    kind: "choice".into(),
                })
                .collect();
            let question = Question {
                id: random(8),
                chat: chat.into(),
                agent: me.into(),
                title,
                detail: String::new(),
                choices,
                kind: QuestionKind::Choice,
            };
            match hub.ask_question(question).await.map_err(say)? {
                Some(answer) => Ok(format!("The owner chose: {answer}")),
                None => Err("the question was cancelled".into()),
            }
        }
        "sudo" => {
            let command = trimmed(&text("command"), 4000).map_err(say)?;
            if hub.rights_of(me).map_err(say)? != RightsMode::Full {
                return Err("sudo on the real computer is only available with full rights".into());
            }
            let agent: Agent = db(hub.store.get(me))
                .map_err(say)?
                .ok_or("this agent no longer exists")?;
            match agent.sudo_mode {
                SudoMode::Never => return Err("sudo is turned off for this agent".into()),
                SudoMode::Ask => {
                    let choices = vec![
                        Choice {
                            id: "allow".into(),
                            name: "Allow".into(),
                            kind: "allow_once".into(),
                        },
                        Choice {
                            id: "deny".into(),
                            name: "Refuse".into(),
                            kind: "reject_once".into(),
                        },
                    ];
                    let question = Question {
                        id: random(8),
                        chat: chat.into(),
                        agent: me.into(),
                        title: "Run this command with sudo?".into(),
                        detail: format!("sudo /bin/sh -c\n{}", show_command(&command)),
                        choices,
                        kind: QuestionKind::Confirm,
                    };
                    let answer = hub.ask_question(question).await.map_err(say)?;
                    if answer.as_deref() != Some("allow") {
                        return Err("the owner refused the sudo command".into());
                    }
                }
                SudoMode::Always => {}
            }
            let password = hub.sudo_password().map_err(say)?;
            let (status, output) = run_sudo(hub, &command, password.as_deref()).await?;
            Ok(format!("sudo finished with status {status}.\n{output}"))
        }
        _ => Err("there is no such tool".into()),
    }
}

/// Shows a command as it is, with only invisible characters made visible.
pub fn show_command(command: &str) -> String {
    let mut out = String::new();
    for c in command.chars() {
        match c {
            '\n' => out.push('\n'),
            '\r' => out.push('\u{240d}'),
            '\t' => out.push('\u{2409}'),
            c if c.is_control() => {
                let code = c as u32;
                if code < 0x20 {
                    out.push(char::from_u32(0x2400 + code).unwrap_or('?'));
                } else if code == 0x7f {
                    out.push('\u{2421}');
                } else {
                    out.push_str(&format!("\\u{{{code:x}}}"));
                }
            }
            c => out.push(c),
        }
    }
    out
}

async fn run_sudo(
    hub: &Hub,
    command: &str,
    password: Option<&str>,
) -> Result<(i32, String), String> {
    run_sudo_with(
        hub,
        "sudo",
        command,
        password,
        std::time::Duration::from_secs(120),
    )
    .await
}

async fn run_sudo_with(
    hub: &Hub,
    program: &str,
    command: &str,
    password: Option<&str>,
    limit: std::time::Duration,
) -> Result<(i32, String), String> {
    let mut cmd = tokio::process::Command::new(program);
    if password.is_some() {
        // sudo reads the password from stdin. When sudo needs no password, the shell
        // closes stdin for the command before it starts, so the command sees nothing.
        let wrapped = format!("exec 0</dev/null\n{command}");
        cmd.args(["-S", "-k", "-p", "", "--", "/bin/sh", "-c", &wrapped]);
    } else {
        cmd.args(["-n", "--", "/bin/sh", "-c", command]);
    }
    cmd.stdin(if password.is_some() {
        Stdio::piped()
    } else {
        Stdio::null()
    })
    .stdout(Stdio::piped())
    .stderr(Stdio::piped())
    .kill_on_drop(true);
    #[cfg(unix)]
    cmd.process_group(0);
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("{program} is not available: {e}"))?;
    #[cfg(unix)]
    let raw_pid = child
        .id()
        .and_then(|p| rustix::process::Pid::from_raw(p as i32));
    #[cfg(windows)]
    let task_pid = child.id();
    if let (Some(pw), Some(mut stdin)) = (password, child.stdin.take()) {
        stdin
            .write_all(format!("{pw}\n").as_bytes())
            .await
            .map_err(|_| "the sudo password could not be sent".to_string())?;
        let _ = stdin.shutdown().await;
    }
    let out = {
        let wait = child.wait_with_output();
        tokio::pin!(wait);
        match tokio::time::timeout(limit, &mut wait).await {
            Ok(Ok(out)) => out,
            Ok(Err(e)) => return Err(e.to_string()),
            Err(_) => {
                #[cfg(unix)]
                if let Some(pid) = raw_pid {
                    let _ = rustix::process::kill_process_group(pid, rustix::process::Signal::KILL);
                }
                #[cfg(windows)]
                if let Some(pid) = task_pid {
                    let _ = std::process::Command::new("taskkill")
                        .args(["/PID", &pid.to_string(), "/T", "/F"])
                        .stdout(Stdio::null())
                        .stderr(Stdio::null())
                        .status();
                }
                return match tokio::time::timeout(std::time::Duration::from_secs(5), &mut wait)
                    .await
                {
                    Ok(_) => Err("the sudo command took too long and was stopped".into()),
                    Err(_) => Err("the sudo command took too long and may still be running".into()),
                };
            }
        }
    };
    let mut text = String::from_utf8_lossy(&out.stdout).to_string();
    let err = String::from_utf8_lossy(&out.stderr);
    if !err.trim().is_empty() {
        if !text.is_empty() && !text.ends_with('\n') {
            text.push('\n');
        }
        text.push_str(&err);
    }
    text = hub.redact(&text);
    if let Some(pw) = password {
        text = text.replace(pw, "***");
    }
    if text.len() > 20_000 {
        text.truncate(text.floor_char_boundary(20_000));
        text.push_str("\n...");
    }
    let status = out.status.code().unwrap_or(-1);
    Ok((status, text))
}

// In the brain
// In the brain

/// `smidvi tools`: reads MCP from stdin until the brain stops.
pub async fn bridge() -> Result<(), String> {
    let need = |name: &str| {
        std::env::var(name)
            .map_err(|_| format!("{name} is not set: a brain starts this, not a person"))
    };
    let (socket, token) = (need("SMIDVI_SOCKET")?, need("SMIDVI_TOKEN")?);
    let mut lines = BufReader::new(tokio::io::stdin()).lines();
    let mut out = tokio::io::stdout();
    while let Some(line) = lines.next_line().await.map_err(|e| e.to_string())? {
        let Ok(m) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        let Some(id) = m.get("id").filter(|i| !i.is_null()) else {
            continue;
        };
        let mut answer = json!({ "jsonrpc": "2.0", "id": id });
        match m["method"].as_str().unwrap_or("") {
            "initialize" => {
                answer["result"] = json!({
                    "protocolVersion": m["params"]["protocolVersion"].as_str().unwrap_or("2025-06-18"),
                    "capabilities": { "tools": {} },
                    "serverInfo": { "name": "smidvi", "version": env!("CARGO_PKG_VERSION") },
                })
            }
            "ping" => answer["result"] = json!({}),
            "tools/list" => {
                let mut tools = list();
                if let Some(mode) = std::env::var_os("SMIDVI_FILES_ONLY") {
                    tools
                        .as_array_mut()
                        .unwrap()
                        .retain(|t| mode == "1" && t["name"] == "send_file");
                }
                answer["result"] = json!({"tools":tools});
            }
            "tools/call" => {
                let with = m["params"]["arguments"].clone();
                let done = pass(
                    &socket,
                    &token,
                    m["params"]["name"].as_str().unwrap_or(""),
                    with,
                )
                .await;
                let (text, wrong) = match done {
                    Ok(t) => (t, false),
                    Err(t) => (t, true),
                };
                answer["result"] =
                    json!({ "content": [{ "type": "text", "text": text }], "isError": wrong });
            }
            _ => answer["error"] = json!({ "code": -32601, "message": "Method not found" }),
        }
        let mut line = answer.to_string();
        line.push('\n');
        out.write_all(line.as_bytes())
            .await
            .map_err(|e| e.to_string())?;
        out.flush().await.map_err(|e| e.to_string())?;
    }
    Ok(())
}

async fn pass(socket: &str, token: &str, name: &str, mut with: Value) -> Result<String, String> {
    let mut file = None;
    let mut bytes = 0;
    if name == "send_file" {
        // Read here, with the rights of the brain. The server never opens a path it is told.
        let path = with["path"].as_str().unwrap_or("").to_string();
        let f = tokio::fs::File::open(&path)
            .await
            .map_err(|e| format!("{path}: {e}"))?;
        let about = f.metadata().await.map_err(|e| e.to_string())?;
        if !about.is_file() {
            return Err(format!("{path} is not a file"));
        }
        bytes = about.len();
        with = json!({ "name": Path::new(&path).file_name().map(|n| n.to_string_lossy()).unwrap_or_default() });
        file = Some(f);
    }
    #[cfg(unix)]
    let mut line = UnixStream::connect(socket)
        .await
        .map_err(|e| format!("Smidvi cannot be reached: {e}"))?;
    #[cfg(windows)]
    let mut line = tokio::net::windows::named_pipe::ClientOptions::new()
        .open(socket)
        .map_err(|e| format!("Smidvi cannot be reached: {e}"))?;
    let mut ask = serde_json::to_string(&Request {
        token: token.into(),
        name: name.into(),
        with,
        bytes,
    })
    .map_err(|e| e.to_string())?;
    ask.push('\n');
    line.write_all(ask.as_bytes())
        .await
        .map_err(|e| e.to_string())?;
    if let Some(f) = file {
        // When the server refuses a large file it stops reading. Its answer says why.
        let _ = tokio::io::copy(&mut f.take(bytes), &mut line).await;
    }
    let mut answer = String::new();
    BufReader::new(line)
        .read_line(&mut answer)
        .await
        .map_err(|e| e.to_string())?;
    serde_json::from_str::<Result<String, String>>(&answer)
        .map_err(|_| "Smidvi gave no answer".to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use crate::store::Store;

    #[test]
    fn a_command_is_shown_without_escaped_quotes_or_newlines() {
        assert_eq!(
            show_command("echo \"hi\"\necho two"),
            "echo \"hi\"\necho two"
        );
        assert_eq!(
            show_command("a\\b\tbell\u{0007}"),
            "a\\b\u{2409}bell\u{2407}"
        );
        assert!(!show_command("echo \"hi\"\nnext").contains("\\n"));
    }

    #[tokio::test]
    async fn a_sudo_timeout_kills_the_whole_process_group() {
        let dir = std::env::temp_dir().join(format!("smidvi-sudo-{}", crate::reply::random(6)));
        std::fs::create_dir_all(&dir).unwrap();
        let fake = dir.join("sudo");
        std::fs::write(
            &fake,
            "#!/bin/sh\nfor a in \"$@\"; do last=\"$a\"; done\nexec /bin/sh -c \"$last\"\n",
        )
        .unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        let text = format!(
            "listen='127.0.0.1:1'\ndata='{}'\nweb='/w'\nzone='Europe/Amsterdam'\ntrusted_proxy='127.0.0.1'\n",
            dir.display()
        );
        let hub = crate::hub::Hub::new(Config::parse(&text).unwrap(), Store::empty()).unwrap();
        let child_file = dir.join("child.pid");
        let command = format!("sleep 30 & echo $! > {}; wait", child_file.display());
        let why = run_sudo_with(
            &hub,
            &fake.to_string_lossy(),
            &command,
            None,
            std::time::Duration::from_millis(150),
        )
        .await
        .unwrap_err();
        assert!(why.contains("stopped"), "{why}");
        if let Ok(pid) = std::fs::read_to_string(&child_file) {
            let pid = pid.trim().to_string();
            let mut alive = true;
            for _ in 0..10 {
                let running = if cfg!(target_os = "linux") {
                    std::path::Path::new(&format!("/proc/{pid}")).exists()
                } else {
                    std::process::Command::new("kill")
                        .args(["-0", &pid])
                        .stdout(std::process::Stdio::null())
                        .stderr(std::process::Stdio::null())
                        .status()
                        .is_ok_and(|s| s.success())
                };
                if !running {
                    alive = false;
                    break;
                }
                tokio::time::sleep(std::time::Duration::from_millis(100)).await;
            }
            assert!(!alive, "child process {pid} is still running");
        }
        let _ = std::fs::remove_dir_all(dir);
    }
    #[tokio::test]
    async fn memory_limit_and_agent_management_role_are_enforced() {
        let dir =
            std::env::temp_dir().join(format!("smidvi-tools-settings-{}", crate::reply::random(6)));
        std::fs::create_dir_all(&dir).unwrap();
        let text = format!(
            "listen='127.0.0.1:1'\ndata='{}'\nweb='/w'\nzone='Europe/Amsterdam'\ntrusted_proxy='127.0.0.1'\n",
            dir.display()
        );
        let hub = Arc::new(Hub::new(Config::parse(&text).unwrap(), Store::empty()).unwrap());
        hub.store
            .put(&Agent {
                id: "a".into(),
                name: "A".into(),
                brain: "plain".into(),
                ..Default::default()
            })
            .unwrap();
        crate::settings::ensure_agent_in_everyone(&hub, "a", RoleAccess::Chat).unwrap();
        let mut ms = crate::settings::memory_settings(&hub).unwrap();
        ms.memories_per_agent = 1;
        crate::settings::save_memory_settings(&hub, "d", ms).unwrap();
        assert!(
            call(&hub, "c", "a", "remember", &json!({ "text": "one fact" }))
                .await
                .is_ok()
        );
        let full = call(&hub, "c", "a", "remember", &json!({ "text": "two fact" }))
            .await
            .unwrap_err();
        assert!(full.contains("memory is full"), "{full}");
        let denied = call(
            &hub,
            "c",
            "a",
            "make_routine",
            &json!({ "name": "r", "task": "t", "time": "08:30" }),
        )
        .await
        .unwrap_err();
        assert!(denied.contains("may not manage"), "{denied}");
        let mut ev = crate::settings::roles(&hub)
            .unwrap()
            .into_iter()
            .find(|r| r.id == crate::settings::ROLE_EVERYONE)
            .unwrap();
        for x in &mut ev.agents {
            if x.agent == "a" {
                x.access = RoleAccess::Manage;
            }
        }
        crate::settings::save_role(&hub, ev).unwrap();
        let allowed = call(
            &hub,
            "c",
            "a",
            "make_routine",
            &json!({ "name": "r", "task": "t", "time": "08:30" }),
        )
        .await;
        assert!(allowed.is_ok(), "{allowed:?}");
        std::fs::remove_dir_all(dir).unwrap();
    }
}
