//! Everything Smidvi remembers, in one SQLite file. Agents, chats, memories and routines are
//! kept as the shared types themselves. Messages have columns, to page and search in them.

use std::path::Path;
use std::sync::{Mutex, MutexGuard};

use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::Serialize;
use serde::de::DeserializeOwned;
use smidvi_shared::{
    Account, AccountStatus, Agent, AuditEntry, Author, Chat, Found, Memory, Message, MessageState,
    Part, Question, RightsMode, Routine, Secret, Skill, SkillProposal, SshServer, Time,
};

pub struct Store {
    db: Mutex<Connection>,
}

/// Where an agent is in a chat: its own session at the brain, and what it has read.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Session {
    pub brain: String,
    pub id: String,
    /// The last message it was given, counted in the order in which messages were finished.
    pub seen: i64,
    /// A mark of the instructions it was given.
    pub told: String,
}

pub trait Kept: Serialize + DeserializeOwned {
    const TABLE: &'static str;
    fn id(&self) -> &str;
}

macro_rules! kept {
    ($($t:ty => $name:literal),*) => {$(impl Kept for $t { const TABLE: &'static str = $name; fn id(&self) -> &str { &self.id } })*};
}
kept!(Agent => "agent", Chat => "chat", Memory => "memory", Routine => "routine", Account => "account", Secret => "secret", Question => "question", SshServer => "ssh_server", Skill => "skill", SkillProposal => "skill_proposal");

type R<T> = rusqlite::Result<T>;
/// One stored file: id, size, time, name and mime.
type FileRow = (String, u64, Time, String, String);

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS setting (key TEXT PRIMARY KEY, value TEXT NOT NULL) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS device (hash TEXT PRIMARY KEY, id TEXT NOT NULL, name TEXT NOT NULL, at INTEGER NOT NULL, seen INTEGER NOT NULL) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS device_member (device TEXT PRIMARY KEY, member TEXT NOT NULL) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS agent (id TEXT PRIMARY KEY, data TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS chat (id TEXT PRIMARY KEY, data TEXT NOT NULL, read INTEGER NOT NULL DEFAULT 0);
CREATE TABLE IF NOT EXISTS memory (id TEXT PRIMARY KEY, data TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS routine (id TEXT PRIMARY KEY, data TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS message (
    seq INTEGER PRIMARY KEY AUTOINCREMENT,
    id TEXT NOT NULL UNIQUE,
    chat TEXT NOT NULL,
    author TEXT NOT NULL,
    at INTEGER NOT NULL,
    state TEXT NOT NULL,
    parts TEXT NOT NULL,
    ready INTEGER
);
CREATE INDEX IF NOT EXISTS message_chat ON message (chat, seq);
CREATE INDEX IF NOT EXISTS message_ready ON message (chat, ready);
CREATE UNIQUE INDEX IF NOT EXISTS message_order ON message (ready);
CREATE VIRTUAL TABLE IF NOT EXISTS words USING fts5(text, tokenize = 'unicode61 remove_diacritics 2');
CREATE TABLE IF NOT EXISTS session (chat TEXT NOT NULL, agent TEXT NOT NULL, brain TEXT NOT NULL, id TEXT NOT NULL, seen INTEGER NOT NULL, told TEXT NOT NULL, PRIMARY KEY (chat, agent)) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS file (id TEXT PRIMARY KEY, size INTEGER NOT NULL, at INTEGER NOT NULL, name TEXT, mime TEXT) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS file_owner (file TEXT PRIMARY KEY, member TEXT NOT NULL, chat TEXT NOT NULL) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS secret (id TEXT PRIMARY KEY, data TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS secret_data (id TEXT PRIMARY KEY, value TEXT NOT NULL) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS account (id TEXT PRIMARY KEY, data TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS account_data (id TEXT PRIMARY KEY, value TEXT NOT NULL) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS question (id TEXT PRIMARY KEY, data TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS ssh_server (id TEXT PRIMARY KEY, data TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS ssh_key (agent TEXT PRIMARY KEY, public TEXT NOT NULL, sealed TEXT NOT NULL, at INTEGER NOT NULL) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS skill (id TEXT PRIMARY KEY, data TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS skill_proposal (id TEXT PRIMARY KEY, data TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS push_sub (device TEXT PRIMARY KEY, data TEXT NOT NULL, sealed TEXT NOT NULL) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS push_mute (device TEXT NOT NULL, chat TEXT NOT NULL, PRIMARY KEY (device, chat)) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS item (kind TEXT NOT NULL, id TEXT NOT NULL, data TEXT NOT NULL, PRIMARY KEY (kind, id)) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS item_data (kind TEXT NOT NULL, id TEXT NOT NULL, value TEXT NOT NULL, PRIMARY KEY (kind, id)) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS audit (seq INTEGER PRIMARY KEY AUTOINCREMENT, id TEXT NOT NULL UNIQUE, at INTEGER NOT NULL, data TEXT NOT NULL);
CREATE INDEX IF NOT EXISTS audit_at ON audit (at DESC);
";

const VERSION: i64 = 9;

impl Store {
    pub fn open(path: &Path) -> Result<Store, String> {
        let db = Connection::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
        Store::with(db).map_err(|e| format!("{}: {e}", path.display()))
    }

    fn with(db: Connection) -> Result<Store, String> {
        let say = |e: rusqlite::Error| e.to_string();
        db.execute_batch(
            "PRAGMA journal_mode = WAL; PRAGMA synchronous = NORMAL; PRAGMA busy_timeout = 5000;",
        )
        .map_err(say)?;
        let version: i64 = db
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .map_err(say)?;
        if version > VERSION {
            return Err("this data was written by a newer Smidvi".into());
        }
        db.execute_batch(SCHEMA).map_err(say)?;
        if version < 2 {
            // An older Smidvi let its brains run like the server itself. Keep that safe
            // choice until the owner changes it, and never overwrite a stored choice.
            let owned: bool = db
                .query_row(
                    "SELECT EXISTS (SELECT 1 FROM setting WHERE key = 'owner')",
                    [],
                    |r| r.get(0),
                )
                .map_err(say)?;
            if owned {
                db.execute(
                    "INSERT INTO setting (key, value) VALUES ('rights_mode', 'full')\n                     ON CONFLICT (key) DO NOTHING",
                    [],
                )
                .map_err(say)?;
            }
        }
        if (1..5).contains(&version) {
            let has_name: bool = db
                .prepare("PRAGMA table_info(file)")
                .map_err(say)?
                .query_map([], |r| r.get::<_, String>(1))
                .map_err(say)?
                .filter_map(Result::ok)
                .any(|name| name == "name");
            if !has_name {
                db.execute_batch(
                    "ALTER TABLE file ADD COLUMN name TEXT; ALTER TABLE file ADD COLUMN mime TEXT;",
                )
                .map_err(say)?;
            }
        }
        db.execute_batch(&format!("PRAGMA user_version = {VERSION}"))
            .map_err(say)?;
        restore_looks(&db).map_err(say)?;
        Ok(Store { db: Mutex::new(db) })
    }

    fn db(&self) -> MutexGuard<'_, Connection> {
        self.db.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn put<T: Kept>(&self, one: &T) -> R<()> {
        put(&self.db(), one)
    }

    /// The start of a routine: its new times, its chat and its task are kept together or not
    /// at all. A crash halfway can neither skip a run nor do one twice.
    pub fn begin(&self, routine: &Routine, chat: Option<&Chat>, task: &Message) -> R<i64> {
        let mut db = self.db();
        let t = db.transaction()?;
        put(&t, routine)?;
        if let Some(chat) = chat {
            put(&t, chat)?;
        }
        let seq = add(&t, task)?.ok_or(rusqlite::Error::StatementChangedRows(0))?;
        t.commit()?;
        Ok(seq)
    }

    pub fn get<T: Kept>(&self, id: &str) -> R<Option<T>> {
        let sql = format!("SELECT data FROM {} WHERE id = ?1", T::TABLE);
        self.db().query_row(&sql, [id], |r| json(r, 0)).optional()
    }

    pub fn all<T: Kept>(&self) -> R<Vec<T>> {
        let db = self.db();
        let mut q = db.prepare(&format!("SELECT data FROM {} ORDER BY rowid", T::TABLE))?;
        q.query_map([], |r| json(r, 0))?.collect()
    }

    pub fn drop_one<T: Kept>(&self, id: &str) -> R<bool> {
        let db = self.db();
        if T::TABLE == Agent::TABLE {
            db.execute(
                "DELETE FROM item WHERE kind = 'agent_look' AND id = ?1",
                [id],
            )?;
        }
        Ok(db.execute(&format!("DELETE FROM {} WHERE id = ?1", T::TABLE), [id])? > 0)
    }

    /// True when at least one secret or account is stored encrypted.
    pub fn has_encrypted_data(&self) -> R<bool> {
        self.db().query_row(
            "SELECT EXISTS(SELECT 1 FROM secret_data) OR EXISTS(SELECT 1 FROM account_data) OR EXISTS(SELECT 1 FROM item_data) OR EXISTS(SELECT 1 FROM setting WHERE key IN ('sudo_password', 'gemini_live_key'))",
            [],
            |r| r.get(0),
        )
    }

    /// The keys that start with `from` and have this value.
    pub fn settings_with(&self, from: &str, value: &str) -> R<Vec<String>> {
        let db = self.db();
        let mut q = db.prepare(
            "SELECT key FROM setting WHERE substr(key, 1, length(?1)) = ?1 AND value = ?2",
        )?;
        q.query_map([from, value], |r| r.get(0))?.collect()
    }

    pub fn setting(&self, key: &str) -> R<Option<String>> {
        self.db()
            .query_row("SELECT value FROM setting WHERE key = ?1", [key], |r| {
                r.get(0)
            })
            .optional()
    }

    /// Makes someone the owner, unless there is one.
    pub fn claim(&self, name: &str, hash: &str) -> R<bool> {
        self.claim_with_rights(name, hash, None)
    }

    pub fn claim_with_rights(&self, name: &str, hash: &str, rights: Option<RightsMode>) -> R<bool> {
        let mut db = self.db();
        let t = db.transaction()?;
        let new = t.execute(
            "INSERT INTO setting VALUES ('owner', ?1) ON CONFLICT (key) DO NOTHING",
            [name],
        )? > 0;
        if new {
            t.execute("INSERT INTO setting VALUES ('password', ?1) ON CONFLICT (key) DO UPDATE SET value = ?1", [hash])?;
            if let Some(mode) = rights {
                t.execute("INSERT INTO setting VALUES ('rights_mode', ?1) ON CONFLICT (key) DO UPDATE SET value = ?1", [mode.as_str()])?;
            }
        }
        t.commit()?;
        Ok(new)
    }

    /// Gives an owner without a choice the default from the settings, or shielded.
    /// A real database from version 1 already got full rights in the migration above,
    /// and an owner who chose stays untouched.
    pub fn ensure_rights(&self, default: RightsMode) -> R<Option<String>> {
        let mut db = self.db();
        let t = db.transaction()?;
        let owned: bool = t.query_row(
            "SELECT EXISTS (SELECT 1 FROM setting WHERE key = 'owner')",
            [],
            |r| r.get(0),
        )?;
        if owned {
            t.execute(
                "INSERT INTO setting (key, value) VALUES ('rights_mode', ?1)
                 ON CONFLICT (key) DO NOTHING",
                [default.as_str()],
            )?;
        }
        let value = t
            .query_row(
                "SELECT value FROM setting WHERE key = 'rights_mode'",
                [],
                |r| r.get(0),
            )
            .optional()?;
        t.commit()?;
        Ok(value)
    }

    pub fn set(&self, key: &str, value: Option<&str>) -> R<()> {
        match value {
            Some(v) => self.db().execute(
                "INSERT INTO setting VALUES (?1, ?2) ON CONFLICT (key) DO UPDATE SET value = ?2",
                [key, v],
            ),
            None => self
                .db()
                .execute("DELETE FROM setting WHERE key = ?1", [key]),
        }
        .map(drop)
    }

    // SSH keys

    pub fn ssh_key(&self, agent: &str) -> R<Option<(String, String, Time)>> {
        self.db()
            .query_row(
                "SELECT public, sealed, at FROM ssh_key WHERE agent = ?1",
                [agent],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()
    }

    pub fn put_ssh_key(&self, agent: &str, public: &str, sealed: &str, at: Time) -> R<()> {
        self.db()
            .execute(
                "INSERT INTO ssh_key (agent, public, sealed, at) VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT (agent) DO UPDATE SET public = ?2, sealed = ?3, at = ?4",
                params![agent, public, sealed, at],
            )
            .map(drop)
    }

    pub fn drop_ssh_key(&self, agent: &str) -> R<bool> {
        Ok(self
            .db()
            .execute("DELETE FROM ssh_key WHERE agent = ?1", [agent])?
            > 0)
    }

    // Chats

    /// The chats with their last line and how many messages were not read yet.
    pub fn chats(&self) -> R<Vec<Chat>> {
        let mut list: Vec<Chat> = self.all()?;
        for c in &mut list {
            self.fill(c)?;
        }
        Ok(list)
    }

    pub fn chat(&self, id: &str) -> R<Option<Chat>> {
        let Some(mut c) = self.get::<Chat>(id)? else {
            return Ok(None);
        };
        self.fill(&mut c)?;
        Ok(Some(c))
    }

    fn fill(&self, c: &mut Chat) -> R<()> {
        let db = self.db();
        c.unread = db.query_row(
            "SELECT count(*) FROM message WHERE chat = ?1 AND author <> '\"owner\"' AND ready > (SELECT read FROM chat WHERE id = ?1)",
            [&c.id],
            |r| r.get(0),
        )?;
        // An answer that failed has no words: then the last line before it says more.
        let mut q = db.prepare_cached(
            "SELECT m.at, substr(w.text, 1, 400) FROM message m JOIN words w ON w.rowid = m.seq
             WHERE m.chat = ?1 ORDER BY m.seq DESC LIMIT 8",
        )?;
        let lines: Vec<(Time, String)> = q
            .query_map([&c.id], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<R<_>>()?;
        if let Some((at, _)) = lines.first() {
            c.at = *at;
        }
        c.last = lines
            .iter()
            .map(|(_, text)| plain(text, 120))
            .find(|line| !line.is_empty())
            .unwrap_or_default();
        Ok(())
    }

    pub fn read(&self, chat: &str) -> R<()> {
        self.db()
            .execute("UPDATE chat SET read = (SELECT COALESCE(MAX(ready), 0) FROM message WHERE chat = ?1) WHERE id = ?1", [chat])
            .map(drop)
    }

    pub fn drop_chat(&self, id: &str) -> R<()> {
        let mut db = self.db();
        let t = db.transaction()?;
        t.execute(
            "DELETE FROM words WHERE rowid IN (SELECT seq FROM message WHERE chat = ?1)",
            [id],
        )?;
        t.execute("DELETE FROM message WHERE chat = ?1", [id])?;
        t.execute("DELETE FROM session WHERE chat = ?1", [id])?;
        t.execute("DELETE FROM push_mute WHERE chat = ?1", [id])?;
        for what in ["pool_seat", "cost_at"] {
            let from = format!("{what}:{id}:");
            t.execute(
                "DELETE FROM setting WHERE substr(key, 1, length(?1)) = ?1",
                [from],
            )?;
        }
        t.execute("DELETE FROM chat WHERE id = ?1", [id])?;
        t.commit()
    }

    // Messages

    /// Adds a message, and gives its place in the chat. `None` when it is already there.
    pub fn add(&self, m: &Message) -> R<Option<i64>> {
        let mut db = self.db();
        let t = db.transaction()?;
        let seq = add(&t, m)?;
        t.commit()?;
        Ok(seq)
    }

    /// Writes the parts and state of a message that is there. One that is no longer
    /// `Working` gets its number in the order of finished messages.
    pub fn keep(&self, m: &Message) -> R<()> {
        let mut db = self.db();
        let t = db.transaction()?;
        let done = m.state != MessageState::Working;
        let there = t.execute(
            "UPDATE message SET state = ?2, parts = ?3,
             ready = COALESCE(ready, CASE WHEN ?4 THEN (SELECT COALESCE(MAX(ready), 0) + 1 FROM message) END) WHERE id = ?1",
            params![m.id, text(&m.state), text(&m.parts), done],
        )?;
        if there > 0 {
            t.execute(
                "UPDATE words SET text = ?2 WHERE rowid = ?1",
                params![m.seq, m.text()],
            )?;
        }
        t.commit()
    }

    pub fn page(&self, chat: &str, before: Option<i64>, most: usize) -> R<(Vec<Message>, bool)> {
        let db = self.db();
        let mut q = db.prepare_cached(
            "SELECT seq, id, chat, author, at, state, parts FROM message WHERE chat = ?1 AND seq < ?2 ORDER BY seq DESC LIMIT ?3",
        )?;
        let mut list: Vec<Message> = q
            .query_map(
                params![chat, before.unwrap_or(i64::MAX), most as i64 + 1],
                message,
            )?
            .collect::<R<_>>()?;
        let more = list.len() > most;
        list.truncate(most);
        list.reverse();
        Ok((list, more))
    }

    /// Finished messages that came after `seen`, and the number to pass the next time.
    pub fn fresh(&self, chat: &str, seen: i64, most: usize) -> R<(Vec<Message>, i64)> {
        self.fresh_until(chat, seen, i64::MAX, most)
    }

    /// Finished messages after `seen`, oldest first, for cursor-based paging.
    pub fn fresh_forward(&self, chat: &str, seen: i64, most: usize) -> R<(Vec<Message>, i64)> {
        let db = self.db();
        let mut q = db.prepare_cached(
            "SELECT seq, id, chat, author, at, state, parts, ready FROM message WHERE chat = ?1 AND ready > ?2 ORDER BY ready ASC LIMIT ?3",
        )?;
        let mut last = seen;
        let list: Vec<Message> = q
            .query_map(params![chat, seen, most as i64], |r| {
                last = last.max(r.get(7)?);
                message(r)
            })?
            .collect::<R<_>>()?;
        Ok((list, last))
    }

    /// The same, but without what came after `until`.
    pub fn fresh_until(
        &self,
        chat: &str,
        seen: i64,
        until: i64,
        most: usize,
    ) -> R<(Vec<Message>, i64)> {
        let db = self.db();
        let mut q = db.prepare_cached(
            "SELECT seq, id, chat, author, at, state, parts, ready FROM message WHERE chat = ?1 AND ready > ?2 AND ready <= ?4 ORDER BY ready DESC LIMIT ?3",
        )?;
        let mut last = seen;
        let mut list: Vec<Message> = q
            .query_map(params![chat, seen, most as i64, until], |r| {
                last = last.max(r.get(7)?);
                message(r)
            })?
            .collect::<R<_>>()?;
        list.reverse();
        Ok((list, last))
    }

    /// Messages that were being written when Smidvi stopped.
    pub fn unfinished(&self) -> R<Vec<Message>> {
        let db = self.db();
        let mut q = db.prepare(
            "SELECT seq, id, chat, author, at, state, parts FROM message WHERE ready IS NULL",
        )?;
        q.query_map([], message)?.collect()
    }

    /// Every message, newest first, for the file overview and file cleanup.
    pub fn all_messages(&self) -> R<Vec<Message>> {
        let db = self.db();
        let mut q = db.prepare(
            "SELECT seq, id, chat, author, at, state, parts FROM message ORDER BY seq DESC",
        )?;
        q.query_map([], message)?.collect()
    }

    /// Looks in all chats, or only in the ones that are given.
    pub fn search(&self, words: &str, chats: Option<&[String]>, most: usize) -> R<Vec<Found>> {
        // Every word in quotes: a search is never a query in the language of FTS5.
        let query: Vec<String> = words
            .split_whitespace()
            .take(12)
            .map(|w| format!("\"{}\"*", w.replace('"', "\"\"")))
            .collect();
        if query.is_empty() {
            return Ok(vec![]);
        }
        let db = self.db();
        let mut q = db.prepare_cached(
            "SELECT m.chat, m.id, m.author, m.at, snippet(words, 0, '', '', '…', 24) FROM words JOIN message m ON m.seq = words.rowid
             WHERE words MATCH ?1 AND (?2 IS NULL OR m.chat IN (SELECT value FROM json_each(?2))) ORDER BY m.seq DESC LIMIT ?3",
        )?;
        let chats = chats.map(text);
        q.query_map(params![query.join(" "), chats, most as i64], |r| {
            Ok(Found {
                chat: r.get(0)?,
                message: r.get(1)?,
                author: json(r, 2)?,
                at: r.get(3)?,
                text: plain(&r.get::<_, String>(4)?, 300),
            })
        })?
        .collect()
    }

    // Sessions

    pub fn session(&self, chat: &str, agent: &str) -> R<Session> {
        let found = self.db().query_row(
            "SELECT brain, id, seen, told FROM session WHERE chat = ?1 AND agent = ?2",
            [chat, agent],
            |r| {
                Ok(Session {
                    brain: r.get(0)?,
                    id: r.get(1)?,
                    seen: r.get(2)?,
                    told: r.get(3)?,
                })
            },
        );
        Ok(found.optional()?.unwrap_or_default())
    }

    pub fn set_session(&self, chat: &str, agent: &str, s: &Session) -> R<()> {
        self.db()
            .execute(
                "INSERT INTO session VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT (chat, agent) DO UPDATE SET brain = ?3, id = ?4, seen = ?5, told = ?6",
                params![chat, agent, s.brain, s.id, s.seen, s.told],
            )
            .map(drop)
    }

    /// Moves only the cursor on, so that a turn that runs meanwhile keeps its session.
    pub fn skip_to(&self, chat: &str, agent: &str, seen: i64) -> R<()> {
        self.db()
            .execute(
                "INSERT INTO session VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT (chat, agent) DO UPDATE SET seen = max(seen, ?5)",
                params![chat, agent, "", "", seen, ""],
            )
            .map(drop)
    }

    // Devices

    pub fn add_device(&self, hash: &str, id: &str, name: &str, now: Time) -> R<()> {
        self.db()
            .execute(
                "INSERT INTO device VALUES (?1, ?2, ?3, ?4, ?4)",
                params![hash, id, name, now],
            )
            .map(drop)
    }

    pub fn device(&self, hash: &str) -> R<Option<(String, Time)>> {
        self.db()
            .query_row("SELECT id, seen FROM device WHERE hash = ?1", [hash], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .optional()
    }

    pub fn touch_device(&self, hash: &str, now: Time) -> R<()> {
        self.db()
            .execute(
                "UPDATE device SET seen = ?2 WHERE hash = ?1",
                params![hash, now],
            )
            .map(drop)
    }

    pub fn devices(&self) -> R<Vec<smidvi_shared::Device>> {
        let db = self.db();
        let mut q = db.prepare("SELECT id, name, at, seen FROM device ORDER BY seen DESC")?;
        q.query_map([], |r| {
            Ok(smidvi_shared::Device {
                id: r.get(0)?,
                name: r.get(1)?,
                at: r.get(2)?,
                seen: r.get(3)?,
                this: false,
            })
        })?
        .collect()
    }

    pub fn drop_device(&self, id: &str) -> R<()> {
        let mut db = self.db();
        let t = db.transaction()?;
        t.execute("DELETE FROM push_sub WHERE device = ?1", [id])?;
        t.execute("DELETE FROM push_mute WHERE device = ?1", [id])?;
        t.execute("DELETE FROM device_member WHERE device = ?1", [id])?;
        t.execute("DELETE FROM device WHERE id = ?1", [id])?;
        t.commit()
    }

    pub fn set_device_member(&self, device: &str, member: &str) -> R<()> {
        self.db().execute(
            "INSERT INTO device_member (device, member) VALUES (?1, ?2)
             ON CONFLICT (device) DO UPDATE SET member = ?2",
            params![device, member],
        )?;
        Ok(())
    }

    pub fn device_member(&self, device: &str) -> R<Option<String>> {
        self.db()
            .query_row(
                "SELECT member FROM device_member WHERE device = ?1",
                [device],
                |r| r.get(0),
            )
            .optional()
    }

    /// Removes every device that belongs to one member. The caller closes their sockets.
    pub fn drop_member_devices(&self, member: &str) -> R<Vec<String>> {
        self.drop_member_devices_except(member, "")
    }

    /// Removes all devices of one member except the device that made the change.
    pub fn drop_member_devices_except(&self, member: &str, keep: &str) -> R<Vec<String>> {
        let ids: Vec<String> = {
            let db = self.db();
            let mut q =
                db.prepare("SELECT device FROM device_member WHERE member = ?1 AND device <> ?2")?;
            let rows = q.query_map(params![member, keep], |r| r.get(0))?;
            rows.collect::<R<_>>()?
        };
        for id in &ids {
            self.drop_device(id)?;
        }
        Ok(ids)
    }

    pub fn drop_old_devices(&self, before: Time) -> R<()> {
        let old: Vec<String> = {
            let db = self.db();
            let mut q = db.prepare("SELECT id FROM device WHERE seen < ?1")?;
            let rows = q.query_map([before], |r| r.get(0))?;
            rows.collect::<R<_>>()?
        };
        for id in old {
            self.drop_device(&id)?;
        }
        Ok(())
    }

    pub fn change_password(&self, id: &str, hash: &str) -> R<()> {
        let mut db = self.db();
        let t = db.transaction()?;
        t.execute(
            "UPDATE setting SET value = ?1 WHERE key = 'password'",
            [hash],
        )?;
        t.execute("DELETE FROM push_sub WHERE device <> ?1", [id])?;
        t.execute("DELETE FROM push_mute WHERE device <> ?1", [id])?;
        t.execute("DELETE FROM device_member WHERE device <> ?1", [id])?;
        t.execute("DELETE FROM device WHERE id <> ?1", [id])?;
        t.commit()
    }

    // Push subscriptions: the endpoint and keys are sealed in the vault, only the
    // device, language and switch are plain.

    pub fn push_get(&self, device: &str) -> R<Option<(String, String)>> {
        self.db()
            .query_row(
                "SELECT data, sealed FROM push_sub WHERE device = ?1",
                [device],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
    }

    pub fn push_put(&self, device: &str, data: &str, sealed: &str) -> R<()> {
        self.db()
            .execute(
                "INSERT INTO push_sub (device, data, sealed) VALUES (?1, ?2, ?3)
                 ON CONFLICT (device) DO UPDATE SET data = ?2, sealed = ?3",
                params![device, data, sealed],
            )
            .map(drop)
    }

    pub fn push_drop(&self, device: &str) -> R<()> {
        let mut db = self.db();
        let t = db.transaction()?;
        t.execute("DELETE FROM push_sub WHERE device = ?1", [device])?;
        t.execute("DELETE FROM push_mute WHERE device = ?1", [device])?;
        t.commit()
    }

    pub fn push_all(&self) -> R<Vec<(String, String, String)>> {
        let db = self.db();
        let mut q = db.prepare("SELECT device, data, sealed FROM push_sub")?;
        let rows = q.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
        rows.collect()
    }

    pub fn push_muted(&self, device: &str) -> R<Vec<String>> {
        let db = self.db();
        let mut q = db.prepare("SELECT chat FROM push_mute WHERE device = ?1 ORDER BY chat")?;
        let rows = q.query_map([device], |r| r.get(0))?;
        rows.collect()
    }

    pub fn push_mute(&self, device: &str, chat: &str, muted: bool) -> R<()> {
        if muted {
            self.db().execute(
                "INSERT OR IGNORE INTO push_mute (device, chat) VALUES (?1, ?2)",
                [device, chat],
            )?;
        } else {
            self.db().execute(
                "DELETE FROM push_mute WHERE device = ?1 AND chat = ?2",
                [device, chat],
            )?;
        }
        Ok(())
    }

    // Encrypted vault and account data

    fn vault_get(&self, table: &str, id: &str) -> R<Option<String>> {
        self.db()
            .query_row(
                &format!("SELECT value FROM {table} WHERE id = ?1"),
                [id],
                |r| r.get(0),
            )
            .optional()
    }

    fn vault_put(&self, table: &str, id: &str, value: &str) -> R<()> {
        self.db()
            .execute(
                &format!(
                    "INSERT INTO {table} (id, value) VALUES (?1, ?2)
                     ON CONFLICT (id) DO UPDATE SET value = ?2"
                ),
                [id, value],
            )
            .map(drop)
    }

    pub fn secret_data(&self, id: &str) -> R<Option<String>> {
        self.vault_get("secret_data", id)
    }

    #[cfg(test)]
    pub fn put_secret_data(&self, id: &str, value: &str) -> R<()> {
        self.vault_put("secret_data", id, value)
    }

    // Metadata includes grants. Never expose a previous value under a new grant.
    pub fn write_vault_item(&self, id: &str, pair: Option<(&str, &str)>) -> R<()> {
        let mut db = self.db();
        let t = db.transaction()?;
        if let Some((data, sealed)) = pair {
            t.execute(
                "INSERT INTO item(kind,id,data) VALUES ('vault_item',?1,?2)
              ON CONFLICT(kind,id) DO UPDATE SET data=excluded.data",
                params![id, data],
            )?;
            t.execute(
                "INSERT INTO item_data(kind,id,value) VALUES ('vault_item',?1,?2)
              ON CONFLICT(kind,id) DO UPDATE SET value=excluded.value",
                params![id, sealed],
            )?;
        } else {
            t.execute("DELETE FROM item WHERE kind='vault_item' AND id=?1", [id])?;
            t.execute(
                "DELETE FROM item_data WHERE kind='vault_item' AND id=?1",
                [id],
            )?;
        }
        t.execute("DELETE FROM secret WHERE id = ?1", [id])?;
        t.execute("DELETE FROM secret_data WHERE id = ?1", [id])?;
        t.commit()
    }

    // Generic stored documents for settings: roles, vault items, sites, profiles, invites, audit.

    pub fn item_put(&self, kind: &str, id: &str, data: &str) -> R<()> {
        self.db()
            .execute(
                "INSERT INTO item (kind, id, data) VALUES (?1, ?2, ?3)
                 ON CONFLICT (kind, id) DO UPDATE SET data = ?3",
                params![kind, id, data],
            )
            .map(drop)
    }

    pub fn item_get(&self, kind: &str, id: &str) -> R<Option<String>> {
        self.db()
            .query_row(
                "SELECT data FROM item WHERE kind = ?1 AND id = ?2",
                params![kind, id],
                |r| r.get(0),
            )
            .optional()
    }

    pub fn item_all(&self, kind: &str) -> R<Vec<String>> {
        let db = self.db();
        let mut q = db.prepare("SELECT data FROM item WHERE kind = ?1 ORDER BY id")?;
        q.query_map([kind], |r| r.get(0))?.collect()
    }

    pub fn item_drop(&self, kind: &str, id: &str) -> R<bool> {
        Ok(self.db().execute(
            "DELETE FROM item WHERE kind = ?1 AND id = ?2",
            params![kind, id],
        )? > 0)
    }

    pub fn item_data_put(&self, kind: &str, id: &str, value: &str) -> R<()> {
        self.db()
            .execute(
                "INSERT INTO item_data (kind, id, value) VALUES (?1, ?2, ?3)
                 ON CONFLICT (kind, id) DO UPDATE SET value = ?3",
                params![kind, id, value],
            )
            .map(drop)
    }

    pub fn item_data_drop(&self, kind: &str, id: &str) -> R<()> {
        self.db()
            .execute(
                "DELETE FROM item_data WHERE kind = ?1 AND id = ?2",
                params![kind, id],
            )
            .map(drop)
    }

    pub fn item_data_get(&self, kind: &str, id: &str) -> R<Option<String>> {
        self.db()
            .query_row(
                "SELECT value FROM item_data WHERE kind = ?1 AND id = ?2",
                params![kind, id],
                |r| r.get(0),
            )
            .optional()
    }

    pub fn audit_add(&self, entry: &AuditEntry) -> R<()> {
        self.db().execute(
            "INSERT INTO audit (id, at, data) VALUES (?1, ?2, ?3)",
            params![entry.id, entry.at, text(entry)],
        )?;
        Ok(())
    }

    pub fn audit_all(&self) -> R<Vec<AuditEntry>> {
        let db = self.db();
        let mut q = db.prepare("SELECT data FROM audit ORDER BY seq DESC")?;
        q.query_map([], |r| json(r, 0))?.collect()
    }

    pub fn audit_count(&self) -> R<u32> {
        self.db()
            .query_row("SELECT COUNT(*) FROM audit", [], |r| r.get::<_, i64>(0))
            .map(|n| n as u32)
    }

    /// Stores encrypted account data only when the generation still matches, and raises it.
    pub fn update_account_if_generation(
        &self,
        id: &str,
        generation: u64,
        value: &str,
        checked: Time,
    ) -> R<Option<Account>> {
        let mut db = self.db();
        let t = db.transaction()?;
        let kept: Option<String> = t
            .query_row("SELECT data FROM account WHERE id = ?1", [id], |r| r.get(0))
            .optional()?;
        let Some(kept) = kept else {
            return Ok(None);
        };
        let mut a: Account = serde_json::from_str(&kept)
            .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?;
        if a.generation != generation {
            return Ok(None);
        }
        a.generation = a.generation.saturating_add(1);
        a.checked = Some(checked);
        let data = serde_json::to_string(&a)
            .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?;
        t.execute(
            "INSERT INTO account_data (id, value) VALUES (?1, ?2)
             ON CONFLICT (id) DO UPDATE SET value = ?2",
            params![id, value],
        )?;
        t.execute(
            "UPDATE account SET data = ?2 WHERE id = ?1",
            params![id, data],
        )?;
        t.commit()?;
        Ok(Some(a))
    }

    /// Changes only the name, on the row as it is now, so nothing else can be lost.
    pub fn rename_account(&self, id: &str, name: &str) -> R<Option<Account>> {
        let mut db = self.db();
        let t = db.transaction()?;
        let kept: Option<String> = t
            .query_row("SELECT data FROM account WHERE id = ?1", [id], |r| r.get(0))
            .optional()?;
        let Some(kept) = kept else {
            return Ok(None);
        };
        let mut a: Account = serde_json::from_str(&kept)
            .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?;
        a.name = name.into();
        t.execute(
            "UPDATE account SET data = ?2 WHERE id = ?1",
            params![id, text(&a)],
        )?;
        t.commit()?;
        Ok(Some(a))
    }

    /// Replaces an account only if the exact row read by the caller is still current.
    /// This keeps a slow status check from restoring an account removed meanwhile.
    pub fn put_account_if_unchanged(&self, before: &Account, after: &Account) -> R<bool> {
        if before.id != after.id {
            return Ok(false);
        }
        let mut db = self.db();
        let t = db.transaction()?;
        let kept: Option<String> = t
            .query_row(
                "SELECT data FROM account WHERE id = ?1",
                [&before.id],
                |r| r.get(0),
            )
            .optional()?;
        let Some(kept) = kept else { return Ok(false) };
        // Compare the parsed row, not the stored text: a row written by an older
        // version can differ in field order or defaults and still be the same account.
        let Ok(current) = serde_json::from_str::<Account>(&kept) else {
            return Ok(false);
        };
        if text(&current) != text(before) {
            return Ok(false);
        }
        t.execute(
            "UPDATE account SET data = ?2 WHERE id = ?1",
            params![after.id, text(after)],
        )?;
        t.commit()?;
        Ok(true)
    }

    /// Updates the public progress of a login only while its pending generation exists.
    pub fn update_pending_account(&self, account: &Account) -> R<bool> {
        if account.status != AccountStatus::Pending {
            return Ok(false);
        }
        let mut db = self.db();
        let t = db.transaction()?;
        let kept: Option<String> = t
            .query_row(
                "SELECT data FROM account WHERE id = ?1",
                [&account.id],
                |r| r.get(0),
            )
            .optional()?;
        let Some(kept) = kept else { return Ok(false) };
        let current: Account = serde_json::from_str(&kept)
            .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?;
        if current.status != AccountStatus::Pending || current.generation != account.generation {
            return Ok(false);
        }
        t.execute(
            "UPDATE account SET data = ?2 WHERE id = ?1",
            params![account.id, text(account)],
        )?;
        t.commit()?;
        Ok(true)
    }

    /// Finishes a login and stores its encrypted credentials atomically, only if it is still pending.
    pub fn finish_pending_account(
        &self,
        account: &Account,
        expected_generation: u64,
        sealed: Option<&str>,
    ) -> R<bool> {
        if account.status == AccountStatus::Pending {
            return Ok(false);
        }
        let mut db = self.db();
        let t = db.transaction()?;
        let kept: Option<String> = t
            .query_row(
                "SELECT data FROM account WHERE id = ?1",
                [&account.id],
                |r| r.get(0),
            )
            .optional()?;
        let Some(kept) = kept else { return Ok(false) };
        let current: Account = serde_json::from_str(&kept)
            .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?;
        if current.status != AccountStatus::Pending || current.generation != expected_generation {
            return Ok(false);
        }
        if let Some(sealed) = sealed {
            t.execute(
                "INSERT INTO account_data (id, value) VALUES (?1, ?2)
                 ON CONFLICT (id) DO UPDATE SET value = ?2",
                params![account.id, sealed],
            )?;
        } else {
            t.execute("DELETE FROM account_data WHERE id = ?1", [&account.id])?;
        }
        t.execute(
            "UPDATE account SET data = ?2 WHERE id = ?1",
            params![account.id, text(account)],
        )?;
        t.commit()?;
        Ok(true)
    }

    /// Drops only the pending login generation, never a connected account that replaced it.
    pub fn drop_pending_account(&self, id: &str, generation: u64) -> R<bool> {
        let mut db = self.db();
        let t = db.transaction()?;
        let kept: Option<String> = t
            .query_row("SELECT data FROM account WHERE id = ?1", [id], |r| r.get(0))
            .optional()?;
        let Some(kept) = kept else { return Ok(false) };
        let current: Account = serde_json::from_str(&kept)
            .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?;
        if current.status != AccountStatus::Pending || current.generation != generation {
            return Ok(false);
        }
        t.execute("DELETE FROM account WHERE id = ?1", [id])?;
        t.execute("DELETE FROM account_data WHERE id = ?1", [id])?;
        t.commit()?;
        Ok(true)
    }

    pub fn account_data(&self, id: &str) -> R<Option<String>> {
        self.vault_get("account_data", id)
    }

    pub fn put_account_data(&self, id: &str, value: &str) -> R<()> {
        self.vault_put("account_data", id, value)
    }

    pub fn drop_account(&self, id: &str) -> R<()> {
        let mut db = self.db();
        let t = db.transaction()?;
        t.execute("DELETE FROM account WHERE id = ?1", [id])?;
        t.execute("DELETE FROM account_data WHERE id = ?1", [id])?;
        t.commit()
    }

    // Files

    pub fn add_file(&self, id: &str, size: u64, now: Time) -> R<()> {
        self.add_file_named(id, size, now, "", "")
    }

    pub fn add_file_named(&self, id: &str, size: u64, now: Time, name: &str, mime: &str) -> R<()> {
        self.add_file_named_owned(id, size, now, name, mime, None)
            .map(|_| ())
    }

    /// Returns false when the content already belongs to a different owner or chat.
    pub fn add_file_named_owned(
        &self,
        id: &str,
        size: u64,
        now: Time,
        name: &str,
        mime: &str,
        owner: Option<(&str, &str)>,
    ) -> R<bool> {
        let mut db = self.db();
        let t = db.transaction()?;
        let exists: bool = t.query_row(
            "SELECT EXISTS(SELECT 1 FROM file WHERE id = ?1)",
            [id],
            |r| r.get(0),
        )?;
        let existing: Option<(String, String)> = t
            .query_row(
                "SELECT member, chat FROM file_owner WHERE file = ?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        let same = match (owner, existing.as_ref()) {
            (None, None) => true,
            (Some((m, c)), Some((em, ec))) => m == em && c == ec,
            _ => false,
        };
        if exists && !same {
            return Ok(false);
        }
        t.execute(
            "INSERT INTO file (id, size, at, name, mime) VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT (id) DO UPDATE SET name = CASE WHEN file.name IS NULL OR file.name = '' THEN ?4 ELSE file.name END,
             mime = CASE WHEN file.mime IS NULL OR file.mime = '' THEN ?5 ELSE file.mime END",
            params![id, size as i64, now, name, mime],
        )?;
        if let Some((member, chat)) = owner {
            t.execute(
                "INSERT INTO file_owner (file, member, chat) VALUES (?1, ?2, ?3)
                 ON CONFLICT (file) DO UPDATE SET member = ?2, chat = ?3",
                params![id, member, chat],
            )?;
        }
        t.commit()?;
        Ok(true)
    }

    pub fn file_owner(&self, file: &str) -> R<Option<(String, String)>> {
        self.db()
            .query_row(
                "SELECT member, chat FROM file_owner WHERE file = ?1",
                [file],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
    }

    pub fn member_files(&self, member: &str) -> R<Vec<String>> {
        let db = self.db();
        let mut q = db.prepare("SELECT file FROM file_owner WHERE member = ?1")?;
        let rows = q.query_map([member], |r| r.get(0))?;
        rows.collect()
    }

    pub fn member_files_for_chat(&self, chat: &str) -> R<Vec<String>> {
        let db = self.db();
        let mut q = db.prepare("SELECT file FROM file_owner WHERE chat = ?1")?;
        let rows = q.query_map([chat], |r| r.get(0))?;
        rows.collect()
    }

    pub fn file(&self, id: &str) -> R<Option<u64>> {
        self.db()
            .query_row("SELECT size FROM file WHERE id = ?1", [id], |r| {
                r.get::<_, i64>(0)
            })
            .optional()
            .map(|s| s.map(|s| s as u64))
    }

    pub fn file_meta(&self, id: &str) -> R<Option<(u64, String, String)>> {
        self.db()
            .query_row(
                "SELECT size, COALESCE(name, ''), COALESCE(mime, '') FROM file WHERE id = ?1",
                [id],
                |r| Ok((r.get::<_, i64>(0)? as u64, r.get(1)?, r.get(2)?)),
            )
            .optional()
    }

    pub fn all_files(&self) -> R<Vec<FileRow>> {
        let db = self.db();
        let mut q = db.prepare(
            "SELECT id, size, at, COALESCE(name, ''), COALESCE(mime, '') FROM file ORDER BY at DESC",
        )?;
        q.query_map([], |r| {
            Ok((
                r.get(0)?,
                r.get::<_, i64>(1)? as u64,
                r.get(2)?,
                r.get(3)?,
                r.get(4)?,
            ))
        })?
        .collect()
    }

    /// Removes the index and all message references to a file.
    pub fn delete_file(&self, id: &str) -> R<Option<Vec<Message>>> {
        let mut db = self.db();
        let t = db.transaction()?;
        if t.execute("DELETE FROM file WHERE id = ?1", [id])? == 0 {
            return Ok(None);
        }
        t.execute("DELETE FROM file_owner WHERE file = ?1", [id])?;
        let mut changed = Vec::new();
        {
            let mut q = t.prepare(
                "SELECT seq, id, chat, author, at, state, parts FROM message ORDER BY seq",
            )?;
            let list: Vec<Message> = q.query_map([], message)?.collect::<R<_>>()?;
            drop(q);
            for mut m in list {
                let before = m.parts.len();
                m.parts
                    .retain(|p| !matches!(p, Part::File(f) if f.id == id));
                if m.parts.len() != before {
                    t.execute(
                        "UPDATE message SET parts = ?2 WHERE id = ?1",
                        params![m.id, text(&m.parts)],
                    )?;
                    changed.push(m);
                }
            }
        }
        t.commit()?;
        Ok(Some(changed))
    }
}

fn put<T: Kept>(db: &Connection, one: &T) -> R<()> {
    let sql = format!(
        "INSERT INTO {0} (id, data) VALUES (?1, ?2) ON CONFLICT (id) DO UPDATE SET data = ?2",
        T::TABLE
    );
    db.execute(&sql, params![one.id(), text(one)])?;
    if T::TABLE == Agent::TABLE {
        keep_looks(db, Some(one.id()))?;
    }
    Ok(())
}

/// Keeps a second copy of the figure and the hat. A server older than 0.6 drops those from an
/// agent that it saves, and leaves this copy alone.
fn keep_looks(db: &Connection, id: Option<&str>) -> R<()> {
    db.execute(
        "INSERT INTO item (kind, id, data)
         SELECT 'agent_look', id, json_object('figure', data ->> 'figure', 'hat', COALESCE(data ->> 'hat', 'none'))
         FROM agent WHERE data ->> 'figure' IS NOT NULL AND (?1 IS NULL OR id = ?1)
         ON CONFLICT (kind, id) DO UPDATE SET data = excluded.data",
        [id],
    )
    .map(drop)
}

/// Gives the figure and the hat back to agents that an older server saved. Something else
/// that was put on there takes the place of the hat.
fn restore_looks(db: &Connection) -> R<()> {
    db.execute(
        "UPDATE agent SET data = json_set(agent.data,
             '$.figure', look.data ->> 'figure',
             '$.hat', CASE WHEN COALESCE(agent.data ->> 'accessory', 'none') = 'none' THEN look.data ->> 'hat' ELSE 'none' END)
         FROM item AS look
         WHERE look.kind = 'agent_look' AND look.id = agent.id AND agent.data ->> 'figure' IS NULL",
        [],
    )?;
    keep_looks(db, None)
}

fn add(db: &Connection, m: &Message) -> R<Option<i64>> {
    let done = m.state != MessageState::Working;
    let added = db.execute(
        "INSERT INTO message (id, chat, author, at, state, parts, ready)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, CASE WHEN ?7 THEN (SELECT COALESCE(MAX(ready), 0) + 1 FROM message) END)
         ON CONFLICT (id) DO NOTHING",
        params![m.id, m.chat, text(&m.author), m.at, text(&m.state), text(&m.parts), done],
    )?;
    if added == 0 {
        return Ok(None);
    }
    let seq = db.last_insert_rowid();
    db.execute(
        "INSERT INTO words (rowid, text) VALUES (?1, ?2)",
        params![seq, m.text()],
    )?;
    Ok(Some(seq))
}

fn text<T: Serialize + ?Sized>(v: &T) -> String {
    serde_json::to_string(v).expect("shared types can be written")
}

fn json<T: DeserializeOwned>(r: &Row, at: usize) -> R<T> {
    let s: String = r.get(at)?;
    serde_json::from_str(&s).map_err(|e| {
        rusqlite::Error::FromSqlConversionFailure(at, rusqlite::types::Type::Text, Box::new(e))
    })
}

fn message(r: &Row) -> R<Message> {
    let parts: Vec<Part> = json(r, 6)?;
    let author: Author = json(r, 3)?;
    Ok(Message {
        seq: r.get(0)?,
        id: r.get(1)?,
        chat: r.get(2)?,
        author,
        at: r.get(4)?,
        state: json(r, 5)?,
        parts,
    })
}

fn chart_title(lines: &[&str]) -> Option<String> {
    for line in lines {
        if let Some((key, value)) = line.split_once(':')
            && matches!(key.trim().to_lowercase().as_str(), "title" | "titel")
        {
            let value = value.trim();
            if !value.is_empty() {
                return Some(value.chars().take(120).collect());
            }
        }
    }
    None
}

fn without_code_blocks(text: &str) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < lines.len() {
        let trimmed = lines[i].trim();
        if let Some(info) = trimmed.strip_prefix("```") {
            let chart = info
                .split_whitespace()
                .next()
                .is_some_and(|name| matches!(name.to_lowercase().as_str(), "chart" | "grafiek"));
            let mut body = Vec::new();
            i += 1;
            while i < lines.len() && !lines[i].trim().starts_with("```") {
                body.push(lines[i]);
                i += 1;
            }
            if i < lines.len() {
                i += 1;
            }
            if chart && let Some(title) = chart_title(&body) {
                out.push_str(&title);
                out.push(' ');
            }
            continue;
        }
        out.push_str(lines[i]);
        out.push('\n');
        i += 1;
    }
    out
}

/// One line of a text for a list, without the signs of Markdown.
fn plain(text: &str, most: usize) -> String {
    let text = without_code_blocks(text);
    let mut out = String::new();
    let mut rest = text.as_str();
    while let Some((before, after)) = rest.split_once('[') {
        out += before;
        // [name](address) becomes the name.
        match after
            .split_once("](")
            .and_then(|(name, a)| Some((name, a.split_once(')')?.1)))
        {
            Some((name, a)) if !name.contains(['[', '\n']) => {
                out += name;
                rest = a;
            }
            _ => {
                out.push('[');
                rest = after;
            }
        }
    }
    out += rest;
    out.replace(['`', '|'], " ")
        .replace("**", "")
        .split_whitespace()
        .filter(|w| !w.chars().all(|c| matches!(c, '#' | '-' | ':' | '>' | '*')))
        .collect::<Vec<_>>()
        .join(" ")
        .replace(" .", ".")
        .replace(" ,", ",")
        .chars()
        .take(most)
        .collect()
}

#[cfg(test)]
impl Store {
    pub fn empty() -> Store {
        Store::with(Connection::open_in_memory().unwrap()).unwrap()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn say(id: &str, author: Author, state: MessageState, words: &str) -> Message {
        Message {
            id: id.into(),
            chat: "c".into(),
            author,
            state,
            parts: vec![Part::Text(words.into())],
            ..Default::default()
        }
    }

    #[test]
    fn a_late_answer_is_still_seen() {
        let s = Store::empty();
        s.put(&Chat {
            id: "c".into(),
            ..Default::default()
        })
        .unwrap();
        s.add(&say("1", Author::Owner, MessageState::Done, "hello"))
            .unwrap();
        let mut slow = say("2", Author::Agent("a".into()), MessageState::Working, "");
        slow.seq = s.add(&slow).unwrap().unwrap();
        s.add(&say("3", Author::Owner, MessageState::Done, "and more"))
            .unwrap();
        let (list, seen) = s.fresh("c", 0, 99).unwrap();
        assert_eq!(
            list.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(),
            ["1", "3"]
        );
        assert_eq!(s.chat("c").unwrap().unwrap().unread, 0);
        assert_eq!(s.unfinished().unwrap().len(), 1);
        slow.state = MessageState::Done;
        slow.parts = vec![Part::Text("Dag Zoë".into())];
        s.keep(&slow).unwrap();
        assert_eq!(s.fresh("c", seen, 99).unwrap().0[0].id, "2");
        // What came later waits for the next turn.
        let (early, upto) = s.fresh_until("c", 0, seen, 99).unwrap();
        assert!(upto == seen && early.iter().all(|m| m.id != "2"));
        assert_eq!(s.chat("c").unwrap().unwrap().unread, 1);
        s.read("c").unwrap();
        assert_eq!(s.chat("c").unwrap().unwrap().unread, 0);
        assert_eq!(s.search("zoe", None, 9).unwrap()[0].message, "2");
        assert!(s.search("\" OR * NEAR(", None, 9).unwrap().is_empty());
    }

    #[test]
    fn a_second_try_adds_nothing() {
        let s = Store::empty();
        let m = say("1", Author::Owner, MessageState::Done, "x");
        assert!(s.add(&m).unwrap().is_some());
        assert!(s.add(&m).unwrap().is_none());
        for n in 2..=7 {
            s.add(&say(&n.to_string(), Author::Owner, MessageState::Done, "x"))
                .unwrap();
        }
        let (list, more) = s.page("c", None, 3).unwrap();
        assert_eq!((list.len(), more, list[2].id.as_str()), (3, true, "7"));
        let (list, more) = s.page("c", Some(list[0].seq), 9).unwrap();
        assert_eq!((list.len(), more), (4, false));
        s.drop_chat("c").unwrap();
        assert!(
            s.page("c", None, 9).unwrap().0.is_empty()
                && s.search("x", None, 9).unwrap().is_empty()
        );
    }

    #[test]
    fn file_delete_keeps_the_index_if_removing_message_parts_fails() {
        let s = Store::empty();
        s.add_file("file-hash", 12, 1).unwrap();
        let mut m = say("with-file", Author::Owner, MessageState::Done, "caption");
        m.parts = vec![Part::File(smidvi_shared::File {
            id: "file-hash".into(),
            name: "note.txt".into(),
            mime: "text/plain".into(),
            size: 12,
        })];
        s.add(&m).unwrap();
        s.db()
            .execute_batch(
                "CREATE TRIGGER fail_file_part_update BEFORE UPDATE OF parts ON message
             BEGIN SELECT RAISE(ABORT, 'blocked by test'); END;",
            )
            .unwrap();

        assert!(s.delete_file("file-hash").is_err());
        assert_eq!(s.file("file-hash").unwrap(), Some(12));
        assert!(matches!(
            s.all_messages().unwrap()[0].parts[0],
            Part::File(_)
        ));
    }

    #[test]
    fn file_delete_removes_index_and_message_reference_together() {
        let s = Store::empty();
        s.add_file("file-hash", 12, 1).unwrap();
        let mut m = say("with-file", Author::Owner, MessageState::Done, "caption");
        m.parts = vec![Part::File(smidvi_shared::File {
            id: "file-hash".into(),
            name: "note.txt".into(),
            mime: "text/plain".into(),
            size: 12,
        })];
        s.add(&m).unwrap();

        let changed = s.delete_file("file-hash").unwrap().unwrap();
        assert_eq!(changed.len(), 1);
        assert_eq!(s.file("file-hash").unwrap(), None);
        assert!(s.all_messages().unwrap()[0].parts.is_empty());
    }

    #[test]
    fn a_routine_starts_whole_or_not_at_all() {
        let s = Store::empty();
        let routine = Routine {
            id: "r".into(),
            ..Default::default()
        };
        let chat = Chat {
            id: "c".into(),
            ..Default::default()
        };
        let task = say("1", Author::Smidvi, MessageState::Done, "do it");
        assert!(s.begin(&routine, Some(&chat), &task).unwrap() > 0);
        let later = Routine {
            name: "later".into(),
            ..routine
        };
        assert!(s.begin(&later, None, &task).is_err());
        assert_eq!(s.get::<Routine>("r").unwrap().unwrap().name, "");
    }

    #[test]
    fn a_search_stays_in_the_chats_that_were_given() {
        let s = Store::empty();
        s.add(&say(
            "1",
            Author::Owner,
            MessageState::Done,
            "a **big** plan",
        ))
        .unwrap();
        let (own, other) = (["c".to_string()], ["d".to_string()]);
        assert_eq!(
            s.search("plan", Some(&own), 9).unwrap()[0].text,
            "a big plan"
        );
        assert!(s.search("plan", Some(&other), 9).unwrap().is_empty());
        assert!(s.search("plan", Some(&[]), 9).unwrap().is_empty());
    }

    #[test]
    fn an_old_database_gets_full_rights_and_keeps_its_data() {
        let dir = std::env::temp_dir().join(format!("smidvi-store-{}", crate::reply::random(6)));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("smidvi.db");
        {
            let db = Connection::open(&path).unwrap();
            db.execute_batch(
                "CREATE TABLE setting (key TEXT PRIMARY KEY, value TEXT NOT NULL) WITHOUT ROWID;\n                 CREATE TABLE agent (id TEXT PRIMARY KEY, data TEXT NOT NULL);\n                 INSERT INTO setting VALUES ('owner', 'Sam');\n                 INSERT INTO agent VALUES ('a', '{\"id\":\"a\",\"name\":\"Bob\"}');\n                 PRAGMA user_version = 1;",
            )
            .unwrap();
        }
        let s = Store::open(&path).unwrap();
        assert_eq!(s.setting("rights_mode").unwrap().as_deref(), Some("full"));
        assert_eq!(s.get::<Agent>("a").unwrap().unwrap().name, "Bob");
        assert_eq!(
            s.ensure_rights(RightsMode::Shielded).unwrap().as_deref(),
            Some("full")
        );
        s.set("rights_mode", Some("shielded")).unwrap();
        assert_eq!(
            s.ensure_rights(RightsMode::Shielded).unwrap().as_deref(),
            Some("shielded")
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_figure_and_hat_survive_an_older_server() {
        let dir = std::env::temp_dir().join(format!("smidvi-looks-{}", crate::reply::random(6)));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("smidvi.db");
        let old = |id: &str, accessory: &str| {
            // What 0.5.0 writes: it knows no figure and no hat.
            Connection::open(&path)
                .unwrap()
                .execute(
                    "UPDATE agent SET data = json_set(json_remove(data, '$.figure', '$.hat'), '$.accessory', ?2, '$.name', 'Later') WHERE id = ?1",
                    [id, accessory],
                )
                .unwrap();
        };
        let look = |s: &Store, id: &str| {
            let a = s.get::<Agent>(id).unwrap().unwrap();
            (a.name, a.figure, a.hat, a.accessory)
        };
        {
            let s = Store::open(&path).unwrap();
            for id in ["a", "b", "c"] {
                let data = format!(
                    r#"{{"id":"{id}","name":"Bob","brain":"x","figure":"cat","hat":"cowboy"}}"#
                );
                s.put(&serde_json::from_str::<Agent>(&data).unwrap())
                    .unwrap();
            }
            s.drop_one::<Agent>("c").unwrap();
            assert_eq!(s.item_all("agent_look").unwrap().len(), 2);
        }
        old("a", "none");
        old("b", "crown");
        let s = Store::open(&path).unwrap();
        use smidvi_shared::{Accessory, Figure, Hat};
        assert!(look(&s, "a") == ("Later".into(), Figure::Cat, Hat::Cowboy, Accessory::None));
        assert!(look(&s, "b") == ("Later".into(), Figure::Cat, Hat::None, Accessory::Crown));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_version_6_database_keeps_data_and_gets_items_and_audit() {
        let dir = std::env::temp_dir().join(format!("smidvi-store6-{}", crate::reply::random(6)));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("smidvi.db");
        {
            let db = Connection::open(&path).unwrap();
            db.execute_batch(
                r#"CREATE TABLE setting (key TEXT PRIMARY KEY, value TEXT NOT NULL) WITHOUT ROWID;
                 CREATE TABLE agent (id TEXT PRIMARY KEY, data TEXT NOT NULL);
                 CREATE TABLE chat (id TEXT PRIMARY KEY, data TEXT NOT NULL, read INTEGER NOT NULL DEFAULT 0);
                 CREATE TABLE memory (id TEXT PRIMARY KEY, data TEXT NOT NULL);
                 CREATE TABLE routine (id TEXT PRIMARY KEY, data TEXT NOT NULL);
                 CREATE TABLE message (seq INTEGER PRIMARY KEY AUTOINCREMENT, id TEXT NOT NULL UNIQUE, chat TEXT NOT NULL, author TEXT NOT NULL, at INTEGER NOT NULL, state TEXT NOT NULL, parts TEXT NOT NULL, ready INTEGER);
                 CREATE TABLE file (id TEXT PRIMARY KEY, size INTEGER NOT NULL, at INTEGER NOT NULL, name TEXT, mime TEXT) WITHOUT ROWID;
                 CREATE TABLE secret (id TEXT PRIMARY KEY, data TEXT NOT NULL);
                 CREATE TABLE secret_data (id TEXT PRIMARY KEY, value TEXT NOT NULL) WITHOUT ROWID;
                 INSERT INTO setting VALUES ('owner', 'Sam'), ('rights_mode', 'shielded');
                 INSERT INTO agent VALUES ('a', '{"id":"a","name":"Bob"}');
                 INSERT INTO memory VALUES ('m', '{"id":"m","text":"keep me"}');
                 INSERT INTO secret VALUES ('s', '{"id":"s","name":"OLD","agents":[],"at":1,"updated":2}');
                 INSERT INTO secret_data VALUES ('s', 'v1:sealed');
                 PRAGMA user_version = 6;"#,
            )
            .unwrap();
        }
        let s = Store::open(&path).unwrap();
        let v: i64 = s
            .db()
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(v, 9);
        assert_eq!(s.get::<Agent>("a").unwrap().unwrap().name, "Bob");
        assert_eq!(s.get::<Memory>("m").unwrap().unwrap().text, "keep me");
        assert_eq!(s.secret_data("s").unwrap().as_deref(), Some("v1:sealed"));
        s.item_put("role", "r", "{}").unwrap();
        assert_eq!(s.item_get("role", "r").unwrap().as_deref(), Some("{}"));
        s.write_vault_item("atomic", Some(("private", "old")))
            .unwrap();
        s.db().execute_batch("CREATE TEMP TRIGGER fail_second BEFORE UPDATE ON item_data BEGIN SELECT RAISE(ABORT,'simulated failure'); END;").unwrap();
        assert!(
            s.write_vault_item("atomic", Some(("shared", "new")))
                .is_err()
        );
        assert_eq!(
            s.item_get("vault_item", "atomic").unwrap().as_deref(),
            Some("private")
        );
        assert_eq!(
            s.item_data_get("vault_item", "atomic").unwrap().as_deref(),
            Some("old")
        );
        s.db().execute_batch("DROP TRIGGER fail_second").unwrap();
        s.item_data_put("vault_item", "i", "sealed").unwrap();
        assert_eq!(
            s.item_data_get("vault_item", "i").unwrap().as_deref(),
            Some("sealed")
        );
        let entry = AuditEntry {
            id: "e".into(),
            at: 5,
            actor: "owner".into(),
            action: "x".into(),
            target: "t".into(),
            before: "a".into(),
            after: "b".into(),
        };
        s.audit_add(&entry).unwrap();
        assert_eq!(s.audit_all().unwrap()[0].id, "e");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_version_5_database_keeps_data_and_gets_skills_and_push() {
        let dir = std::env::temp_dir().join(format!("smidvi-store-{}", crate::reply::random(6)));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("smidvi.db");
        {
            let db = Connection::open(&path).unwrap();
            db.execute_batch(
                r#"CREATE TABLE setting (key TEXT PRIMARY KEY, value TEXT NOT NULL) WITHOUT ROWID;
                 CREATE TABLE agent (id TEXT PRIMARY KEY, data TEXT NOT NULL);
                 CREATE TABLE chat (id TEXT PRIMARY KEY, data TEXT NOT NULL, read INTEGER NOT NULL DEFAULT 0);
                 CREATE TABLE memory (id TEXT PRIMARY KEY, data TEXT NOT NULL);
                 CREATE TABLE routine (id TEXT PRIMARY KEY, data TEXT NOT NULL);
                 CREATE TABLE message (seq INTEGER PRIMARY KEY AUTOINCREMENT, id TEXT NOT NULL UNIQUE, chat TEXT NOT NULL, author TEXT NOT NULL, at INTEGER NOT NULL, state TEXT NOT NULL, parts TEXT NOT NULL, ready INTEGER);
                 CREATE TABLE file (id TEXT PRIMARY KEY, size INTEGER NOT NULL, at INTEGER NOT NULL, name TEXT, mime TEXT) WITHOUT ROWID;
                 INSERT INTO setting VALUES ('owner', 'Sam'), ('rights_mode', 'shielded');
                 INSERT INTO agent VALUES ('a', '{"id":"a","name":"Bob"}');
                 INSERT INTO memory VALUES ('m', '{"id":"m","text":"keep me"}');
                 INSERT INTO file VALUES ('f', 12, 5, 'note.txt', 'text/plain');
                 PRAGMA user_version = 5;"#,
            )
            .unwrap();
        }
        let s = Store::open(&path).unwrap();
        assert_eq!(s.setting("owner").unwrap().as_deref(), Some("Sam"));
        assert_eq!(s.get::<Agent>("a").unwrap().unwrap().name, "Bob");
        assert_eq!(s.get::<Memory>("m").unwrap().unwrap().text, "keep me");
        assert_eq!(s.file("f").unwrap(), Some(12));
        let v: i64 = s
            .db()
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(v, 9);
        s.put(&Skill {
            id: "s".into(),
            name: "one".into(),
            description: "d".into(),
            body: "b".into(),
            on: true,
            ..Default::default()
        })
        .unwrap();
        assert_eq!(s.get::<Skill>("s").unwrap().unwrap().name, "one");
        s.push_put("dev", "{}", "sealed").unwrap();
        s.push_mute("dev", "c", true).unwrap();
        assert_eq!(s.push_muted("dev").unwrap(), vec!["c".to_string()]);
        s.drop_device("dev").unwrap();
        assert!(s.push_get("dev").unwrap().is_none());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn an_old_file_table_gets_name_and_mime_columns() {
        let dir = std::env::temp_dir().join(format!("smidvi-store-{}", crate::reply::random(6)));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("smidvi.db");
        {
            let db = Connection::open(&path).unwrap();
            db.execute_batch(
                "CREATE TABLE file (id TEXT PRIMARY KEY, size INTEGER NOT NULL, at INTEGER NOT NULL) WITHOUT ROWID;\n                 INSERT INTO file VALUES ('abc', 12, 5);\n                 PRAGMA user_version = 4;",
            )
            .unwrap();
        }
        let s = Store::open(&path).unwrap();
        assert_eq!(s.file("abc").unwrap(), Some(12));
        s.add_file_named("def", 20, 6, "notes.txt", "text/plain")
            .unwrap();
        let all = s.all_files().unwrap();
        assert_eq!(all.len(), 2);
        assert!(all.iter().any(|(id, _, _, name, mime)| id == "def"
            && name == "notes.txt"
            && mime == "text/plain"));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn only_the_first_owner_sets_the_initial_rights() {
        let s = Store::empty();
        assert!(
            s.claim_with_rights("Sam", "first", Some(RightsMode::Shielded))
                .unwrap()
        );
        assert!(
            !s.claim_with_rights("Other", "second", Some(RightsMode::Full))
                .unwrap()
        );
        assert_eq!(
            s.setting("rights_mode").unwrap().as_deref(),
            Some("shielded")
        );
    }

    #[test]
    fn a_new_database_without_a_choice_gets_the_given_default() {
        let s = Store::empty();
        assert!(s.ensure_rights(RightsMode::Shielded).unwrap().is_none());
        s.claim("Sam", "$argon2id$x").unwrap();
        assert_eq!(
            s.ensure_rights(RightsMode::Shielded).unwrap().as_deref(),
            Some("shielded")
        );
        s.set("rights_mode", None).unwrap();
        assert_eq!(
            s.ensure_rights(RightsMode::Full).unwrap().as_deref(),
            Some("full")
        );
    }

    #[test]
    fn a_chart_in_the_sidebar_uses_its_title() {
        let text = "```chart\ntype: bar\ntitle: Verkoop per kwartaal\nlabels: Q1, Q2\nseries: Web: 1, 2\n```\n";
        assert_eq!(plain(text, 80), "Verkoop per kwartaal");
        let text = "Kijk naar deze grafiek.\n\n```chart\ntype: pie\ntitel: Verdeling\nlabels: A, B\nseries: X: 1, 2\n```";
        assert_eq!(plain(text, 80), "Kijk naar deze grafiek. Verdeling");
    }

    #[test]
    fn a_line_for_the_list() {
        assert_eq!(
            plain(
                "## Kop\n\nMet **12%** door [de shop](https://a.b/c). `x`, [open\n- een\n| a | b |",
                120
            ),
            "Kop Met 12% door de shop. x, [open een a b"
        );
    }

    #[test]
    fn a_check_result_is_kept_for_an_old_row_but_not_after_a_refresh() {
        let s = Store::empty();
        let account = Account {
            id: "a".into(),
            name: "Claude".into(),
            generation: 3,
            ..Default::default()
        };
        // An older version wrote the same account with other spacing.
        let pretty = serde_json::to_string_pretty(&account).unwrap();
        s.db()
            .execute("INSERT INTO account(id, data) VALUES ('a', ?1)", [&pretty])
            .unwrap();
        let mut checked = account.clone();
        checked.note = "ok".into();
        assert!(s.put_account_if_unchanged(&account, &checked).unwrap());
        assert_eq!(s.get::<Account>("a").unwrap().unwrap().note, "ok");
        // A running agent refreshed the login meanwhile: the old result is dropped.
        let mut refreshed = checked.clone();
        refreshed.generation = 4;
        s.db()
            .execute(
                "UPDATE account SET data = ?1 WHERE id = 'a'",
                [&serde_json::to_string(&refreshed).unwrap()],
            )
            .unwrap();
        let mut late = checked.clone();
        late.note = "late".into();
        assert!(!s.put_account_if_unchanged(&checked, &late).unwrap());
        assert_eq!(s.get::<Account>("a").unwrap().unwrap().generation, 4);
    }
}
