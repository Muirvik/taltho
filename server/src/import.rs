//! Takes over the agents, chats, memories and files of the previous app. It only reads the
//! old data, and only fills an empty Smidvi: a half import never stays behind.

use std::collections::HashMap;
use std::path::Path;

use rusqlite::{Connection, OpenFlags};
use serde_json::Value;
use smidvi_shared::*;

use crate::clock;
use crate::config::Config;
use crate::reply::{random, sha};
use crate::skills;
use crate::store::Store;

/// The database that is being filled. It gets its real name when everything is in it.
const NEW: &str = "smidvi.db.new";

pub fn run(config: &Config, old: &Path, files: &Path) -> Result<String, String> {
    let real = config.data.join("smidvi.db");
    if real.exists() {
        return Err(format!(
            "{} is there already. An import only fills a new, empty Smidvi",
            real.display()
        ));
    }
    let db = Connection::open_with_flags(old, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|e| format!("{}: {e}", old.display()))?;
    let disk = |e: std::io::Error| format!("{}: {e}", config.data.display());
    std::fs::create_dir_all(config.data.join("files")).map_err(disk)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&config.data, std::fs::Permissions::from_mode(0o700))
            .map_err(disk)?;
    }
    let new = config.data.join(NEW);
    clear(&new);
    let done = Store::open(&new).and_then(|store| {
        let mut import = Import {
            db,
            store,
            config,
            owner: String::new(),
            notes: vec![],
        };
        import.all(files).map_err(|e| format!("import: {e}"))
    });
    match done {
        // The store is closed by now, so everything is in this one file.
        Ok(said) => {
            std::fs::rename(&new, &real).map_err(disk)?;
            Ok(said)
        }
        Err(e) => {
            clear(&new);
            Err(e)
        }
    }
}

fn clear(new: &Path) {
    for end in ["", "-wal", "-shm"] {
        let _ = std::fs::remove_file(format!("{}{end}", new.display()));
    }
}

struct Import<'a> {
    db: Connection,
    store: Store,
    config: &'a Config,
    owner: String,
    /// What the person has to know afterwards.
    notes: Vec<String>,
}

type Try<T> = Result<T, Box<dyn std::error::Error>>;

impl Import<'_> {
    fn all(&mut self, files: &Path) -> Try<String> {
        let name = self.person()?;
        let agents = self.agents()?;
        let chats = self.chats(&agents)?;
        let (messages, missing) = self.messages(&chats)?;
        let memories = self.memories(&agents)?;
        let kept = self.files(files)?;
        let routines = self.routines(&agents)?;
        let skills = self.skills()?;
        for c in &chats {
            self.store.read(&c.id)?;
        }
        if missing > 0 {
            self.notes
                .push(format!("{missing} tools have no details any more"));
        }
        // Imported data never choose rights. Use the setting in smidvi.toml, or shielded.
        self.store
            .ensure_rights(self.config.rights.mode.unwrap_or(RightsMode::Shielded))?;
        let mut said = format!(
            "{name}: {} agents, {} chats, {messages} messages, {memories} memories, {kept} files, {routines} routines, {skills} skills",
            agents.len(),
            chats.len()
        );
        for n in &self.notes {
            said += &format!("\n- {n}");
        }
        Ok(said)
    }

    /// The owner keeps the same name and password.
    fn person(&mut self) -> Try<String> {
        let (id, name, hash): (String, String, String) = self.db.query_row(
            "SELECT id, username, password FROM users WHERE role = 'owner' ORDER BY at LIMIT 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )?;
        if !hash.starts_with("$argon2") {
            return Err("the password of the owner is kept in an unknown way".into());
        }
        self.store.claim(&name, &hash)?;
        self.owner = id;
        Ok(name)
    }

    fn rows(&self, sql: &str) -> Try<Vec<(String, String, i64)>> {
        let mut q = self.db.prepare(sql)?;
        let rows = q.query_map([&self.owner], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    fn agents(&mut self) -> Try<Vec<Agent>> {
        let mut list = Vec::new();
        for (id, json, _) in self
            .rows("SELECT id, json, 0 FROM agents WHERE user = ?1 AND deleted = 0 ORDER BY rowid")?
        {
            let old: Value = serde_json::from_str(&json)?;
            let program = word(&old, "acp_agent");
            let short = program.trim_end_matches("-acp");
            let alias = match program.as_str() {
                "qwen-token-plan" | "qwen_token_plan" | "qwen-code" => "qwen",
                _ => short,
            };
            let brain = self
                .config
                .brain
                .iter()
                .find(|b| b.id == program || b.id == short || b.id == alias)
                .map(|b| b.id.clone())
                .unwrap_or_default();
            let name = word(&old, "name");
            if brain.is_empty() {
                self.notes.push(format!(
                    "{name} used {program:?}, that is not in smidvi.toml: choose a brain for it"
                ));
            }
            let options = match &old["config"] {
                Value::Object(o) => o.clone().into_iter().collect(),
                _ => Options::new(),
            };
            let agent = Agent {
                id,
                name,
                color: color(&word(&old, "color")).into(),
                glow: false,
                figure: Default::default(),
                accessory: Default::default(),
                hat: Default::default(),
                role: word(&old, "for"),
                persona: Default::default(),
                instructions: word(&old, "instructions"),
                brain,
                options,
                trust: if old["permission"] == "allow" {
                    Trust::Allow
                } else {
                    Trust::Ask
                },
                network: false,
                limits: None,
                account: None,
                local_login: false,
                sudo_mode: Default::default(),
                full: false,
                parent: None,
                fallbacks: Vec::new(),
                at: old["at"].as_i64().unwrap_or_else(clock::now),
            };
            self.store.put(&agent)?;
            list.push(agent);
        }
        Ok(list)
    }

    fn chats(&self, agents: &[Agent]) -> Try<Vec<Chat>> {
        let mains: HashMap<String, String> = self
            .rows("SELECT conversation, agent, 0 FROM main_chats WHERE user = ?1")?
            .into_iter()
            .map(|(c, a, _)| (c, a))
            .collect();
        let main_of = |agent: &str| {
            mains
                .iter()
                .find(|(_, a)| *a == agent)
                .map(|(c, _)| c.clone())
        };
        let rooms: HashMap<String, Value> = self
            .rows("SELECT conversation, json, 0 FROM rooms WHERE user = ?1")?
            .into_iter()
            .map(|(c, j, _)| Ok((c, serde_json::from_str(&j)?)))
            .collect::<Try<_>>()?;
        let picks: HashMap<String, Value> = self
            .rows("SELECT conversation, config, 0 FROM chat_picks WHERE user = ?1")?
            .into_iter()
            .map(|(c, j, _)| Ok((c, serde_json::from_str(&j)?)))
            .collect::<Try<_>>()?;
        let away: Vec<String> = self
            .rows("SELECT conversation, '', at FROM archived_threads WHERE user = ?1")?
            .into_iter()
            .map(|r| r.0)
            .collect();
        let lives = |id: &str| agents.iter().any(|a| a.id == id);

        let mut list = Vec::new();
        let mut q = self.db.prepare(
            "SELECT id, agent, title, at FROM conversations WHERE user = ?1 AND deleted = 0 ORDER BY rowid",
        )?;
        let mut rows = q.query([&self.owner])?;
        while let Some(r) = rows.next()? {
            let (id, agent, title): (String, String, String) = (r.get(0)?, r.get(1)?, r.get(2)?);
            let mut chat = Chat {
                at: r.get(3)?,
                archived: away.contains(&id),
                ..Default::default()
            };
            if let Some(room) = rooms.get(&id) {
                chat.kind = ChatKind::Room;
                chat.title = if title.is_empty() {
                    word(room, "name")
                } else {
                    title
                };
                let members = room["members"].as_array().into_iter().flatten();
                chat.members = members
                    .filter_map(|m| m.as_str())
                    .filter(|m| lives(m))
                    .map(String::from)
                    .collect();
                // The first one answers when nobody is named.
                if let Some(n) = chat.members.iter().position(|m| room["default"] == **m) {
                    chat.members[..=n].rotate_right(1);
                }
            } else {
                if !lives(&agent) {
                    continue;
                }
                if !mains.contains_key(&id) {
                    chat.kind = ChatKind::Thread;
                    chat.title = title;
                    chat.parent = main_of(&agent);
                }
                chat.members = vec![agent];
                if let Some(Value::Object(o)) = picks.get(&id) {
                    chat.options = o.clone().into_iter().collect();
                }
            }
            if chat.members.is_empty() {
                continue;
            }
            chat.id = id;
            list.push(chat);
        }
        for a in agents {
            if main_of(&a.id).is_none_or(|id| !list.iter().any(|c| c.id == id)) {
                list.push(Chat {
                    id: format!("main-{}", a.id),
                    members: vec![a.id.clone()],
                    at: a.at,
                    ..Default::default()
                });
            }
        }
        for c in &list {
            self.store.put(c)?;
        }
        Ok(list)
    }

    /// The previous app kept what a tool did in its list of events, apart from the message.
    fn tools(&self) -> Try<HashMap<String, Tool>> {
        let mut all: HashMap<String, Tool> = HashMap::new();
        for (json, _, _) in self.rows("SELECT json, '', 0 FROM events WHERE user = ?1 AND json LIKE '%\"kind\":\"tool.%' ORDER BY seq")? {
            let e: Value = serde_json::from_str(&json)?;
            let kind = word(&e, "kind");
            if !kind.starts_with("tool.") {
                continue;
            }
            let id = word(&e, "call");
            let t = all.entry(id.clone()).or_insert_with(|| Tool { id, ..Default::default() });
            for name in ["title", "did"] {
                let text = word(&e, name);
                if !text.is_empty() && !(name == "did" && text == "Used a tool") {
                    t.title = text;
                }
            }
            match &e["input"] {
                Value::Null => {}
                Value::Object(o) if o.is_empty() => {}
                v => t.input = cut(&serde_json::to_string_pretty(v)?),
            }
            if kind == "tool.started" {
                t.kind = word(&e, "tool");
            }
            if kind == "tool.finished" {
                t.state = if e["status"] == "done" { ToolState::Done } else { ToolState::Failed };
                let texts = e["output"].as_array().into_iter().flatten().filter_map(|o| o["text"].as_str());
                t.output = cut(&texts.collect::<Vec<_>>().join("\n"));
            }
        }
        Ok(all)
    }

    fn messages(&self, chats: &[Chat]) -> Try<(usize, usize)> {
        let tools = self.tools()?;
        let (mut count, mut missing) = (0, 0);
        for (id, json, at) in
            self.rows("SELECT id, json, at FROM messages WHERE user = ?1 ORDER BY at, rowid")?
        {
            let old: Value = serde_json::from_str(&json)?;
            let chat = word(&old, "conversation");
            if !chats.iter().any(|c| c.id == chat) {
                continue;
            }
            let mut parts = Vec::new();
            for b in old["blocks"].as_array().into_iter().flatten() {
                match b["kind"].as_str().unwrap_or("") {
                    "text" => push(&mut parts, Part::Text(names(&word(b, "text")))),
                    "thought" => push(&mut parts, Part::Thought(word(b, "text"))),
                    "tool" => match tools.get(&word(b, "call")) {
                        Some(t) => parts.push(Part::Tool(t.clone())),
                        None => missing += 1,
                    },
                    "file" => parts.push(Part::File(File {
                        id: word(b, "file"),
                        name: word(b, "name"),
                        mime: word(b, "mime").split(';').next().unwrap_or("").into(),
                        size: b["size"].as_u64().unwrap_or(0),
                    })),
                    kind @ ("notice" | "view" | "card") => {
                        let text = if kind == "notice" {
                            word(b, "text")
                        } else {
                            word(&b[kind], "title")
                        };
                        if !text.is_empty() {
                            parts.push(Part::Notice {
                                level: Level::Info,
                                text,
                            });
                        }
                    }
                    // A mark: where a thread began. The list of chats shows that.
                    _ => {}
                }
            }
            if parts.is_empty() {
                continue;
            }
            let message = Message {
                id,
                chat,
                author: match old["role"].as_str() {
                    Some("person") => Author::Owner,
                    Some("agent") => Author::Agent(word(&old, "agent")),
                    _ => Author::Smidvi,
                },
                at,
                state: match old["status"].as_str() {
                    None | Some("done") => MessageState::Done,
                    Some("failed") => MessageState::Failed,
                    _ => MessageState::Stopped,
                },
                parts,
                seq: 0,
            };
            if self.store.add(&message)?.is_some() {
                count += 1;
            }
        }
        Ok((count, missing))
    }

    fn memories(&self, agents: &[Agent]) -> Try<usize> {
        let mut count = 0;
        let mut q = self
            .db
            .prepare("SELECT id, agent, text, at FROM memories WHERE user = ?1 ORDER BY id")?;
        let mut rows = q.query([&self.owner])?;
        while let Some(r) = rows.next()? {
            let agent: String = r.get(1)?;
            // The memory of an agent that is gone stays behind with it.
            if !agent.is_empty() && !agents.iter().any(|a| a.id == agent) {
                continue;
            }
            self.store.put(&Memory {
                id: format!("m{}", r.get::<_, i64>(0)?),
                agent: (!agent.is_empty()).then_some(agent),
                text: r.get(2)?,
                at: r.get(3)?,
            })?;
            count += 1;
        }
        Ok(count)
    }

    /// Old routines become new routines, always turned off so nothing runs twice.
    fn routines(&mut self, agents: &[Agent]) -> Try<usize> {
        let rows =
            self.rows("SELECT id, json, next FROM routines WHERE user = ?1 ORDER BY rowid")?;
        let mut count = 0;
        for (id, json, _) in rows {
            let old: Value = match serde_json::from_str(&json) {
                Ok(v) => v,
                Err(_) => {
                    self.notes.push("one routine had unreadable data".into());
                    continue;
                }
            };
            let name = word(&old, "name");
            let label = if name.is_empty() {
                id.clone()
            } else {
                name.clone()
            };
            let agent_id = word(&old, "agent");
            let Some(agent) = agents.iter().find(|a| {
                a.id == agent_id || a.handle() == handle(&agent_id) || a.name == agent_id
            }) else {
                self.notes.push(format!(
                    "routine {label:?} belongs to an agent that was not imported"
                ));
                continue;
            };
            let prompt = match &old["prompt"] {
                Value::String(t) => t.trim().to_string(),
                _ => String::new(),
            };
            if name.trim().is_empty()
                || prompt.is_empty()
                || name.chars().count() > 80
                || prompt.chars().count() > 20_000
            {
                self.notes
                    .push(format!("routine {label:?} is missing a name or task"));
                continue;
            }
            let times = match old_schedule(&old) {
                Ok(t) => t,
                Err(why) => {
                    self.notes
                        .push(format!("routine {label:?} was not taken over: {why}"));
                    continue;
                }
            };
            for (n, when) in times.into_iter().enumerate() {
                let mut r = Routine {
                    id: if n == 0 && valid_id(&id) {
                        id.clone()
                    } else {
                        random(8)
                    },
                    name: name.trim().to_string(),
                    agent: agent.id.clone(),
                    prompt: prompt.clone(),
                    when,
                    on: false,
                    next: None,
                    ..Default::default()
                };
                if r.when == When::Called {
                    r.hook = Some(random(24));
                }
                self.store.put(&r)?;
                count += 1;
            }
        }
        Ok(count)
    }

    /// Old skills have a name, description and complete text already.
    fn skills(&mut self) -> Try<usize> {
        let mut q = self.db.prepare(
            "SELECT name, description, body, at FROM skills WHERE user = ?1 ORDER BY name",
        )?;
        let mut rows = q.query([&self.owner])?;
        let mut count = 0;
        while let Some(row) = rows.next()? {
            let name: String = row.get(0)?;
            let description: String = row.get(1)?;
            let body: String = row.get(2)?;
            let at: i64 = row.get(3)?;
            match skills::check_fields(&name, &description, &body) {
                Ok((name, description, body)) => {
                    let now = clock::now();
                    let s = Skill {
                        id: random(8),
                        name,
                        description,
                        body,
                        on: true,
                        all_agents: true,
                        agents: vec![],
                        at: if at > 0 { at } else { now },
                        updated: now,
                    };
                    self.store.put(&s)?;
                    count += 1;
                }
                Err(why) => self
                    .notes
                    .push(format!("skill {name:?} was not taken over: {why}")),
            }
        }
        Ok(count)
    }

    /// The name of a file is the mark of what is in it, so every copy is checked.
    fn files(&mut self, from: &Path) -> Try<usize> {
        let (mut count, mut lost) = (0, 0);
        for (id, _, at) in self.rows("SELECT sha, '', at FROM files WHERE user = ?1")? {
            match std::fs::read(from.join(&id)) {
                Ok(data) if sha(&data) == id => {
                    std::fs::write(self.config.data.join("files").join(&id), &data)?;
                    self.store.add_file(&id, data.len() as u64, at)?;
                    count += 1;
                }
                _ => lost += 1,
            }
        }
        if lost > 0 {
            self.notes.push(format!(
                "{lost} files are missing or damaged in {}",
                from.display()
            ));
        }
        Ok(count)
    }
}

fn word(v: &Value, name: &str) -> String {
    v[name].as_str().unwrap_or("").to_string()
}

/// Smidvi keeps this much of a tool too.
fn cut(text: &str) -> String {
    text.chars().take(16_000).collect()
}

fn push(parts: &mut Vec<Part>, part: Part) {
    if matches!(&part, Part::Text(t) | Part::Thought(t) if !t.trim().is_empty()) {
        parts.push(part);
    }
}

/// `[@Genie](loom:agent/a_1)` was how the previous app wrote a name.
fn names(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find("](loom:") {
        let (before, after) = rest.split_at(at);
        let (Some(open), Some(close)) = (before.rfind('['), after.find(')')) else {
            break;
        };
        out += &before[..open];
        out += &before[open + 1..];
        rest = &after[close + 1..];
    }
    out + rest
}

fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

fn parse_time(text: &str) -> Result<(u8, u8), String> {
    let (h, m) = text.trim().split_once(':').ok_or("a time is HH:MM")?;
    let hour: u8 = h.trim().parse().map_err(|_| "a time is HH:MM")?;
    let minute: u8 = m.trim().parse().map_err(|_| "a time is HH:MM")?;
    if hour > 23 || minute > 59 {
        return Err("a time is HH:MM".into());
    }
    Ok((hour, minute))
}

fn old_days(value: &Value) -> Result<Vec<u8>, String> {
    let Some(list) = value.as_array() else {
        return Ok(vec![]);
    };
    let mut days = Vec::new();
    for d in list {
        let n = if let Some(n) = d.as_u64() {
            if !(1..=7).contains(&n) {
                return Err("a day is outside the week".into());
            }
            n as u8
        } else if let Some(word) = d.as_str() {
            match word.trim().to_lowercase().as_str() {
                "mon" | "monday" | "ma" | "maandag" => 1,
                "tue" | "tuesday" | "di" | "dinsdag" => 2,
                "wed" | "wednesday" | "wo" | "woensdag" => 3,
                "thu" | "thursday" | "do" | "donderdag" => 4,
                "fri" | "friday" | "vr" | "vrijdag" => 5,
                "sat" | "saturday" | "za" | "zaterdag" => 6,
                "sun" | "sunday" | "zo" | "zondag" => 7,
                _ => return Err("a day is not known".into()),
            }
        } else {
            return Err("a day is not known".into());
        };
        if !days.contains(&n) {
            days.push(n);
        }
    }
    days.sort_unstable();
    if days.len() == 7 {
        days.clear();
    }
    Ok(days)
}

/// The previous app had daily, weekdays, every N minutes and several times a day.
fn old_schedule(old: &Value) -> Result<Vec<When>, String> {
    let schedule = &old["schedule"];
    if schedule.is_null() {
        if old["webhook"] == true {
            return Ok(vec![When::Called]);
        }
        return Err("no schedule".into());
    }
    if !schedule.is_object() {
        return Err("the schedule is not in a known form".into());
    }
    if let Some(rest) = schedule.get("daily").and_then(Value::as_str) {
        let (hour, minute) = parse_time(rest)?;
        return Ok(vec![When::Daily {
            hour,
            minute,
            days: vec![],
        }]);
    }
    if let Some(rest) = schedule.get("weekdays").and_then(Value::as_str) {
        let (hour, minute) = parse_time(rest)?;
        return Ok(vec![When::Daily {
            hour,
            minute,
            days: vec![1, 2, 3, 4, 5],
        }]);
    }
    if let Some(times) = schedule.get("times").and_then(Value::as_array) {
        let days = old_days(&schedule["days"])?;
        let mut out = Vec::new();
        for t in times {
            let text = t.as_str().ok_or("a time is HH:MM")?;
            let (hour, minute) = parse_time(text)?;
            out.push(When::Daily {
                hour,
                minute,
                days: days.clone(),
            });
        }
        if out.is_empty() {
            return Err("no times in the schedule".into());
        }
        return Ok(out);
    }
    if let Some(n) = schedule.get("every").and_then(Value::as_u64) {
        if schedule.get("from").is_some()
            || schedule.get("to").is_some()
            || schedule.get("days").is_some()
        {
            return Err(
                "an every-N-minutes schedule with a time window or days is not supported".into(),
            );
        }
        if !(1..=60 * 24 * 366).contains(&n) {
            return Err("the interval is not possible".into());
        }
        return Ok(vec![When::Every { minutes: n as u32 }]);
    }
    Err("the schedule is not in a known form".into())
}

fn color(name: &str) -> &'static str {
    match name {
        "coral" | "red" | "rose" => "#e5675c",
        "apricot" | "orange" => "#e08a3c",
        "gold" | "yellow" => "#c9a227",
        "green" | "sage" | "moss" => "#6fae4f",
        "teal" | "mint" => "#38a889",
        "sky" | "blue" => "#3d9fd1",
        "periwinkle" | "indigo" => "#6c86ea",
        "purple" | "violet" | "lavender" => "#9a75e6",
        "pink" => "#cf6bc4",
        "grey" | "gray" => "#8b8f98",
        _ => "",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const OLD: &str = r#"
    CREATE TABLE users (id, username, password, role, at);
    CREATE TABLE agents (id, user, json, deleted);
    CREATE TABLE conversations (id, user, agent, title, at, deleted);
    CREATE TABLE messages (id, user, conversation, json, at);
    CREATE TABLE main_chats (user, agent, conversation);
    CREATE TABLE rooms (conversation, user, json);
    CREATE TABLE chat_picks (conversation, user, config);
    CREATE TABLE archived_threads (conversation, user, at);
    CREATE TABLE events (user, seq, json);
    CREATE TABLE memories (id INTEGER PRIMARY KEY, user, agent, text, at);
    CREATE TABLE files (sha, user, at);
    CREATE TABLE routines (id TEXT PRIMARY KEY, user TEXT NOT NULL, json TEXT NOT NULL, next INTEGER NOT NULL);
    CREATE TABLE skills (user TEXT NOT NULL, name TEXT NOT NULL, description TEXT NOT NULL, body TEXT NOT NULL, at INTEGER NOT NULL, PRIMARY KEY (user, name));
    INSERT INTO users VALUES ('u', 'Sam', '$argon2id$x', 'owner', 1);
    INSERT INTO agents VALUES ('a', 'u', '{"name":"Big Bob","acp_agent":"claude-acp","color":"sky","permission":"allow","config":{"model":"m"},"at":5}', 0),
        ('b', 'u', '{"name":"Zoe","acp_agent":"other"}', 0), ('q', 'u', '{"name":"Qwen","acp_agent":"qwen-token-plan"}', 0), ('x', 'u', '{"name":"Gone"}', 1);
    INSERT INTO conversations VALUES ('c1','u','a','New conversation',1,0), ('c2','u','a','Trip',2,0), ('c3','u','','Gang',3,0), ('c4','u','x','',4,0), ('c5','u','a','',4,2);
    INSERT INTO main_chats VALUES ('u','a','c1');
    INSERT INTO rooms VALUES ('c3','u','{"members":["a","b","x"],"default":"b"}');
    INSERT INTO events VALUES ('u',1,'{"kind":"tool.started","call":"t","title":"ls","tool":"other","input":{"q":1}}'), ('u',2,'{"kind":"tool.finished","call":"t","status":"done","output":[{"kind":"text","text":"out"}]}');
    INSERT INTO messages VALUES
        ('2','u','c3','{"conversation":"c3","role":"agent","agent":"a","status":"cancelled","blocks":[{"kind":"thought","text":"hm"},{"kind":"tool","call":"t"},{"kind":"tool","call":"lost"},{"kind":"text","text":""}]}',20),
        ('1','u','c3','{"conversation":"c3","role":"person","blocks":[{"kind":"text","text":"[@Big Bob](loom:agent/a) kijk [hier](https://x.y)"}]}',10),
        ('3','u','c1','{"conversation":"c1","role":"loom","blocks":[{"kind":"mark","mark":"thread"}]}',30),
        ('4','u','c4','{"conversation":"c4","role":"person","blocks":[{"kind":"text","text":"x"}]}',40);
    INSERT INTO memories VALUES (1,'u','','all',1), (2,'u','a','his',1), (3,'u','x','gone',1);
    INSERT INTO routines VALUES
        ('r1','u','{"id":"r1","name":"Morning","agent":"a","prompt":"Give the news","schedule":{"daily":"07:00"},"on":true}',123),
        ('r2','u','{"id":"r2","name":"Pulse","agent":"a","prompt":"Check","schedule":{"every":30},"on":true}',456),
        ('r3','u','{"id":"r3","name":"Webhook","agent":"a","prompt":"Listen","schedule":null,"webhook":true,"on":true}',789);
    INSERT INTO skills VALUES ('u','old-skill','A skill from the previous app','# Old\n\nDo it.',7);
    "#;

    #[tokio::test]
    async fn the_old_password_still_works_after_import() {
        use argon2::password_hash::{PasswordHasher, SaltString};
        use argon2::{Algorithm, Argon2, Params, Version};
        let dir =
            std::env::temp_dir().join(format!("smidvi-import-pw-{}", crate::reply::random(6)));
        std::fs::create_dir_all(dir.join("old")).unwrap();
        let argon = Argon2::new(
            Algorithm::Argon2id,
            Version::V0x13,
            Params::new(65_536, 3, 1, None).unwrap(),
        );
        let salt = SaltString::encode_b64(b"0123456789abcdef").unwrap();
        let made = argon
            .hash_password(b"correct horse", &salt)
            .unwrap()
            .to_string();
        let old = Connection::open(dir.join("old.db")).unwrap();
        old.execute_batch(&OLD.replace("$argon2id$x", &made))
            .unwrap();
        let text = format!(
            "listen='0.0.0.0:1'\ndata='{}'\nweb='/w'\nzone='Europe/Amsterdam'\ntrusted_proxy='127.0.0.1'\n[[brain]]\nid='claude'\nname='C'\ncommand='c'",
            dir.join("new").display()
        );
        let config = Config::parse(&text).unwrap();
        run(&config, &dir.join("old.db"), &dir.join("old")).unwrap();
        let store = Store::open(&dir.join("new/smidvi.db")).unwrap();
        let hub = std::sync::Arc::new(crate::hub::Hub::new(config, store).unwrap());
        assert!(
            crate::auth::check(&hub, Some("Sam"), "correct horse".into())
                .await
                .unwrap()
        );
        assert!(
            !crate::auth::check(&hub, Some("Sam"), "wrong horse".into())
                .await
                .unwrap()
        );
        assert_eq!(hub.rights().unwrap(), RightsMode::Shielded);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn the_previous_app_moves_in() {
        let dir = std::env::temp_dir().join(format!("smidvi-import-{}", crate::reply::random(6)));
        std::fs::create_dir_all(dir.join("old")).unwrap();
        let old = Connection::open(dir.join("old.db")).unwrap();
        old.execute_batch(OLD).unwrap();
        let id = sha(b"hello");
        for (name, data) in [(id.as_str(), "hello"), ("bad", "not what it says")] {
            std::fs::write(dir.join("old").join(name), data).unwrap();
            old.execute("INSERT INTO files VALUES (?1, 'u', 1)", [name])
                .unwrap();
        }
        let text = format!(
            "listen='0.0.0.0:1'\ndata='{}'\nweb='/w'\nzone='Europe/Amsterdam'\ntrusted_proxy='127.0.0.1'\n[[brain]]\nid='claude'\nname='C'\ncommand='c'\n[[brain]]\nid='qwen'\nname='Q'\ncommand='q'",
            dir.join("new").display()
        );
        let config = Config::parse(&text).unwrap();
        let go = || run(&config, &dir.join("old.db"), &dir.join("old"));
        let said = go().unwrap();
        assert!(
            said.starts_with(
                "Sam: 3 agents, 5 chats, 2 messages, 2 memories, 1 files, 3 routines, 1 skills\n"
            ),
            "{said}"
        );
        assert!(
            said.contains("Zoe used") && said.contains("1 files are missing"),
            "{said}"
        );
        assert!(go().unwrap_err().contains("already"));

        let s = Store::open(&dir.join("new/smidvi.db")).unwrap();
        // Imported data without a choice in smidvi.toml becomes shielded.
        assert_eq!(
            s.setting("rights_mode").unwrap().as_deref(),
            Some("shielded")
        );
        assert_eq!(
            s.ensure_rights(RightsMode::Shielded).unwrap().as_deref(),
            Some("shielded")
        );
        let bob: Agent = s.get("a").unwrap().unwrap();
        assert_eq!(
            (bob.brain.as_str(), bob.trust, bob.color.as_str()),
            ("claude", Trust::Allow, "#3d9fd1")
        );
        assert_eq!(s.chat("c2").unwrap().unwrap().parent.as_deref(), Some("c1"));
        let qwen: Agent = s.get("q").unwrap().unwrap();
        assert_eq!(qwen.brain, "qwen");
        let room = s.chat("c3").unwrap().unwrap();
        assert_eq!(
            (room.kind, room.members, room.unread),
            (ChatKind::Room, vec!["b".to_string(), "a".into()], 0)
        );
        let (list, _) = s.page("c3", None, 9).unwrap();
        assert_eq!(list[0].text(), "@Big Bob kijk [hier](https://x.y)");
        assert_eq!(
            (list[1].state, list[1].parts.len()),
            (MessageState::Stopped, 2)
        );
        assert!(matches!(&list[1].parts[1], Part::Tool(t) if t.output == "out"));
        let r1: Routine = s.get("r1").unwrap().unwrap();
        let r2: Routine = s.get("r2").unwrap().unwrap();
        assert_eq!(
            (r1.on, r1.next, r1.when),
            (
                false,
                None,
                When::Daily {
                    hour: 7,
                    minute: 0,
                    days: vec![]
                }
            )
        );
        assert_eq!(
            (r2.on, r2.next, r2.when),
            (false, None, When::Every { minutes: 30 })
        );
        let r3: Routine = s.get("r3").unwrap().unwrap();
        assert_eq!((r3.on, r3.next, r3.when), (false, None, When::Called));
        assert!(r3.hook.as_ref().is_some_and(|h| h.len() == 48));
        let old_skill: Skill = s
            .all::<Skill>()
            .unwrap()
            .into_iter()
            .find(|x| x.name == "old-skill")
            .unwrap();
        assert_eq!(
            (old_skill.on, old_skill.all_agents, old_skill.body.as_str()),
            (true, true, r"# Old\n\nDo it.")
        );
        assert!(!dir.join("new").join(NEW).exists());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
