//! The middle of Smidvi: what is going on right now, who hears about it, and everything
//! the app can ask for.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};

use smidvi_shared::*;
use tokio::sync::{Semaphore, mpsc, oneshot, watch};

use crate::accounts::LoginHandle;
use crate::config::Config;
use crate::reply::random;
use crate::run::{self, Worker};
use crate::store::Store;
use crate::vault::Vault;
use crate::{accounts, auth, boxes, clock, push, skills, ssh};

/// Shown when Smidvi cannot read or find the rights choice.
pub const RIGHTS_BAD: &str = "the rights of Smidvi are not set or cannot be read";

pub struct Hub {
    pub config: Config,
    pub store: Store,
    pub vault: Vault,
    pub logins: tokio::sync::Mutex<HashMap<String, LoginHandle>>,
    redact_values: Mutex<Vec<String>>,
    live: Mutex<Live>,
    /// Global and per-agent limits for running brains.
    pub limits: Arc<crate::limits::Limiter>,
    /// One place for each file that may come in at the same time.
    pub uploads: Semaphore,
    /// Only one probe at a time.
    pub probing: tokio::sync::Mutex<()>,
    /// A password change and session revocation must also cover in-flight logins.
    pub sessions: tokio::sync::RwLock<()>,
    /// The bundled skill library, read once when first needed.
    pub library: OnceLock<Result<skills::Library, String>>,
    /// The ready agents of the marketplace, read once when first needed.
    pub agent_library: OnceLock<Result<crate::agent_library::Agents, String>>,
    /// VAPID tokens and push rate limits in memory.
    pub push_runtime: Mutex<push::Runtime>,
}

/// What is only in memory. Changing it and telling the apps happen under one lock, so
/// every app hears everything in the same order.
#[derive(Default)]
pub struct Live {
    apps: HashMap<u64, App>,
    next_app: u64,
    /// Messages being written, further than the copy in the store.
    pub writing: HashMap<String, Message>,
    pub working: Vec<(String, String)>,
    pub waiting: Vec<(String, String)>,
    pub questions: HashMap<String, WaitingQuestion>,
    /// The code that may sign in one more device now.
    pub pairing: Option<auth::Waiting>,
    pub workers: HashMap<(String, String), Worker>,
    /// How often agents called each other in a room since the owner spoke.
    pub hops: HashMap<String, u32>,
    pub tokens: HashMap<String, (String, String)>,
    pub brains: HashMap<String, Brain>,
    /// People allowed to see each chat; empty means the owner.
    pub chat_people: HashMap<String, Vec<String>>,
    /// Agents in each chat, for live filtering of member access.
    pub chat_members: HashMap<String, Vec<String>>,
    pub question_chat: HashMap<String, String>,
    /// Last time a device called or opened a socket.
    pub last_active: HashMap<String, Time>,
    /// Limits and rest of each account.
    pub uses: HashMap<String, crate::pool::Use>,
    /// How many turns each account is busy with.
    pub seated: HashMap<String, Vec<(String, String)>>,
    /// The workflow run that is busy in a chat, and since when its step is.
    pub flows: HashMap<String, (String, Time)>,
}

pub struct WaitingQuestion {
    pub question: Question,
    /// Wakes the tool or brain that is waiting now; None after a restart.
    pub say: Option<oneshot::Sender<Option<String>>>,
}

struct App {
    device: String,
    member: Option<String>,
    member_role: String,
    /// The agents this member may use right now, kept current on every change.
    member_agents: Vec<String>,
    lines: mpsc::Sender<Arc<str>>,
    /// Stops the socket at once when access is revoked or the role changes.
    stop: watch::Sender<bool>,
    /// The chat this app shows and has visible, if any.
    viewing: Option<String>,
}

/// An app that is this many messages behind is let go. It connects again by itself.
const BEHIND_MOST: usize = 2048;
const PAGE: usize = 50;

impl Live {
    pub fn publish(&mut self, mut event: Event) {
        if let Event::Account(a) = &mut event {
            crate::pool::dress(&self.uses, a);
        }
        let (people, members): (Vec<String>, Vec<String>) = match &event {
            Event::Chat(c) => {
                self.chat_people.insert(c.id.clone(), c.people.clone());
                self.chat_members.insert(c.id.clone(), c.members.clone());
                (c.people.clone(), c.members.clone())
            }
            Event::ChatGone { id } => {
                let people = self.chat_people.remove(id).unwrap_or_default();
                let members = self.chat_members.remove(id).unwrap_or_default();
                (people, members)
            }
            Event::Message(m) => {
                let people = self.chat_people.get(&m.chat).cloned().unwrap_or_default();
                let members = self.chat_members.get(&m.chat).cloned().unwrap_or_default();
                (people, members)
            }
            Event::Part { chat, .. }
            | Event::More { chat, .. }
            | Event::Working { chat, .. }
            | Event::Waiting { chat, .. } => {
                let people = self.chat_people.get(chat).cloned().unwrap_or_default();
                let members = self.chat_members.get(chat).cloned().unwrap_or_default();
                (people, members)
            }
            Event::Question(q) => {
                self.question_chat.insert(q.id.clone(), q.chat.clone());
                let people = self.chat_people.get(&q.chat).cloned().unwrap_or_default();
                let members = self.chat_members.get(&q.chat).cloned().unwrap_or_default();
                (people, members)
            }
            Event::QuestionGone { id } => {
                let chat = self.question_chat.remove(id);
                let people = chat
                    .as_ref()
                    .and_then(|c| self.chat_people.get(c).cloned())
                    .unwrap_or_default();
                let members = chat
                    .and_then(|c| self.chat_members.get(&c).cloned())
                    .unwrap_or_default();
                (people, members)
            }
            _ => (Vec::new(), Vec::new()),
        };
        let line = line(&Said::Event(event));
        self.apps.retain(|_, app| {
            let visible = match &app.member {
                None => people.is_empty(),
                Some(m) => {
                    people.iter().any(|p| p == m)
                        && !members.is_empty()
                        && members
                            .iter()
                            .all(|a| app.member_agents.iter().any(|x| x == a))
                }
            };
            if !visible {
                return true;
            }
            if app.lines.try_send(line.clone()).is_err() {
                let _ = app.stop.send(true);
                return false;
            }
            true
        });
    }

    fn send(&mut self, app: u64, said: &Said) {
        let failed = self
            .apps
            .get(&app)
            .is_some_and(|a| a.lines.try_send(line(said)).is_err());
        if failed && let Some(a) = self.apps.remove(&app) {
            let _ = a.stop.send(true);
        }
    }

    /// Lets the apps of devices go that `gone` picks.
    pub fn close(&mut self, gone: impl Fn(&str) -> bool) {
        let mut closed = Vec::new();
        for (id, a) in &self.apps {
            if gone(&a.device) {
                let _ = a.stop.send(true);
                closed.push(*id);
            }
        }
        self.apps.retain(|id, _| !closed.contains(id));
    }
}

fn load_redactions(store: &Store, vault: &Vault) -> Vec<String> {
    let mut values = crate::vault_items::values(store, vault);
    if let Ok(Some(sealed)) = store.setting("sudo_password")
        && let Ok(bytes) = vault.open("sudo", &sealed)
        && let Ok(text) = String::from_utf8(bytes)
        && !text.is_empty()
    {
        values.push(text);
    }
    if let Ok(Some(sealed)) = store.setting("gemini_live_key")
        && let Ok(bytes) = vault.open("gemini_live", &sealed)
        && let Ok(text) = String::from_utf8(bytes)
        && !text.is_empty()
    {
        values.push(text);
    }
    values.extend(accounts::secret_values(store, vault));
    values.extend(crate::mail::secret_values(store, vault));
    values.sort_by_key(|v| std::cmp::Reverse(v.len()));
    values.dedup();
    values
}

fn line(said: &Said) -> Arc<str> {
    serde_json::to_string(said)
        .expect("shared types can be written")
        .into()
}

/// A problem with the store is ours, not that of the person. The log has the details.
pub fn db<T>(r: rusqlite::Result<T>) -> Result<T, Fault> {
    r.map_err(|e| {
        eprintln!("smidvi: store: {e}");
        Fault::Other("Smidvi could not read or write its data".into())
    })
}

impl Hub {
    pub fn new(config: Config, store: Store) -> Result<Hub, Fault> {
        let mut live = Live {
            uses: crate::pool::load(&store),
            ..Default::default()
        };
        for b in &config.brain {
            let kept = store
                .setting(&format!("brain:{}", b.id))
                .ok()
                .flatten()
                .and_then(|v| serde_json::from_str::<Brain>(&v).ok());
            let brain = Brain {
                id: b.id.clone(),
                name: b.name.clone(),
                ..kept.unwrap_or_default()
            };
            live.brains.insert(b.id.clone(), brain);
        }
        let vault = Vault::new(&config.data);
        let has_data = db(store.has_encrypted_data())?;
        vault.check(has_data)?;
        crate::vault_items::migrate_legacy(&store, &vault)?;
        crate::settings::ensure_defaults(&store)?;
        let redact_values = load_redactions(&store, &vault);
        let hub = Hub {
            config,
            store,
            vault,
            logins: Default::default(),
            redact_values: Mutex::new(redact_values),
            live: Mutex::new(live),
            limits: Arc::new(crate::limits::Limiter::new()),
            uploads: tokio::sync::Semaphore::new(crate::files::AT_ONCE),
            probing: Default::default(),
            sessions: Default::default(),
            library: OnceLock::new(),
            agent_library: OnceLock::new(),
            push_runtime: Mutex::new(push::Runtime::default()),
        };
        {
            let mut live = hub.live();
            for c in db(hub.store.chats())? {
                live.chat_people.insert(c.id.clone(), c.people.clone());
                live.chat_members.insert(c.id.clone(), c.members.clone());
            }
        }
        for question in db(hub.store.all::<Question>())? {
            hub.live()
                .question_chat
                .insert(question.id.clone(), question.chat.clone());
            hub.live().questions.insert(
                question.id.clone(),
                WaitingQuestion {
                    question,
                    say: None,
                },
            );
        }
        Ok(hub)
    }

    pub fn live(&self) -> MutexGuard<'_, Live> {
        self.live.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// All brains: the ones in smidvi.toml plus ACP agents saved in settings.
    /// The brains in use, with the options of the owner.
    pub fn brain_defs(&self) -> Vec<crate::config::Brain> {
        self.all_brains()
            .into_iter()
            .filter_map(|mut b| {
                let o = crate::pool::options(self, &b.id);
                crate::pool::apply(&o, &mut b);
                (!o.off).then_some(b)
            })
            .collect()
    }

    /// Also those that the owner switched off.
    pub fn all_brains(&self) -> Vec<crate::config::Brain> {
        let mut list = self.config.brain.clone();
        if let Ok(agents) = crate::settings::acp_agents(self) {
            for a in agents {
                if list.iter().any(|b| b.id == a.id) {
                    continue;
                }
                list.push(crate::config::Brain {
                    id: a.id,
                    name: a.name,
                    command: a.command,
                    args: a.args,
                    env: Default::default(),
                    env_file: None,
                    member_safe: false,
                    suggest: false,
                });
            }
        }
        list
    }

    pub fn find_brain(&self, id: &str) -> Option<crate::config::Brain> {
        self.brain_defs().into_iter().find(|b| b.id == id)
    }

    /// Loads all secret values into memory once, for removing them from messages.
    pub fn refresh_redactions(&self) {
        let values = load_redactions(&self.store, &self.vault);
        *self.redact_values.lock().unwrap_or_else(|e| e.into_inner()) = values;
    }

    #[cfg(test)]
    pub fn set_test_redactions(&self, values: Vec<String>) {
        *self.redact_values.lock().unwrap_or_else(|e| e.into_inner()) = values;
    }

    /// Removes complete secrets and holds back a possible beginning of one at the end.
    pub fn stream_redact(&self, raw: &str) -> (String, String) {
        let values = self.redact_values.lock().unwrap_or_else(|e| e.into_inner());
        let list: Vec<&str> = values
            .iter()
            .map(String::as_str)
            .filter(|v| v.chars().count() >= 3)
            .collect();
        let mut out = String::new();
        let mut from = 0usize;
        while from < raw.len() {
            let rest = &raw[from..];
            let mut hit: Option<(usize, usize)> = None;
            for v in &list {
                if let Some(at) = rest.find(*v)
                    && hit.is_none_or(|(best, len)| at < best || (at == best && v.len() > len))
                {
                    hit = Some((at, v.len()));
                }
            }
            let Some((at, len)) = hit else {
                break;
            };
            out.push_str(&rest[..at]);
            out.push_str("***");
            from += at + len;
        }
        let rest = &raw[from..];
        let mut hold = 0usize;
        for v in &list {
            let most = rest.len().min(v.len().saturating_sub(1));
            let mut k = most;
            while k > 0 {
                if rest.is_char_boundary(rest.len() - k)
                    && v.is_char_boundary(k)
                    && rest.ends_with(&v[..k])
                {
                    hold = hold.max(k);
                    break;
                }
                k -= 1;
            }
        }
        let cut = rest.len() - hold;
        out.push_str(&rest[..cut]);
        (out, rest[cut..].to_string())
    }

    /// Removes secrets from every part of a finished message once more.
    pub fn redact_parts(&self, parts: &mut [Part]) {
        for p in parts {
            match p {
                Part::Text(t) | Part::Thought(t) => *t = self.redact(t),
                Part::Tool(t) => {
                    t.input = self.redact(&t.input);
                    t.output = self.redact(&t.output);
                    t.title = self.redact(&t.title);
                }
                Part::Notice { text, .. } => *text = self.redact(text),
                _ => {}
            }
        }
    }

    /// Replaces every vault secret value in text with three stars.
    pub fn redact(&self, text: &str) -> String {
        let values = self.redact_values.lock().unwrap_or_else(|e| e.into_inner());
        let mut out = text.to_string();
        for value in values.iter().filter(|v| v.chars().count() >= 3) {
            if out.contains(value.as_str()) {
                out = out.replace(value.as_str(), "***");
            }
        }
        out
    }

    /// Stores a question, shows it, and waits for one answer in this process.
    pub async fn ask_question(
        self: &Arc<Self>,
        question: Question,
    ) -> Result<Option<String>, Fault> {
        if question.choices.is_empty() || question.choices.len() > 8 {
            return Err(Fault::Other("a question has 1 to 8 choices".into()));
        }
        db(self.store.put(&question))?;
        push::question_asked(self, &question);
        let (tx, rx) = oneshot::channel();
        {
            let mut live = self.live();
            live.publish(Event::Question(question.clone()));
            live.questions.insert(
                question.id.clone(),
                WaitingQuestion {
                    question,
                    say: Some(tx),
                },
            );
        }
        Ok(rx.await.ok().flatten())
    }

    /// Adds a question that an existing wait (such as an ACP prompt) listens to.
    pub fn register_question(
        self: &Arc<Self>,
        question: Question,
        say: Option<oneshot::Sender<Option<String>>>,
    ) -> Result<(), Fault> {
        db(self.store.put(&question))?;
        push::question_asked(self, &question);
        let mut live = self.live();
        live.publish(Event::Question(question.clone()));
        live.questions
            .insert(question.id.clone(), WaitingQuestion { question, say });
        Ok(())
    }

    fn answer_later(self: &Arc<Self>, question: &Question, chosen: Option<&str>, lang: &str) {
        let Some(chat) = db(self.store.get::<Chat>(&question.chat)).ok().flatten() else {
            return;
        };
        let text = match (lang, chosen) {
            ("de", Some(name)) => format!("Antwort auf die Frage „{}“: {name}", question.title),
            ("de", None) => format!("Die Frage „{}“ wurde abgebrochen.", question.title),
            ("fr", Some(name)) => format!("Réponse à la question « {} » : {name}", question.title),
            ("fr", None) => format!("La question « {} » a été annulée.", question.title),
            ("es", Some(name)) => format!("Respuesta a la pregunta «{}»: {name}", question.title),
            ("es", None) => format!("Se canceló la pregunta «{}».", question.title),
            ("nl", Some(name)) => format!("Antwoord op de vraag \"{}\": {name}", question.title),
            ("nl", None) => format!("De vraag \"{}\" is geannuleerd.", question.title),
            (_, Some(name)) => format!("Answer to the question \"{}\": {name}", question.title),
            (_, None) => format!("The question \"{}\" was cancelled.", question.title),
        };
        let note = Message {
            id: random(8),
            chat: chat.id.clone(),
            author: Author::Owner,
            at: clock::now(),
            parts: vec![Part::Text(text)],
            ..Default::default()
        };
        if let Err(e) = self.post(note) {
            eprintln!("smidvi: question answer: {e:?}");
            return;
        }
        if db(self.store.get::<Agent>(&question.agent))
            .ok()
            .flatten()
            .is_some()
        {
            run::wake(self, &chat.id, &question.agent);
        }
    }

    /// Returns an optional sudo password stored encrypted in the vault.
    pub fn sudo_password(&self) -> Result<Option<String>, Fault> {
        let Some(sealed) = db(self.store.setting("sudo_password"))? else {
            return Ok(None);
        };
        let bytes = self.vault.open("sudo", &sealed)?;
        String::from_utf8(bytes)
            .map(Some)
            .map_err(|_| Fault::Other("the sudo password in the vault is damaged".into()))
    }

    /// The rights choice of the whole Smidvi. Set at the first start, or by import from
    /// the config and then shielded. A failure gives an error; nothing starts on a guess.
    pub fn rights(&self) -> Result<RightsMode, Fault> {
        let stored = db(self.store.setting("rights_mode"))?
            .ok_or_else(|| Fault::Other(RIGHTS_BAD.into()))?;
        RightsMode::parse(&stored).ok_or_else(|| Fault::Other(RIGHTS_BAD.into()))
    }

    pub fn per_agent(&self) -> bool {
        matches!(self.store.setting("per_agent_rights"), Ok(Some(v)) if v == "1")
    }

    /// The rights that one agent works with. A shielded Smidvi has no exceptions.
    pub fn rights_of(&self, agent: &str) -> Result<RightsMode, Fault> {
        let all = self.rights()?;
        if all == RightsMode::Shielded || !self.per_agent() {
            return Ok(all);
        }
        let full = db(self.store.get::<Agent>(agent))?.is_some_and(|a| a.full);
        Ok(if full {
            RightsMode::Full
        } else {
            RightsMode::Shielded
        })
    }

    pub fn folder(&self, agent: &str) -> PathBuf {
        self.config.data.join("agents").join(agent)
    }

    pub fn file_path(&self, id: &str) -> PathBuf {
        self.config.data.join("files").join(id)
    }

    pub fn join(
        &self,
        device: String,
        member: Option<Member>,
    ) -> (u64, mpsc::Receiver<Arc<str>>, watch::Receiver<bool>) {
        let (member_id, member_role, member_agents) = match &member {
            Some(m) => (
                Some(m.id.clone()),
                m.role.clone(),
                self.member_effective_agents(m),
            ),
            None => (None, String::new(), Vec::new()),
        };
        let (lines, rx) = mpsc::channel(BEHIND_MOST);
        let (stop, stop_rx) = watch::channel(false);
        let mut live = self.live();
        live.next_app += 1;
        let id = live.next_app;
        live.last_active.insert(device.clone(), clock::now());
        live.apps.insert(
            id,
            App {
                device,
                member: member_id,
                member_role,
                member_agents,
                lines,
                stop,
                viewing: None,
            },
        );
        (id, rx, stop_rx)
    }

    /// Updates the in-memory people and agents when a chat changes.
    pub fn chat_cache_put(&self, chat: &Chat) {
        let mut live = self.live();
        live.chat_people
            .insert(chat.id.clone(), chat.people.clone());
        live.chat_members
            .insert(chat.id.clone(), chat.members.clone());
    }

    /// Agents a member may use now: granted by the owner and still allowed by roles.
    pub fn member_effective_agents(&self, member: &Member) -> Vec<String> {
        let agents = db(self.store.all::<Agent>()).unwrap_or_default();
        member
            .allowed_agents
            .iter()
            .filter(|id| {
                agents.iter().any(|a| &a.id == *id)
                    && crate::settings::agent_access(self, id).ok() != Some(RoleAccess::None)
            })
            .cloned()
            .collect()
    }

    /// Strict chat access for a member, including current agent roles.
    pub fn member_can_chat(&self, member: &Member, chat: &Chat) -> bool {
        if !crate::members::chat_accessible(Some(member), chat) {
            return false;
        }
        let allowed = self.member_effective_agents(member);
        !chat.members.is_empty() && chat.members.iter().all(|a| allowed.iter().any(|x| x == a))
    }

    /// Private workspace for one member and one agent, separate from the owner's folder.
    pub fn member_folder(&self, member: &str, agent: &str) -> PathBuf {
        self.config
            .data
            .join("members")
            .join(member)
            .join("agents")
            .join(agent)
    }

    /// Private home for one member and one agent in full mode.
    pub fn member_home(&self, member: &str, agent: &str) -> PathBuf {
        self.config
            .data
            .join("members")
            .join(member)
            .join("home")
            .join(agent)
    }

    /// Stable box id for a member chat, separate from the owner's box of that agent.
    pub fn member_box_key(&self, member: &str, agent: &str) -> String {
        let digest = crate::reply::sha(format!("{member}:{agent}").as_bytes());
        format!("mb-{}", &digest[..24])
    }

    /// A member chat must not run with the owner's workspace or a provider shell in full rights.
    /// `trusted` is true when the owner ticked full rights for this member and this agent.
    pub fn member_chat_safe(&self, agent: &Agent, trusted: bool) -> Result<(), Fault> {
        let rights = self.rights_of(&agent.id)?;
        if rights == RightsMode::Shielded {
            return Ok(());
        }
        if trusted && self.per_agent() && agent.full {
            return Ok(());
        }
        if self.per_agent() {
            return Err(Fault::Other(
                "this agent has full rights. Tick full rights for this member too, or turn full rights off for the agent".into(),
            ));
        }
        let brain = self.find_brain(&agent.brain).ok_or(Fault::NoBrain)?;
        if !brain.member_safe {
            return Err(Fault::Other(
                "member chats are blocked for this agent: full rights let the provider use its own shell and read the owner's files. Use shielded rights or mark the brain member_safe in smidvi.toml only when it has no shell or filesystem access.".into(),
            ));
        }
        if agent.sudo_mode != SudoMode::Never {
            return Err(Fault::Other(
                "member chats are blocked for this agent: switch off sudo for it first".into(),
            ));
        }
        if agent.local_login {
            return Err(Fault::Other(
                "member chats are blocked for this agent: local login cannot be shared with a member"
                    .into(),
            ));
        }
        Ok(())
    }

    pub fn member_chat_safe_for(&self, chat: &str) -> Result<(), Fault> {
        let chat = db(self.store.chat(chat))?.ok_or(Fault::Gone)?;
        for id in &chat.members {
            if let Some(agent) = db(self.store.get::<Agent>(id))? {
                let trusted = chat
                    .people
                    .first()
                    .is_some_and(|m| crate::members::trusted(self, m, &agent.id));
                self.member_chat_safe(&agent, trusted)?;
            }
        }
        Ok(())
    }

    /// Stops turns and filters live events right away after grants, roles or members change.
    pub fn refresh_member_access(&self) {
        let chats = db(self.store.chats()).unwrap_or_default();
        let members = crate::members::active_members(self).unwrap_or_default();
        let effective: HashMap<String, (String, Vec<String>)> = members
            .iter()
            .map(|m| {
                (
                    m.id.clone(),
                    (m.role.clone(), self.member_effective_agents(m)),
                )
            })
            .collect();
        let mut stops = Vec::new();
        for chat in &chats {
            if chat.people.is_empty() {
                continue;
            }
            let accessible = chat.people.iter().any(|p| {
                let Some((_, allowed)) = effective.get(p) else {
                    return false;
                };
                !chat.members.is_empty()
                    && chat.members.iter().all(|a| allowed.iter().any(|x| x == a))
            });
            if !accessible {
                stops.push(chat.id.clone());
            }
        }
        // Block and close live member sending under the same lock before stopping turns.
        let mut closed = Vec::new();
        {
            let mut live = self.live();
            for (id, app) in live.apps.iter_mut() {
                let Some(mid) = app.member.clone() else {
                    continue;
                };
                let next = effective.get(&mid);
                let new_agents = next.map(|(_, a)| a.clone()).unwrap_or_default();
                let new_role = next.map(|(r, _)| r.clone()).unwrap_or_default();
                let lost = next.is_none()
                    || app.member_role != new_role
                    || app
                        .member_agents
                        .iter()
                        .any(|a| !new_agents.iter().any(|x| x == a));
                app.member_agents = new_agents;
                app.member_role = new_role;
                if lost {
                    let _ = app.stop.send(true);
                    closed.push(*id);
                } else if let Some(view) = app.viewing.clone() {
                    let ok = chats.iter().find(|c| c.id == view).is_some_and(|c| {
                        c.people.contains(&mid)
                            && !c.members.is_empty()
                            && c.members.iter().all(|a| app.member_agents.contains(a))
                    });
                    if !ok {
                        app.viewing = None;
                    }
                }
            }
            live.apps.retain(|id, _| !closed.contains(id));
        }
        for id in stops {
            self.stop(&id, None);
        }
    }

    // Update an open composer without disconnecting the member or losing a draft.
    pub fn attachment_change(&self, agent: &Agent, member: &Member) {
        let off = crate::members::effective(agent, Some(member)).no_files;
        let msg: Arc<str> = serde_json::json!({"event":{"agent":agent.for_member(off)}})
            .to_string()
            .into();
        let mut live = self.live();
        live.apps.retain(|_, app| {
            if app.member.as_ref() == Some(&member.id)
                && app.member_agents.contains(&agent.id)
                && app.lines.try_send(msg.clone()).is_err()
            {
                let _ = app.stop.send(true);
                return false;
            }
            true
        });
    }

    pub fn member_for_device(&self, device: &str) -> Result<Option<Member>, Fault> {
        crate::members::for_device(self, device)
    }

    pub fn chat_accessible_device(&self, device: &str, chat: &str) -> bool {
        let Ok(member) = crate::members::for_device(self, device) else {
            return false;
        };
        self.store
            .chat(chat)
            .ok()
            .flatten()
            .is_some_and(|c| match member {
                Some(m) => self.member_can_chat(&m, &c),
                None => crate::members::chat_accessible(None, &c),
            })
    }

    pub fn mark_active(&self, device: &str) {
        self.live()
            .last_active
            .insert(device.to_string(), clock::now());
    }

    /// True when this device has no chat visibly open and was not active recently.
    pub fn device_is_away(&self, device: &str, after_seconds: u32) -> bool {
        let live = self.live();
        if live
            .apps
            .values()
            .any(|a| a.device == device && a.viewing.is_some())
        {
            return false;
        }
        let recent = live
            .last_active
            .get(device)
            .is_some_and(|at| clock::now() - *at < i64::from(after_seconds) * 1000);
        !recent
    }

    pub fn leave(&self, app: u64) {
        self.live().apps.remove(&app);
    }

    /// True when this device has the chat visible in an open app right now.
    pub fn visible(&self, device: &str, chat: &str) -> bool {
        self.live()
            .apps
            .values()
            .any(|a| a.device == device && a.viewing.as_deref() == Some(chat))
    }

    #[cfg(test)]
    pub fn test_open_app(&self, device: &str) -> u64 {
        let (lines, rx) = mpsc::channel(1);
        Box::leak(Box::new(rx));
        let mut live = self.live();
        live.next_app += 1;
        let id = live.next_app;
        live.apps.insert(
            id,
            App {
                device: device.into(),
                member: None,
                member_role: String::new(),
                member_agents: Vec::new(),
                lines,
                stop: watch::channel(false).0,
                viewing: None,
            },
        );
        id
    }

    #[cfg(test)]
    pub fn test_viewing(&self, app: u64, chat: Option<&str>) {
        if let Some(a) = self.live().apps.get_mut(&app) {
            a.viewing = chat.map(String::from);
        }
    }

    #[cfg(test)]
    pub fn test_close_app(&self, app: u64) {
        self.leave(app);
    }

    /// Does what the app asks, and answers it over the same line as the events.
    pub async fn handle(self: &Arc<Self>, app: u64, device: &str, mut call: Call, raw: &str) {
        if !self.live().apps.contains_key(&app) {
            return;
        }
        let id = call.id;
        self.mark_active(device);
        let member = match crate::members::for_device(self, device) {
            Ok(m) => m,
            Err(why) => {
                self.live().send(app, &Said::Refused { id, why });
                return;
            }
        };
        // A client from before delegation omits both fields when editing a profile.
        // Explicit null and [] are meaningful: they unlink and clear respectively.
        if member.is_none()
            && let Ask::SaveAgent(agent) = &mut call.ask
            && !agent.id.is_empty()
        {
            let Ok(body) = serde_json::from_str::<serde_json::Value>(raw) else {
                self.live().send(
                    app,
                    &Said::Refused {
                        id,
                        why: Fault::Other("invalid agent update".into()),
                    },
                );
                return;
            };
            let fields = &body["ask"]["save_agent"];
            let keep_parent = fields.get("parent").is_none();
            let keep_backups = fields.get("fallbacks").is_none();
            let keep_glow = fields.get("glow").is_none();
            let keep_accessory = fields.get("accessory").is_none();
            let keep_figure = fields.get("figure").is_none();
            let keep_hat = fields.get("hat").is_none();
            let keep_persona = fields.get("persona").is_none();
            let keep_grow = fields
                .get("persona")
                .is_some_and(|p| p.get("grow").is_none());
            let keep_full = fields.get("full").is_none();
            if keep_parent
                || keep_backups
                || keep_glow
                || keep_accessory
                || keep_figure
                || keep_hat
                || keep_persona
                || keep_grow
                || keep_full
            {
                let previous =
                    db(self.store.get::<Agent>(&agent.id)).and_then(|v| v.ok_or(Fault::Gone));
                match previous {
                    Ok(old) => {
                        if keep_parent {
                            agent.parent = old.parent;
                        }
                        if keep_backups {
                            agent.fallbacks = old.fallbacks;
                        }
                        if keep_persona {
                            agent.persona = old.persona.clone();
                        } else if keep_grow {
                            agent.persona.grow = old.persona.grow;
                        }
                        if keep_full {
                            agent.full = old.full;
                        }
                        if keep_glow {
                            agent.glow = old.glow;
                        }
                        if keep_accessory {
                            agent.accessory = old.accessory;
                        }
                        if keep_figure {
                            agent.figure = old.figure;
                        }
                        // An app that knows no hats but picks something else takes it off.
                        if keep_hat && (keep_accessory || agent.accessory == old.accessory) {
                            agent.hat = old.hat;
                        }
                    }
                    Err(why) => {
                        self.live().send(app, &Said::Refused { id, why });
                        return;
                    }
                }
            }
        }
        // A page of messages is read under the lock. Otherwise an event could slip in
        // between reading it and sending it.
        match call.ask {
            Ask::Viewing { chat } => {
                let allowed = match &chat {
                    None => true,
                    Some(c) => self
                        .store
                        .chat(c)
                        .ok()
                        .flatten()
                        .is_some_and(|ch| match &member {
                            Some(m) => self.member_can_chat(m, &ch),
                            None => crate::members::chat_accessible(None, &ch),
                        }),
                };
                let set = if allowed {
                    chat.filter(|c| !c.is_empty())
                } else {
                    None
                };
                {
                    let mut live = self.live();
                    if let Some(app) = live.apps.get_mut(&app) {
                        app.viewing = set;
                    }
                    live.send(
                        app,
                        &Said::Answer {
                            id,
                            answer: Answer::Done,
                        },
                    );
                }
            }
            Ask::Messages { chat, before } => {
                if self.require_chat(member.as_ref(), &chat).is_err() {
                    self.live().send(
                        app,
                        &Said::Refused {
                            id,
                            why: Fault::Gone,
                        },
                    );
                    return;
                }
                let mut live = self.live();
                let said = match db(self.store.page(&chat, before, PAGE)) {
                    Ok((mut list, more)) => {
                        for m in &mut list {
                            if let Some(newer) = live.writing.get(&m.id) {
                                m.parts = newer.parts.clone();
                            }
                        }
                        Said::Answer {
                            id,
                            answer: Answer::Messages { list, more },
                        }
                    }
                    Err(why) => Said::Refused { id, why },
                };
                live.send(app, &said);
            }
            ask => {
                let said = match self.answer(device, ask).await {
                    Ok(mut answer) => {
                        let live = self.live();
                        match &mut answer {
                            Answer::Account(a) => crate::pool::dress(&live.uses, a),
                            Answer::Accounts(list) => list
                                .iter_mut()
                                .for_each(|a| crate::pool::dress(&live.uses, a)),
                            _ => {}
                        }
                        drop(live);
                        Said::Answer { id, answer }
                    }
                    Err(why) => Said::Refused { id, why },
                };
                self.live().send(app, &said);
            }
        }
    }

    fn require_chat(&self, member: Option<&Member>, chat: &str) -> Result<(), Fault> {
        let chat = db(self.store.chat(chat))?.ok_or(Fault::Gone)?;
        let ok = match member {
            Some(m) => self.member_can_chat(m, &chat),
            None => crate::members::chat_accessible(None, &chat),
        };
        if ok { Ok(()) } else { Err(Fault::Gone) }
    }

    fn question_chat(&self, question: &str) -> Option<String> {
        let live = self.live();
        if let Some(w) = live.questions.get(question) {
            return Some(w.question.chat.clone());
        }
        live.question_chat.get(question).cloned()
    }

    fn check_ask(&self, member: Option<&Member>, ask: &Ask) -> Result<(), Fault> {
        if let Some(m) = member {
            match ask {
                Ask::Start
                | Ask::Messages { .. }
                | Ask::Send { .. }
                | Ask::Read { .. }
                | Ask::Stop { .. }
                | Ask::Reassign { .. }
                | Ask::Decide { .. }
                | Ask::Viewing { .. }
                | Ask::PushState
                | Ask::PushSubscribe { .. }
                | Ask::PushUnsubscribe
                | Ask::SetPushEnabled { .. }
                | Ask::SetNotifyText { .. }
                | Ask::TestPush
                | Ask::MuteChat { .. }
                | Ask::Password { .. } => {}
                _ => return Err(Fault::Other("not allowed for this member".into())),
            }
            if m.role == "viewer"
                && matches!(
                    ask,
                    Ask::Send { .. } | Ask::Stop { .. } | Ask::Reassign { .. } | Ask::Decide { .. }
                )
            {
                return Err(Fault::Other("not allowed for this member".into()));
            }
            // The answer-text switch is a server-wide setting, not a member preference.
            if matches!(ask, Ask::SetNotifyText { .. }) {
                return Err(Fault::Other("not allowed for this member".into()));
            }
            match ask {
                Ask::Send { chat, files, .. } => {
                    self.require_chat(Some(m), chat)?;
                    if m.role == "member" {
                        self.member_chat_safe_for(chat)?;
                    }
                    for f in files {
                        let owner = db(self.store.file_owner(&f.id))?;
                        if owner != Some((m.id.clone(), chat.clone())) {
                            return Err(Fault::Gone);
                        }
                    }
                }
                Ask::Read { chat } | Ask::Stop { chat } => self.require_chat(Some(m), chat)?,
                Ask::Reassign { chat, to, .. } => {
                    self.require_chat(Some(m), chat)?;
                    if !m.allowed_agents.iter().any(|a| a == to) {
                        return Err(Fault::Other("not allowed for this member".into()));
                    }
                    let target = db(self.store.get::<Agent>(to))?.ok_or(Fault::Gone)?;
                    if crate::settings::agent_access(self, to)? == RoleAccess::None {
                        return Err(Fault::Other("no access for this agent".into()));
                    }
                    self.member_chat_safe(&target, m.full_agents.iter().any(|a| a == to))?;
                }
                Ask::MuteChat { chat, .. } => self.require_chat(Some(m), chat)?,
                Ask::Decide { question, .. } => {
                    let chat = self.question_chat(question).ok_or(Fault::Gone)?;
                    self.require_chat(Some(m), &chat)?;
                }
                _ => {}
            }
            return Ok(());
        }
        match ask {
            Ask::Send { chat, files, .. } => {
                self.require_chat(None, chat)?;
                for f in files {
                    if db(self.store.file_owner(&f.id))?.is_some() {
                        return Err(Fault::Gone);
                    }
                }
            }
            Ask::Read { chat } => self.require_chat(None, chat)?,
            Ask::Stop { chat } => {
                if db(self.store.chat(chat))?.is_some() {
                    self.require_chat(None, chat)?;
                }
            }
            Ask::Reassign { chat, to, .. } => {
                self.require_chat(None, chat)?;
                if crate::settings::agent_access(self, to)? == RoleAccess::None {
                    return Err(Fault::Other("no access for this agent".into()));
                }
            }
            Ask::MuteChat { chat, .. } => self.require_chat(None, chat)?,
            Ask::Decide { question, .. } => {
                if let Some(chat) = self.question_chat(question) {
                    self.require_chat(None, &chat)?;
                }
            }
            Ask::SaveChat(c) if !c.id.is_empty() => {
                self.require_chat(None, &c.id)?;
            }
            Ask::DeleteChat { id } => self.require_chat(None, id)?,
            _ => {}
        }
        Ok(())
    }

    async fn answer(self: &Arc<Self>, device: &str, ask: Ask) -> Result<Answer, Fault> {
        let member = crate::members::for_device(self, device)?;
        self.check_ask(member.as_ref(), &ask)?;
        match ask {
            Ask::Messages { .. } => unreachable!("done in handle"),
            Ask::Start => {
                return Ok(Answer::Start(Box::new(self.start_for(member.as_ref())?)));
            }
            Ask::Send {
                id,
                chat,
                text,
                files,
            } => self.send(id, &chat, text, files)?,
            Ask::Stop { chat } => self.stop(&chat, None),
            Ask::Reassign { chat, from, to } => {
                return Ok(Answer::Chat(self.reassign(
                    member.as_ref(),
                    &chat,
                    &from,
                    &to,
                )?));
            }
            Ask::Read { chat } => {
                db(self.store.read(&chat))?;
                self.tell_chat(&chat)?;
            }
            Ask::Decide {
                question,
                choice,
                lang,
            } => {
                let (waiting, chosen_name) = {
                    let mut live = self.live();
                    let known = live.questions.get(&question).ok_or(Fault::Gone)?;
                    if choice
                        .as_ref()
                        .is_some_and(|c| !known.question.choices.iter().any(|k| &k.id == c))
                    {
                        return Err(Fault::Gone);
                    }
                    let chosen_name = choice.as_ref().and_then(|c| {
                        known
                            .question
                            .choices
                            .iter()
                            .find(|k| &k.id == c)
                            .map(|k| k.name.clone())
                    });
                    let waiting = live.questions.remove(&question).ok_or(Fault::Gone)?;
                    live.publish(Event::QuestionGone {
                        id: question.clone(),
                    });
                    (waiting, chosen_name)
                };
                db(self.store.drop_one::<Question>(&question))?;
                let mut answered = false;
                if let Some(say) = waiting.say
                    && say.send(choice).is_ok()
                {
                    answered = true;
                }
                if !answered {
                    self.answer_later(&waiting.question, chosen_name.as_deref(), &lang);
                }
            }
            Ask::SaveAgent(a) => return Ok(Answer::Agent(self.save_agent(a).await?)),
            Ask::DeleteAgent { id } => {
                self.delete_agent(&id).await?;
                if let Err(e) = boxes::remove(&self.config, &id).await
                    && !e.contains("not available")
                {
                    eprintln!("smidvi: boxes: delete {id}: {e}");
                }
            }
            Ask::SaveChat(c) => return Ok(Answer::Chat(self.save_chat(c)?)),
            Ask::DeleteChat { id } => {
                let chat = db(self.store.chat(&id))?.ok_or(Fault::Gone)?;
                if chat.kind == ChatKind::Direct {
                    return Err(Fault::Gone);
                }
                self.delete_chat(&id)?;
            }
            Ask::Brain {
                id,
                options,
                account,
            } => {
                let mut brain = run::probe(self, &id, &options, account.as_deref()).await?;
                crate::pool::trim_models(&crate::pool::options(self, &brain.id), &mut brain);
                return Ok(Answer::Brain(brain));
            }
            Ask::Memories => return Ok(Answer::Memories(db(self.store.all())?)),
            Ask::SaveMemory(mut m) => {
                m.text = trimmed(&m.text, 4000)?;
                let limit = crate::settings::memory_settings(self)?.memories_per_agent as usize;
                let was_new = m.id.is_empty();
                if m.id.is_empty() {
                    let all = db(self.store.all::<Memory>())?;
                    let count = all
                        .iter()
                        .filter(|x| match (&x.agent, &m.agent) {
                            (None, _) | (_, None) => true,
                            (Some(a), Some(b)) => a == b,
                        })
                        .count();
                    if count >= limit {
                        return Err(Fault::Other(format!(
                            "the memory limit of {limit} has been reached"
                        )));
                    }
                    (m.id, m.at) = (random(8), clock::now());
                } else if db(self.store.get::<Memory>(&m.id))?.is_none() {
                    return Err(Fault::Gone);
                }
                db(self.store.put(&m))?;
                crate::settings::audit(
                    self,
                    if was_new {
                        "memory.create"
                    } else {
                        "memory.save"
                    },
                    m.agent.as_deref().unwrap_or("global"),
                    if was_new { "new" } else { "edited" },
                    &format!("{} characters", m.text.chars().count()),
                )?;
            }
            Ask::DeleteMemory { id } => {
                let old: Option<Memory> = db(self.store.get(&id))?;
                let gone = db(self.store.drop_one::<Memory>(&id))?;
                if gone && let Some(m) = old {
                    crate::settings::audit(
                        self,
                        "memory.delete",
                        m.agent.as_deref().unwrap_or("global"),
                        &format!("{} characters", m.text.chars().count()),
                        "deleted",
                    )?;
                }
            }
            Ask::SaveRoutine(r) => return Ok(Answer::Routine(self.save_routine(r)?)),
            Ask::DeleteRoutine { id } => self.delete_routine(&id)?,
            Ask::RenewHook { id } => self.renew_hook(&id)?,
            Ask::RunRoutine { id } => {
                let r = db(self.store.get::<Routine>(&id))?.ok_or(Fault::Gone)?;
                self.run_routine(r, None)?;
            }
            Ask::SaveProviderOptions(o) => {
                crate::pool::save_options(self, o)?;
                // A change of the models or a switch has to show everywhere.
                let start = self.start_for(None)?;
                let mut live = self.live();
                for b in start.brains {
                    live.publish(Event::Brain(b));
                }
                drop(live);
                return Ok(Answer::Settings(Box::new(crate::settings::settings_view(
                    self, device,
                )?)));
            }
            Ask::AccountLimits { id } => {
                let account: Account = db(self.store.get(&id))?.ok_or(Fault::Gone)?;
                run::limits(self, &account).await?;
                return Ok(Answer::Account(account));
            }
            Ask::WakeAccount { id } => {
                crate::pool::wake(self, &id)?;
                let account: Account = db(self.store.get(&id))?.ok_or(Fault::Gone)?;
                return Ok(Answer::Account(account));
            }
            Ask::PoolAgents { provider } => crate::pool::use_everywhere(self, &provider).await?,
            Ask::Workflows => return Ok(Answer::Workflows(crate::workflows::view(self)?)),
            Ask::SaveWorkflow(w) => {
                return Ok(Answer::Workflow(crate::workflows::save(self, w)?));
            }
            Ask::DeleteWorkflow { id } => crate::workflows::delete(self, &id)?,
            Ask::RunWorkflow { id, input } => {
                return Ok(Answer::WorkflowRun(crate::workflows::start(
                    self, &id, &input,
                )?));
            }
            Ask::ContinueWorkflow { run, go } => {
                return Ok(Answer::WorkflowRun(crate::workflows::proceed(
                    self, &run, go,
                )?));
            }
            Ask::MailAccounts => {
                return Ok(Answer::MailAccounts(crate::mail::accounts(self)?));
            }
            Ask::SaveMailAccount { account, password } => {
                return Ok(Answer::MailAccounts(
                    crate::mail::save(self, account, &password).await?,
                ));
            }
            Ask::DeleteMailAccount { id, confirm } => {
                crate::mail::delete(self, &id, confirm)?;
                return Ok(Answer::MailAccounts(crate::mail::accounts(self)?));
            }
            Ask::Mail {
                account,
                query,
                before,
            } => {
                return Ok(Answer::Mail(
                    crate::mail::list(self, &account, &query, before).await?,
                ));
            }
            Ask::MailMessage { account, uid } => {
                return Ok(Answer::MailMessage(
                    crate::mail::read(self, &account, uid).await?,
                ));
            }
            Ask::MarkMail {
                account,
                uid,
                action,
            } => crate::mail::mark(self, &account, uid, action).await?,
            Ask::SendMail(draft) => crate::mail::send(self, draft).await?,
            Ask::MailToAgent {
                account,
                uid,
                agent,
                task,
            } => {
                return Ok(Answer::Chat(
                    crate::mail::to_agent(self, &account, uid, &agent, &task).await?,
                ));
            }
            Ask::Search { text } => {
                let owner_chats: Vec<String> = db(self.store.chats())?
                    .into_iter()
                    .filter(|c| crate::members::chat_accessible(None, c))
                    .map(|c| c.id)
                    .collect();
                return Ok(Answer::Found(db(self.store.search(
                    &text,
                    Some(&owner_chats),
                    60,
                ))?));
            }
            Ask::Devices => {
                let mut list = db(self.store.devices())?;
                list.iter_mut().for_each(|d| d.this = d.id == device);
                return Ok(Answer::Devices(list));
            }
            Ask::Pair => {
                let _guard = self.sessions.read().await;
                if !db(self.store.devices())?.iter().any(|d| d.id == device) {
                    return Err(Fault::Gone);
                }
                let pairing = auth::pair_code(self);
                crate::settings::audit(self, "device.pair", "new pairing code", "none", "issued")?;
                return Ok(Answer::Pairing(pairing));
            }
            Ask::DropDevice { id } => {
                let name = db(self.store.devices())?
                    .into_iter()
                    .find(|d| d.id == id)
                    .map(|d| d.name)
                    .unwrap_or_else(|| id.clone());
                let _guard = self.sessions.write().await;
                db(self.store.drop_device(&id))?;
                let mut live = self.live();
                live.pairing = None;
                live.close(|d| d == id);
                drop(live);
                crate::settings::audit(self, "device.remove", &name, "device", "removed")?;
            }
            Ask::Accounts => {
                let mut list = db(self.store.all::<Account>())?;
                list.sort_by(|a, b| {
                    (a.service.as_str(), &a.name, a.at).cmp(&(b.service.as_str(), &b.name, b.at))
                });
                return Ok(Answer::Accounts(list));
            }
            Ask::StartAccountLogin { service, name } => {
                let account = accounts::start_login(self, service, &name).await?;
                crate::settings::audit(
                    self,
                    "account.login_start",
                    &account.name,
                    "new",
                    &format!("{:?}", account.service),
                )?;
                return Ok(Answer::Account(account));
            }
            Ask::AccountKey {
                service,
                name,
                key,
                base_url,
                model,
                models,
                provider,
            } => {
                let account = accounts::add_key(
                    self, service, &name, &key, &base_url, &model, &models, &provider,
                )
                .await?;
                crate::settings::audit(
                    self,
                    "account.key_add",
                    &account.name,
                    "new key account",
                    &format!("{:?}", account.service),
                )?;
                return Ok(Answer::Account(account));
            }
            Ask::UpdateAccountKey {
                id,
                key,
                base_url,
                model,
                models,
                provider,
            } => {
                let account =
                    accounts::update_key(self, &id, &key, &base_url, &model, &models, &provider)
                        .await?;
                crate::settings::audit(
                    self,
                    "account.key_update",
                    &account.name,
                    "updated key account",
                    &format!("{:?}", account.service),
                )?;
                return Ok(Answer::Account(account));
            }
            Ask::AccountModels {
                service,
                base_url,
                key,
                account_id,
            } => {
                let list =
                    accounts::fetch_models(self, service, &base_url, &key, account_id.as_deref())
                        .await?;
                return Ok(Answer::AccountModels(list));
            }
            Ask::RetryAccount { id } => {
                let account = accounts::retry(self, &id).await?;
                crate::settings::audit(
                    self,
                    "account.retry",
                    &account.name,
                    "retry",
                    &format!("{:?}", account.status),
                )?;
                return Ok(Answer::Account(account));
            }
            Ask::AccountCode { id, code } => {
                accounts::send_code(self, &id, &code).await?;
            }
            Ask::CancelAccount { id } => {
                let old: Option<Account> = db(self.store.get(&id))?;
                accounts::cancel(self, &id).await?;
                if let Some(a) = old {
                    crate::settings::audit(
                        self,
                        "account.cancel",
                        &a.name,
                        "pending",
                        "cancelled",
                    )?;
                }
            }
            Ask::DeleteAccount { id } => {
                let old: Option<Account> = db(self.store.get(&id))?;
                accounts::delete(self, &id).await?;
                if let Some(a) = old {
                    crate::settings::audit(
                        self,
                        "account.delete",
                        &a.name,
                        &format!("{:?}", a.service),
                        "deleted",
                    )?;
                }
            }
            Ask::CheckAccount { id } => {
                let account = accounts::check(self, &id).await?;
                crate::settings::audit(
                    self,
                    "account.check",
                    &account.name,
                    "check",
                    &format!("{:?}", account.status),
                )?;
                return Ok(Answer::Account(account));
            }
            Ask::RenameAccount { id, name } => {
                let old: Option<Account> = db(self.store.get(&id))?;
                let account = accounts::rename(self, &id, &name)?;
                crate::settings::audit(
                    self,
                    "account.rename",
                    &account.name,
                    old.as_ref().map(|a| a.name.as_str()).unwrap_or("account"),
                    &account.name,
                )?;
                return Ok(Answer::Account(account));
            }
            Ask::SetSudoPassword { password } => {
                let password = password.trim_end();
                if password.is_empty() || password.len() > 1024 {
                    return Err(Fault::Empty);
                }
                let sealed = self.vault.seal("sudo", password.as_bytes())?;
                db(self.store.set("sudo_password", Some(&sealed)))?;
                self.refresh_redactions();
                crate::settings::audit(self, "vault.sudo", "sudo password", "none/set", "set")?;
            }
            Ask::Files => {
                return Ok(Answer::Files(crate::files::list(self)?));
            }
            Ask::DeleteFile { id } => {
                if db(self.store.file_owner(&id))?.is_some() {
                    return Err(Fault::Gone);
                }
                let info = db(self.store.all_files())?.into_iter().find(|f| f.0 == id);
                let changed = crate::files::delete(self, &id)?;
                if let Some((_, size, _, name, _)) = info {
                    crate::settings::audit(
                        self,
                        "file.delete",
                        if name.is_empty() { &id } else { &name },
                        &format!("{size} bytes"),
                        "deleted",
                    )?;
                }
                self.live().publish(Event::FileGone { id: id.clone() });
                for m in changed {
                    self.live().publish(Event::Message(m));
                }
            }
            Ask::SshServers => {
                let mut list = db(self.store.all::<SshServer>())?;
                list.sort_by(|a, b| {
                    (a.name.to_lowercase(), a.at).cmp(&(b.name.to_lowercase(), b.at))
                });
                return Ok(Answer::SshServers(list));
            }
            Ask::SaveSshServer(s) => {
                let server = ssh::save_server(self, s).await?;
                crate::settings::audit(
                    self,
                    "ssh.save",
                    &server.name,
                    "ssh server",
                    &format!("{}@{}:{}", server.user, server.host, server.port),
                )?;
                return Ok(Answer::SshServer(server));
            }
            Ask::DeleteSshServer { id } => {
                let old: Option<SshServer> = db(self.store.get(&id))?;
                ssh::delete_server(self, &id).await?;
                if let Some(server) = old {
                    crate::settings::audit(
                        self,
                        "ssh.delete",
                        &server.name,
                        &server.host,
                        "deleted",
                    )?;
                }
            }
            Ask::SshHostKey { host, port } => {
                return Ok(Answer::SshHostKey(ssh::scan_host_key(&host, port).await?));
            }
            Ask::SshAgentKey { agent } => {
                let (key, _) = ssh::agent_key(self, &agent).await?;
                return Ok(Answer::SshAgentKey(key));
            }
            Ask::SshTest { id, agent } => {
                return Ok(Answer::SshTest(ssh::test_server(self, &id, &agent).await?));
            }
            Ask::Secrets => return Ok(Answer::Secrets(crate::vault_items::legacy_list(self)?)),
            Ask::SaveSecret {
                id,
                name,
                value,
                agents,
            } => {
                let s = crate::vault_items::save_legacy(self, device, id, name, value, agents)?;
                self.live().publish(Event::Secret(s));
            }
            Ask::DeleteSecret { id } => {
                crate::vault_items::delete(self, &id, true)?;
                self.live().publish(Event::SecretGone { id });
            }
            Ask::Skills => return Ok(Answer::Skills(skills::list(self)?)),
            Ask::Skill { id } => {
                let skill: Skill = db(self.store.get(&id))?.ok_or(Fault::Gone)?;
                return Ok(Answer::Skill(skill));
            }
            Ask::SaveSkill(skill) => {
                let new = skill.id.is_empty();
                let saved = skills::save(self, skill)?;
                crate::settings::audit(
                    self,
                    if new { "skill.create" } else { "skill.save" },
                    &saved.name,
                    if new { "new" } else { "edited" },
                    &format!("on {}; {} agents", saved.on, saved.agents.len()),
                )?;
                return Ok(Answer::Skill(saved));
            }
            Ask::DeleteSkill { id } => {
                let old: Option<Skill> = db(self.store.get(&id))?;
                skills::delete(self, &id)?;
                if let Some(s) = old {
                    crate::settings::audit(self, "skill.delete", &s.name, &s.name, "deleted")?;
                }
            }
            Ask::SkillLibrary { query, source } => {
                return Ok(Answer::Library(skills::library_search(
                    self, &query, source,
                )));
            }
            Ask::AgentLibrary => {
                return Ok(Answer::AgentLibrary(crate::agent_library::offers(self)?));
            }
            Ask::AddLibraryAgent { id, brain } => {
                let agent = crate::agent_library::add(self, &id, &brain).await?;
                crate::settings::audit(
                    self,
                    "agent.library",
                    &agent.name,
                    "new",
                    &format!("{id}; agent {}", agent.id),
                )?;
                return Ok(Answer::Agent(agent));
            }
            Ask::SkillLibraryPreview { index } => {
                // This can wait for GitHub, so it may not hold up the rest of Smidvi.
                let hub = self.clone();
                let preview =
                    tokio::task::spawn_blocking(move || skills::library_preview(&hub, index))
                        .await
                        .map_err(|_| Fault::Other("the skill could not be read".into()))?
                        .map_err(Fault::Other)?;
                return Ok(Answer::SkillPreview(preview));
            }
            Ask::KeepProposal { id, accept } => {
                let old: Option<SkillProposal> = db(self.store.get(&id))?;
                skills::keep_proposal(self, &id, accept)?;
                if let Some(p) = old {
                    crate::settings::audit(
                        self,
                        "skill.proposal",
                        &p.name,
                        "waiting",
                        if accept { "accepted" } else { "refused" },
                    )?;
                }
            }
            Ask::PushState => return Ok(Answer::PushState(push::state(self, device))),
            Ask::PushSubscribe {
                endpoint,
                p256dh,
                auth,
                lang,
            } => {
                return Ok(Answer::PushState(push::subscribe(
                    self, device, &endpoint, &p256dh, &auth, &lang,
                )?));
            }
            Ask::PushUnsubscribe => {
                return Ok(Answer::PushState(push::unsubscribe(self, device)?));
            }
            Ask::SetPushEnabled { on } => {
                return Ok(Answer::PushState(push::set_enabled(self, device, on)?));
            }
            Ask::SetNotifyText { on } => {
                return Ok(Answer::PushState(push::set_notify_text(self, device, on)?));
            }
            Ask::TestPush => {
                return Ok(Answer::PushResult(push::test(self, device).await?));
            }
            Ask::MuteChat { chat, muted } => {
                return Ok(Answer::PushState(push::mute_chat(
                    self, device, &chat, muted,
                )?));
            }
            Ask::Viewing { .. } => unreachable!("handled in handle"),
            Ask::Settings => {
                return Ok(Answer::Settings(Box::new(crate::settings::settings_view(
                    self, device,
                )?)));
            }
            Ask::SaveProfile(edit) => {
                return Ok(Answer::Settings(Box::new(crate::settings::save_profile(
                    self, device, edit,
                )?)));
            }
            Ask::SaveMenu(menu) => crate::settings::save_menu(self, menu)?,
            Ask::SavePreferences(prefs) => {
                return Ok(Answer::Settings(Box::new(
                    crate::settings::save_preferences(self, device, prefs)?,
                )));
            }
            Ask::SaveShortcuts { shortcuts } => {
                return Ok(Answer::Settings(Box::new(crate::settings::save_shortcuts(
                    self, device, shortcuts,
                )?)));
            }
            Ask::SaveNotificationPrefs(prefs) => {
                return Ok(Answer::Settings(Box::new(
                    crate::settings::save_notifications(self, device, prefs)?,
                )));
            }
            Ask::SaveProactivity(p) => {
                return Ok(Answer::Settings(Box::new(
                    crate::settings::save_proactivity(self, device, p)?,
                )));
            }
            Ask::SaveServerGeneral(g) => {
                return Ok(Answer::Settings(Box::new(
                    crate::settings::save_server_general(self, device, g)?,
                )));
            }
            Ask::SaveProviderSettings {
                default_provider,
                default_model,
                default_effort,
                auto_discover_local,
                scan_hosts,
            } => {
                return Ok(Answer::Settings(Box::new(
                    crate::settings::save_provider_settings(
                        self,
                        device,
                        default_provider,
                        default_model,
                        default_effort,
                        auto_discover_local,
                        scan_hosts,
                    )?,
                )));
            }
            Ask::RefreshProviders => {
                return Ok(Answer::Settings(Box::new(
                    crate::settings::do_refresh_providers(self, device)?,
                )));
            }
            Ask::SaveAcpAgent(a) => {
                return Ok(Answer::Settings(Box::new(crate::settings::save_acp_agent(
                    self, device, a,
                )?)));
            }
            Ask::DeleteAcpAgent { id, confirm } => {
                return Ok(Answer::Settings(Box::new(
                    crate::settings::delete_acp_agent(self, device, &id, confirm)?,
                )));
            }
            Ask::SavePersonality(p) => {
                return Ok(Answer::Settings(Box::new(
                    crate::settings::save_personality(self, device, p)?,
                )));
            }
            Ask::SaveAgentDefaults(d) => {
                return Ok(Answer::Settings(Box::new(
                    crate::settings::save_agent_defaults(self, device, d)?,
                )));
            }
            Ask::SetGeminiLiveKey { key } => {
                return Ok(Answer::Settings(Box::new(crate::settings::set_gemini_key(
                    self, device, key,
                )?)));
            }
            Ask::ClearGeminiLiveKey => {
                return Ok(Answer::Settings(Box::new(
                    crate::settings::clear_gemini_key(self, device)?,
                )));
            }
            Ask::SaveMemorySettings(m) => {
                return Ok(Answer::Settings(Box::new(
                    crate::settings::save_memory_settings(self, device, m)?,
                )));
            }
            Ask::SaveStorageSettings(s) => {
                return Ok(Answer::Settings(Box::new(
                    crate::settings::save_storage_settings(self, device, s)?,
                )));
            }
            Ask::RemeasureStorage => {
                return Ok(Answer::Settings(Box::new(crate::settings::settings_view(
                    self, device,
                )?)));
            }
            Ask::SaveUpdateSettings(s) => {
                return Ok(Answer::Settings(Box::new(
                    crate::settings::save_update_settings(self, device, s)?,
                )));
            }
            Ask::CheckUpdates => {
                crate::updates::check_async(self).await?;
                return Ok(Answer::Settings(Box::new(crate::settings::settings_view(
                    self, device,
                )?)));
            }
            Ask::SaveExternalDesktop(s) => {
                return Ok(Answer::Settings(Box::new(
                    crate::settings::save_external_desktop(self, device, s)?,
                )));
            }
            Ask::SaveGoogleApps(s) => {
                return Ok(Answer::Settings(Box::new(
                    crate::settings::save_google_apps(self, device, s)?,
                )));
            }
            Ask::SaveBrowserProfile(p) => {
                return Ok(Answer::Settings(Box::new(
                    crate::settings::save_browser_profile(self, device, p)?,
                )));
            }
            Ask::DeleteBrowserProfile { id, confirm } => {
                return Ok(Answer::Settings(Box::new(
                    crate::settings::delete_browser_profile(self, device, &id, confirm)?,
                )));
            }
            Ask::SaveSite(s) => {
                return Ok(Answer::Settings(Box::new(crate::settings::save_site(
                    self, device, s,
                )?)));
            }
            Ask::DeleteSite { id, confirm } => {
                return Ok(Answer::Settings(Box::new(crate::settings::delete_site(
                    self, device, &id, confirm,
                )?)));
            }
            Ask::SaveMcpAccess(m) => {
                return Ok(Answer::Settings(Box::new(
                    crate::settings::save_mcp_access(self, device, m)?,
                )));
            }
            Ask::SaveExperimental(e) => {
                return Ok(Answer::Settings(Box::new(
                    crate::settings::save_experimental(self, device, e)?,
                )));
            }
            Ask::CreateInvite {
                label,
                role,
                hours,
                max_uses,
            } => {
                return Ok(Answer::InviteMade(crate::settings::create_invite(
                    self, label, role, hours, max_uses,
                )?));
            }
            Ask::RevokeInvite { id } => {
                return Ok(Answer::Settings(Box::new(crate::settings::revoke_invite(
                    self, device, &id,
                )?)));
            }
            Ask::SaveBilling(b) => {
                return Ok(Answer::Settings(Box::new(crate::settings::save_billing(
                    self, device, b,
                )?)));
            }
            Ask::VaultItems => return Ok(Answer::VaultItems(crate::vault_items::all(self)?)),
            Ask::VaultItem { id } => {
                return Ok(Answer::VaultItem(crate::vault_items::get(self, &id)?));
            }
            Ask::SaveVaultItem(input) => {
                return Ok(Answer::VaultItem(crate::vault_items::save(
                    self, device, input,
                )?));
            }
            Ask::DeleteVaultItem { id, confirm } => {
                crate::vault_items::delete(self, &id, confirm)?;
            }
            Ask::ImportVaultCsv { csv, confirm } => {
                return Ok(Answer::VaultImport(crate::vault_items::import_csv(
                    self, device, &csv, confirm,
                )?));
            }
            Ask::VaultTotp { id } => {
                return Ok(Answer::Totp(crate::vault_items::totp(self, &id)?));
            }
            Ask::Roles => return Ok(Answer::Roles(crate::settings::roles(self)?)),
            Ask::SaveRole(role) => {
                return Ok(Answer::Role(crate::settings::save_role(self, role)?));
            }
            Ask::DeleteRole { id, confirm } => {
                crate::settings::delete_role(self, &id, confirm)?;
            }
            Ask::Members => return Ok(Answer::Members(crate::settings::members(self)?)),
            Ask::PreviewStorageCleanup => {
                return Ok(Answer::StoragePreview(crate::storage_cleanup::preview(
                    self,
                )?));
            }
            Ask::ApplyStorageCleanup {
                preview_id,
                confirm,
            } => {
                return Ok(Answer::StorageCleanup(crate::storage_cleanup::apply(
                    self,
                    &preview_id,
                    confirm,
                )?));
            }
            Ask::CheckProviderUpdates { id } => {
                return Ok(Answer::ProviderCheck(
                    crate::connections::check_provider(self, &id).await?,
                ));
            }
            Ask::SaveMember(edit) => {
                return Ok(Answer::Member(
                    crate::members::save(self, device, edit).await?,
                ));
            }
            Ask::DeleteMember { id, confirm } => {
                crate::members::delete(self, device, &id, confirm).await?;
            }
            Ask::RunProactivity => {
                return Ok(Answer::Proactive(
                    crate::activity::run_proactivity(self, true).await?,
                ));
            }
            Ask::ReviewMemories { agent } => {
                return Ok(Answer::MemoryReview(
                    crate::activity::request_memory_review(self, &agent)?,
                ));
            }
            Ask::SpeechStatus => {
                return Ok(Answer::SpeechStatus(crate::connections::speech_status(
                    self, device,
                )?));
            }
            Ask::ConnectionStatus => {
                return Ok(Answer::Connections(crate::connections::connections_status(
                    self,
                )?));
            }
            Ask::Audit {
                query,
                action,
                before,
                limit,
            } => {
                return Ok(Answer::Audit(crate::settings::audit_page(
                    self, &query, &action, before, limit,
                )?));
            }
            Ask::Password { old, new } => {
                let _guard = self.sessions.write().await;
                if !db(self.store.devices())?.iter().any(|d| d.id == device) {
                    return Err(Fault::Gone);
                }
                match crate::members::for_device(self, device)? {
                    Some(m) => {
                        crate::members::change_password(self, &m.id, device, old, new).await?;
                    }
                    None => {
                        auth::change(self, device, old, new).await?;
                        let mut live = self.live();
                        live.pairing = None;
                        live.close(|d| d != device);
                        drop(live);
                        crate::settings::audit(
                            self,
                            "password.change",
                            "owner",
                            "changed",
                            "changed",
                        )?;
                    }
                }
            }
            Ask::SetRights { mode } => {
                let old = self.rights().ok().map(|r| r.as_str()).unwrap_or("unset");
                db(self.store.set("rights_mode", Some(mode.as_str())))?;
                self.live().publish(Event::Rights { mode });
                // Brains that already run were started under the old choice.
                run::reset_all(self);
                crate::settings::audit(self, "rights.change", "rights", old, mode.as_str())?;
            }
            Ask::SetPerAgent { on } => {
                if on {
                    if self.rights()? != RightsMode::Full {
                        return Err(Fault::Other(
                            "rights per agent need full rights for Smidvi first".into(),
                        ));
                    }
                    boxes::image_id(&self.config)
                        .await
                        .map_err(|e| Fault::Other(format!("#box {e}")))?;
                }
                let old = if self.per_agent() { "on" } else { "off" };
                db(self.store.set("per_agent_rights", on.then_some("1")))?;
                self.live().publish(Event::PerAgent { on });
                run::reset_all(self);
                let new = if on { "on" } else { "off" };
                crate::settings::audit(self, "rights.per_agent", "rights", old, new)?;
            }
            Ask::Computer { agent } => {
                db(self.store.get::<Agent>(&agent))?.ok_or(Fault::Gone)?;
                return Ok(Answer::Computer(boxes::computer(self, &agent).await));
            }
            Ask::BoxRestart { agent } => {
                let a = db(self.store.get::<Agent>(&agent))?.ok_or(Fault::Gone)?;
                if self.rights_of(&agent)? != RightsMode::Shielded {
                    return Ok(Answer::Computer(boxes::computer(self, &agent).await));
                }
                let lim = crate::members::effective(&a, None);
                run::reset_agent(self, &agent);
                let c = match boxes::restart(&self.config, &agent, lim.lan, lim.offline).await {
                    Ok(_) => boxes::computer(self, &agent).await,
                    Err(e) => smidvi_shared::Computer {
                        mode: RightsMode::Shielded,
                        problem: format!("#box {e}"),
                        ..Default::default()
                    },
                };
                return Ok(Answer::Computer(c));
            }
            Ask::BoxClear { agent } => {
                db(self.store.get::<Agent>(&agent))?.ok_or(Fault::Gone)?;
                if self.rights_of(&agent)? != RightsMode::Shielded {
                    return Ok(Answer::Computer(boxes::computer(self, &agent).await));
                }
                run::reset_agent(self, &agent);
                let c = match boxes::remove(&self.config, &agent).await {
                    Ok(_) => boxes::computer(self, &agent).await,
                    Err(e) => smidvi_shared::Computer {
                        mode: RightsMode::Shielded,
                        problem: format!("#box {e}"),
                        ..Default::default()
                    },
                };
                return Ok(Answer::Computer(c));
            }
        }
        Ok(Answer::Done)
    }

    fn start_for(&self, member: Option<&Member>) -> Result<Start, Fault> {
        let live = self.live();
        let chats: Vec<Chat> = db(self.store.chats())?
            .into_iter()
            .filter(|c| match member {
                Some(m) => self.member_can_chat(m, c),
                None => crate::members::chat_accessible(None, c),
            })
            .collect();
        let chat_ids: HashSet<String> = chats.iter().map(|c| c.id.clone()).collect();
        let mut agents: Vec<Agent> = db(self.store.all())?;
        if let Some(m) = member {
            let mut kept = Vec::new();
            for a in agents {
                if m.allowed_agents.iter().any(|id| id == &a.id)
                    && crate::settings::agent_access(self, &a.id)? != RoleAccess::None
                {
                    // Only identity and the effective attachment restriction leave this boundary.
                    let files_off = crate::members::effective(&a, Some(m)).no_files;
                    kept.push(Agent {
                        limits: files_off.then_some(AgentLimits {
                            no_files: true,
                            offline: false,
                        }),
                        id: a.id,
                        name: a.name,
                        color: a.color,
                        glow: a.glow,
                        figure: a.figure,
                        accessory: a.accessory,
                        hat: a.hat,
                        role: a.role,
                        at: a.at,
                        ..Default::default()
                    });
                }
            }
            agents = kept;
        }
        let (routines, skills, skill_proposals, brains) = if member.is_some() {
            (Vec::new(), Vec::new(), Vec::new(), Vec::new())
        } else {
            let list: Vec<Brain> = self
                .brain_defs()
                .into_iter()
                .map(|b| {
                    let mut one = live.brains.get(&b.id).cloned().unwrap_or(Brain {
                        id: b.id,
                        name: b.name,
                        ..Default::default()
                    });
                    crate::pool::trim_models(&crate::pool::options(self, &one.id), &mut one);
                    one
                })
                .collect();
            (
                db(self.store.all::<Routine>())?,
                skills::list(self)?,
                skills::proposals(self)?,
                list,
            )
        };
        Ok(Start {
            owner: if member.is_some() {
                String::new()
            } else {
                db(self.store.setting("owner"))?.unwrap_or_default()
            },
            version: env!("CARGO_PKG_VERSION").into(),
            zone: crate::settings::zone(self),
            rights: self.rights()?,
            per_agent: self.per_agent(),
            workspace_limits: true,
            container: self.config.rights.container,
            costs: if member.is_none() {
                crate::pool::costs(self)
            } else {
                Vec::new()
            },
            people: if member.is_none() {
                1 + crate::members::active_members(self)?
                    .iter()
                    .filter(|m| !m.owner)
                    .count() as u32
            } else {
                0
            },
            sudo_set: member.is_none() && db(self.store.setting("sudo_password"))?.is_some(),
            near: if member.is_none() {
                self.config.near()
            } else {
                String::new()
            },
            max_upload_mb: if member.is_none() {
                self.config.max_upload_mb
            } else {
                0
            },
            agents,
            chats,
            brains,
            routines,
            skills,
            skill_proposals,
            questions: live
                .questions
                .values()
                .map(|w| w.question.clone())
                .filter(|q| chat_ids.contains(&q.chat))
                .collect(),
            working: live
                .working
                .iter()
                .filter(|(c, _)| chat_ids.contains(c))
                .cloned()
                .collect(),
            waiting: live
                .waiting
                .iter()
                .filter(|(c, _)| chat_ids.contains(c))
                .cloned()
                .collect(),
            member: member.map(|m| Member {
                full_agents: Vec::new(),
                limits: None,
                ..m.clone()
            }),
            menu: if member.is_none() {
                crate::settings::menu(self)
            } else {
                Menu::default()
            },
        })
    }

    pub fn tell_chat(&self, id: &str) -> Result<(), Fault> {
        let mut live = self.live();
        if let Some(chat) = db(self.store.chat(id))? {
            live.chat_people
                .insert(chat.id.clone(), chat.people.clone());
            live.chat_members
                .insert(chat.id.clone(), chat.members.clone());
            live.publish(Event::Chat(chat));
        }
        Ok(())
    }

    /// Adds a finished message to a chat. `false` when it was already there.
    pub fn post(&self, mut m: Message) -> Result<bool, Fault> {
        self.redact_parts(&mut m.parts);
        let mut live = self.live();
        let Some(seq) = db(self.store.add(&m))? else {
            return Ok(false);
        };
        m.seq = seq;
        let chat = m.chat.clone();
        live.publish(Event::Message(m));
        if let Some(chat) = db(self.store.chat(&chat))? {
            live.publish(Event::Chat(chat));
        }
        Ok(true)
    }

    fn send(
        self: &Arc<Self>,
        id: String,
        chat: &str,
        text: String,
        mut files: Vec<File>,
    ) -> Result<(), Fault> {
        if !(8..=64).contains(&id.len())
            || !id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
        {
            return Err(Fault::Empty);
        }
        if text.trim().is_empty() && files.is_empty() {
            return Err(Fault::Empty);
        }
        if text.len() > 400_000 || files.len() > 20 {
            return Err(Fault::TooLong);
        }
        for f in &mut files {
            let (size, stored_name, stored_mime) =
                db(self.store.file_meta(&f.id))?.ok_or(Fault::Gone)?;
            f.size = size;
            f.name = f
                .name
                .chars()
                .filter(|c| !c.is_control())
                .take(200)
                .collect();
            if f.name.is_empty() {
                f.name = stored_name;
            }
            f.mime = if !stored_mime.is_empty() {
                stored_mime
            } else {
                crate::web::mime_of(&f.name).into()
            };
        }
        let mut chat = db(self.store.chat(chat))?.ok_or(Fault::Gone)?;
        if !files.is_empty() {
            crate::members::check_files(self, &chat)?;
        }
        let nameless =
            chat.kind == ChatKind::Thread && chat.title.is_empty() && !text.trim().is_empty();
        if nameless {
            // The first line says best what a thread is about.
            chat.title = text
                .trim()
                .lines()
                .next()
                .unwrap_or("")
                .chars()
                .take(60)
                .collect();
        }
        if chat.archived || nameless || !chat.suggestion.is_empty() {
            chat.archived = false;
            chat.suggestion.clear();
            db(self.store.put(&chat))?;
        }
        db(self.store.read(&chat.id))?;
        let mut parts: Vec<Part> = files.into_iter().map(Part::File).collect();
        if !text.trim().is_empty() {
            parts.push(Part::Text(text.trim().to_string()));
        }
        self.live().hops.remove(&chat.id);
        let m = Message {
            id,
            chat: chat.id.clone(),
            author: Author::Owner,
            at: clock::now(),
            parts,
            ..Default::default()
        };
        let targets = self.called(&chat, &text)?;
        if self.post(m)? {
            for agent in targets {
                run::wake(self, &chat.id, &agent);
            }
        }
        Ok(())
    }

    /// Shows a guess of the next message, unless one was sent meanwhile.
    pub fn suggest(&self, chat: &str, text: &str) {
        let Ok(Some(mut chat)) = self.store.get::<Chat>(chat) else {
            return;
        };
        if chat.suggestion == text || self.live().working.iter().any(|(c, _)| *c == chat.id) {
            return;
        }
        chat.suggestion = text.into();
        if self.store.put(&chat).is_ok() {
            let _ = self.tell_chat(&chat.id);
        }
    }

    /// Who a message of the owner is for: the ones it names, or else the first member.
    fn called(&self, chat: &Chat, text: &str) -> Result<Vec<String>, Fault> {
        if chat.kind == ChatKind::Room {
            let agents: Vec<Agent> = db(self.store.all::<Agent>())?
                .into_iter()
                .filter(|a| chat.members.contains(&a.id))
                .collect();
            let named: Vec<String> = named(text, &agents).iter().map(|a| a.id.clone()).collect();
            if !named.is_empty() {
                for id in &named {
                    if crate::settings::agent_access(self, id)? == RoleAccess::None {
                        return Err(Fault::Other("no access for this agent".into()));
                    }
                }
                return Ok(named);
            }
        }
        let target: Vec<String> = chat.members.first().cloned().into_iter().collect();
        for id in &target {
            if crate::settings::agent_access(self, id)? == RoleAccess::None {
                return Err(Fault::Other("no access for this agent".into()));
            }
        }
        Ok(target)
    }

    /// Stops the work in a chat, of one agent or of all.
    pub fn stop(&self, chat: &str, agent: Option<&str>) {
        let mut live = self.live();
        for ((c, a), w) in &mut live.workers {
            if c == chat && agent.is_none_or(|x| x == a) {
                w.stop();
            }
        }
        let clear: Vec<String> = live
            .waiting
            .iter()
            .filter(|(c, a)| c == chat && agent.is_none_or(|x| x == a))
            .map(|(_, a)| a.clone())
            .collect();
        for a in clear {
            run::set_waiting_locked(&mut live, chat, &a, false);
        }
    }

    /// Hands a waiting turn in `chat_id` over from a busy agent (`from`) to another agent (`to`).
    /// In a room the handoff stays in the same room; in a direct chat or thread the waiting
    /// message is forwarded into `to`'s direct chat so the original chat keeps its identity.
    fn reassign(
        self: &Arc<Self>,
        member: Option<&Member>,
        chat_id: &str,
        from: &str,
        to: &str,
    ) -> Result<Chat, Fault> {
        if from == to {
            return Err(Fault::Other("choose another agent".into()));
        }
        let mut chat = db(self.store.chat(chat_id))?.ok_or(Fault::Gone)?;
        let target_agent = db(self.store.get::<Agent>(to))?.ok_or(Fault::Gone)?;
        if !self
            .live()
            .waiting
            .iter()
            .any(|(c, a)| c == chat_id && a == from)
        {
            return Err(Fault::Other("this task is no longer waiting".into()));
        }

        // Only what the busy agent did not read yet. A running turn keeps its own messages.
        let seen = db(self.store.session(chat_id, from))?.seen;
        // A busy turn can have more than one message waiting behind it. Read every
        // ready message in pages instead of silently dropping everything after the
        // first 50 when the handoff advances the old agent's cursor.
        let mut pending = Vec::new();
        let mut last_ready = seen;
        loop {
            let (page, next_ready) = db(self.store.fresh_forward(chat_id, last_ready, 50))?;
            if page.is_empty() || next_ready <= last_ready {
                break;
            }
            let page_is_short = page.len() < 50;
            pending.extend(page);
            last_ready = next_ready;
            if page_is_short {
                break;
            }
        }

        if chat.kind == ChatKind::Room {
            if member.is_some() && !chat.members.iter().any(|a| a == to) {
                return Err(Fault::Other("not allowed for this member".into()));
            }
            if member.is_none() && !chat.members.iter().any(|a| a == to) {
                chat.members.push(to.to_string());
                db(self.store.put(&chat))?;
                self.chat_cache_put(&chat);
                self.tell_chat(&chat.id)?;
            }
            if !run::cancel_waiting(self, chat_id, from, &target_agent.name) {
                return Err(Fault::Other("this task is no longer waiting".into()));
            }
            db(self.store.skip_to(chat_id, from, last_ready))?;
            run::wake(self, &chat.id, to);
            return Ok(chat);
        }

        // Direct chat or thread: hand every message that waits to `to`'s direct chat.
        let asked: Vec<Message> = pending
            .into_iter()
            .filter(|m| m.author == Author::Owner)
            .collect();
        if asked.is_empty() {
            return Err(Fault::Other("this task is no longer waiting".into()));
        }
        let has_files = asked
            .iter()
            .flat_map(|m| &m.parts)
            .any(|p| matches!(p, Part::File(_)));
        let target_chat = match member {
            None => {
                self.ensure_direct_chat(&target_agent)?;
                db(self.store.all::<Chat>())?
                    .into_iter()
                    .find(|c| {
                        c.people.is_empty()
                            && c.kind == ChatKind::Direct
                            && c.members.len() == 1
                            && c.members[0] == target_agent.id
                    })
                    .ok_or(Fault::Gone)?
            }
            Some(m) => db(self.store.all::<Chat>())?
                .into_iter()
                .find(|c| {
                    c.kind == ChatKind::Direct
                        && c.members.len() == 1
                        && c.members[0] == target_agent.id
                        && c.people.len() == 1
                        && c.people[0] == m.id
                })
                .ok_or(Fault::Gone)?,
        };
        if has_files {
            crate::members::check_files(self, &target_chat)?;
        }
        if !run::cancel_waiting(self, chat_id, from, &target_agent.name) {
            return Err(Fault::Other("this task is no longer waiting".into()));
        }
        db(self.store.skip_to(chat_id, from, last_ready))?;
        let mut target_chat = target_chat;
        if target_chat.archived || !target_chat.suggestion.is_empty() {
            target_chat.archived = false;
            target_chat.suggestion.clear();
            db(self.store.put(&target_chat))?;
        }
        db(self.store.read(&target_chat.id))?;
        self.live().hops.remove(&target_chat.id);
        for m in asked {
            self.post(Message {
                id: random(8),
                chat: target_chat.id.clone(),
                author: Author::Owner,
                at: clock::now(),
                parts: m.parts,
                ..Default::default()
            })?;
        }
        run::wake(self, &target_chat.id, to);
        Ok(target_chat)
    }

    fn ensure_direct_chat(&self, a: &Agent) -> Result<(), Fault> {
        let exists = db(self.store.all::<Chat>())?.iter().any(|c| {
            c.people.is_empty()
                && c.kind == ChatKind::Direct
                && c.members.len() == 1
                && c.members[0] == a.id
        });
        if !exists {
            let chat = Chat {
                id: random(8),
                members: vec![a.id.clone()],
                at: a.at,
                ..Default::default()
            };
            db(self.store.put(&chat))?;
            self.chat_cache_put(&chat);
            self.tell_chat(&chat.id)?;
        }
        Ok(())
    }

    pub async fn save_agent(self: &Arc<Self>, mut a: Agent) -> Result<Agent, Fault> {
        let new = a.id.is_empty();
        if a.brain.trim().is_empty() {
            let p = crate::settings::provider_settings(self)?;
            if !p.default_provider.is_empty() {
                if self.find_brain(&p.default_provider).is_some() {
                    a.brain = p.default_provider.clone();
                } else if let Some(svc) = Service::parse(&p.default_provider)
                    && let Some(b) = self
                        .brain_defs()
                        .into_iter()
                        .find(|b| Service::of_brain(&b.id) == Some(svc))
                {
                    a.brain = b.id;
                }
            }
        }
        if new {
            let p = crate::settings::provider_settings(self)?;
            if !p.default_model.is_empty() && !a.options.contains_key("model") {
                a.options
                    .insert("model".into(), serde_json::Value::String(p.default_model));
            }
            if !p.default_effort.is_empty() && !a.options.contains_key("effort") {
                a.options
                    .insert("effort".into(), serde_json::Value::String(p.default_effort));
            }
        }
        a.name = trimmed(&a.name, 40)?;
        a.role = a.role.trim().chars().take(200).collect();
        a.persona.voice = a.persona.voice.trim().to_string();
        if a.instructions.len() > 60_000 || a.persona.voice.len() > VOICE_MOST {
            return Err(Fault::TooLong);
        }
        let known = |id: &str| self.all_brains().iter().any(|b| b.id == id);
        if !known(&a.brain) {
            return Err(Fault::NoBrain);
        }
        a.fallbacks.truncate(8);
        for fallback in &mut a.fallbacks {
            fallback.brain = fallback.brain.trim().to_string();
            if fallback.brain.is_empty() || !known(&fallback.brain) {
                return Err(Fault::NoBrain);
            }
            if fallback.local_login && self.rights()? != RightsMode::Full {
                return Err(Fault::Other(
                    "local login is only available with full rights".into(),
                ));
            }
            if fallback.account.as_deref() == Some(POOL) {
                if !crate::pool::can(&fallback.brain).pool {
                    return Err(Fault::NoBrain);
                }
                fallback.local_login = false;
            } else if let Some(id) = &fallback.account {
                let acc: Account = db(self.store.get(id))?.ok_or(Fault::Gone)?;
                if acc.status != smidvi_shared::AccountStatus::Connected {
                    return Err(Fault::Other("this AI account is not connected".into()));
                }
                if let Some(svc) = Service::of_brain(&fallback.brain)
                    && svc.canonical() != acc.service.canonical()
                {
                    return Err(Fault::Other(
                        "this AI account does not fit this brain".into(),
                    ));
                }
            }
        }
        if a.parent.as_deref().is_some_and(|p| !p.is_empty()) {
            let parent_id = a.parent.as_deref().unwrap_or("");
            if parent_id == a.id {
                return Err(Fault::Other("an agent cannot be its own subagent".into()));
            }
            let parent: Agent = db(self.store.get(parent_id))?.ok_or(Fault::Gone)?;
            if parent.parent.is_some() {
                return Err(Fault::Other(
                    "subagents can only belong to a main agent".into(),
                ));
            }
            if db(self.store.all::<Agent>())?
                .iter()
                .any(|other| other.parent.as_deref() == Some(a.id.as_str()))
            {
                return Err(Fault::Other(
                    "an agent with subagents cannot become a subagent".into(),
                ));
            }
        } else {
            a.parent = None;
        }
        if self.per_agent() && !a.full {
            // Its own computer has no use for these.
            a.sudo_mode = SudoMode::Never;
            a.local_login = false;
            for fallback in &mut a.fallbacks {
                fallback.local_login = false;
            }
        }
        if a.local_login && self.rights()? != RightsMode::Full {
            return Err(Fault::Other(
                "local login is only available with full rights".into(),
            ));
        }
        if a.sudo_mode != SudoMode::Never && self.rights()? != RightsMode::Full {
            return Err(Fault::Other(
                "sudo is only available with full rights".into(),
            ));
        }
        if a.account.as_deref() == Some(POOL) {
            if !crate::pool::can(&a.brain).pool {
                return Err(Fault::NoBrain);
            }
            a.local_login = false;
        } else if let Some(id) = &a.account {
            let acc: Account = db(self.store.get(id))?.ok_or(Fault::Gone)?;
            if acc.status != smidvi_shared::AccountStatus::Connected {
                return Err(Fault::Other("this AI account is not connected".into()));
            }
            if let Some(svc) = Service::of_brain(&a.brain)
                && svc.canonical() != acc.service.canonical()
            {
                return Err(Fault::Other(
                    "this AI account does not fit this brain".into(),
                ));
            }
        }
        if a.handle().is_empty() {
            return Err(Fault::Empty);
        }
        let taken: HashSet<String> = db(self.store.all::<Agent>())?
            .iter()
            .filter(|o| o.id != a.id)
            .map(Agent::handle)
            .collect();
        if taken.contains(&a.handle()) {
            // Two agents with one name cannot both be called with @.
            let name = a.name.clone();
            a.name = (2..)
                .map(|n| format!("{name} {n}"))
                .find(|n| !taken.contains(&handle(n)))
                .unwrap_or(name);
        }
        let previous = if new {
            None
        } else {
            Some(db(self.store.get::<Agent>(&a.id))?.ok_or(Fault::Gone)?)
        };
        if new {
            let most = crate::settings::agent_defaults(self)?.max_agents as usize;
            if db(self.store.all::<Agent>())?.len() >= most {
                return Err(Fault::Other(format!(
                    "the limit of {most} agents has been reached"
                )));
            }
            (a.id, a.at) = (random(8), clock::now());
            if let Some(parent_id) = &a.parent
                && parent_id == &a.id
            {
                return Err(Fault::Other("an agent cannot be its own subagent".into()));
            }
        } else if let Some(old) = &previous {
            a.at = old.at;
            if a.limits.is_none() {
                a.limits = old.limits.clone();
            }
        }
        if a.limits.as_ref().is_some_and(|l| l.offline) {
            a.network = false;
        }
        db(self.store.put(&a))?;
        let mut pause_error = None;
        if let Some(old) = &previous {
            let prev = crate::members::effective(old, None);
            let next = crate::members::effective(&a, None);
            if prev != next || old.full != a.full || old.trust != a.trust {
                run::reset_agent(self, &a.id);
                if prev.no_files != next.no_files {
                    for member in crate::members::active_members(self)?
                        .iter()
                        .filter(|m| m.allowed_agents.contains(&a.id))
                    {
                        self.attachment_change(&a, member);
                    }
                }
                if (prev.lan != next.lan || prev.offline != next.offline || old.full != a.full)
                    && (self.rights()? == RightsMode::Shielded || (self.per_agent() && !old.full))
                {
                    let mut failure = boxes::pause(&self.config, &a.id).await.err();
                    for m in crate::members::active_members(self)?
                        .iter()
                        .filter(|m| m.allowed_agents.contains(&a.id))
                    {
                        if let Err(e) =
                            boxes::pause(&self.config, &self.member_box_key(&m.id, &a.id)).await
                        {
                            failure = Some(e);
                        }
                    }
                    pause_error = failure.map(Fault::Other);
                }
            }
        }
        if !new
            && previous
                .as_ref()
                .is_some_and(|old| old.parent.is_some() && a.parent.is_none())
        {
            self.ensure_direct_chat(&a)?;
        }
        if new {
            crate::settings::ensure_agent_in_everyone(self, &a.id, RoleAccess::Manage)?;
        }
        crate::settings::audit(
            self,
            if new { "agent.create" } else { "agent.save" },
            &a.name,
            if new { "new" } else { "edited" },
            &format!("brain {} trust {:?}", a.brain, a.trust),
        )?;
        self.live().publish(Event::Agent(a.clone()));
        if let Some(old) = previous
            && (old.account != a.account
                || old.brain != a.brain
                || old.local_login != a.local_login
                || old.fallbacks != a.fallbacks)
        {
            let mut services: Vec<Service> = Vec::new();
            let mut add = |service: Service| {
                if !services.contains(&service) {
                    services.push(service);
                }
            };
            if old.account != a.account {
                for id in [&old.account, &a.account].into_iter().flatten() {
                    if let Ok(Some(account)) = db(self.store.get::<Account>(id)) {
                        add(account.service);
                    }
                }
            }
            for id in [&old.brain, &a.brain] {
                if let Some(service) = Service::of_brain(id) {
                    add(service);
                }
            }
            for fallback in old.fallbacks.iter().chain(a.fallbacks.iter()) {
                if let Some(service) = Service::of_brain(&fallback.brain) {
                    add(service);
                }
                if let Some(id) = &fallback.account
                    && let Ok(Some(account)) = db(self.store.get::<Account>(id))
                {
                    add(account.service);
                }
            }
            for service in services {
                accounts::clear_agent_login(self, &a.id, service).await;
            }
            run::reset_agent(self, &a.id);
        }
        if new && a.parent.is_none() {
            let chat = Chat {
                id: random(8),
                members: vec![a.id.clone()],
                at: a.at,
                ..Default::default()
            };
            db(self.store.put(&chat))?;
            self.chat_cache_put(&chat);
            self.tell_chat(&chat.id)?;
        }
        if let Some(e) = pause_error {
            return Err(e);
        }
        Ok(a)
    }

    pub(crate) async fn delete_agent(&self, id: &str) -> Result<(), Fault> {
        db(self.store.get::<Agent>(id))?.ok_or(Fault::Gone)?;
        crate::settings::remove_agent_from_roles(self, id)?;
        let chats: Vec<Chat> = db(self.store.all::<Chat>())?
            .into_iter()
            .filter(|c| c.members.iter().any(|m| m == id))
            .collect();
        if chats
            .iter()
            .any(|c| c.kind == ChatKind::Room && c.members.len() == 1)
        {
            return Err(Fault::LastMember);
        }
        // Login files are copied into an agent's own folder in full mode. The rest of
        // that folder may be large and is kept in trash, but copied credentials must not be.
        let ai = self.folder(id).join("ai");
        match std::fs::remove_dir_all(&ai) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => {
                return Err(Fault::Other(format!(
                    "the agent login files could not be removed: {e}"
                )));
            }
        }
        let ssh_dir = self.folder(id).join("ssh");
        match std::fs::remove_dir_all(&ssh_dir) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => {
                return Err(Fault::Other(format!(
                    "the agent ssh files could not be removed: {e}"
                )));
            }
        }
        for c in chats.iter().filter(|c| !c.people.is_empty()) {
            run::reset_chat(self, &c.id);
        }
        let member_boxes = accounts::clear_member_agent_files(self, id)?;
        for c in chats.iter().filter(|c| !c.people.is_empty()) {
            for file in db(self.store.member_files_for_chat(&c.id))? {
                let _ = crate::files::delete(self, &file);
            }
        }
        ssh::delete_agent(self, id).await?;
        for r in db(self.store.all::<Routine>())?
            .into_iter()
            .filter(|r| r.agent == id)
        {
            self.delete_routine(&r.id)?;
        }
        for mut c in chats {
            if c.kind == ChatKind::Room {
                self.stop(&c.id, Some(id));
                c.members.retain(|m| m != id);
                db(self.store.put(&c))?;
                self.tell_chat(&c.id)?;
            } else {
                self.delete_chat(&c.id)?;
            }
        }
        for m in db(self.store.all::<Memory>())?
            .into_iter()
            .filter(|m| m.agent.as_deref() == Some(id))
        {
            db(self.store.drop_one::<Memory>(&m.id))?;
        }
        for mut child in db(self.store.all::<Agent>())?
            .into_iter()
            .filter(|a| a.parent.as_deref() == Some(id))
        {
            child.parent = None;
            db(self.store.put(&child))?;
            self.ensure_direct_chat(&child)?;
            self.live().publish(Event::Agent(child));
        }
        let gone_agent: Option<Agent> = db(self.store.get(id))?;
        db(self.store.drop_one::<Agent>(id))?;
        if let Some(a) = &gone_agent {
            crate::settings::audit(self, "agent.delete", &a.name, &a.name, "deleted")?;
        }
        self.live().publish(Event::AgentGone { id: id.into() });
        // Its files are kept, out of the way: they can be more than the agent itself.
        let trash = self.config.data.join("trash");
        let _ = std::fs::create_dir_all(&trash);
        let _ = std::fs::rename(
            self.folder(id),
            trash.join(format!("{id}-{}", clock::now())),
        );
        self.refresh_member_access();
        accounts::remove_member_boxes(&self.config, &member_boxes).await;
        Ok(())
    }

    fn delete_chat(&self, id: &str) -> Result<(), Fault> {
        self.stop(id, None);
        let old = db(self.store.get::<Chat>(id))?;
        db(self.store.drop_chat(id))?;
        db(self.store.set(&format!("report:{id}"), None))?;
        if let Some(c) = &old {
            crate::settings::audit(
                self,
                "chat.delete",
                if c.title.is_empty() { id } else { &c.title },
                &format!("{:?}", c.kind),
                "deleted",
            )?;
        }
        let mut live = self.live();
        live.hops.remove(id);
        let dropped: Vec<String> = live
            .questions
            .iter()
            .filter(|(_, w)| w.question.chat == id)
            .map(|(k, _)| k.clone())
            .collect();
        for q in dropped {
            if let Some(w) = live.questions.remove(&q) {
                if let Some(say) = w.say {
                    let _ = say.send(None);
                }
                live.publish(Event::QuestionGone { id: q });
            }
        }
        live.question_chat.retain(|_, c| c != id);
        live.publish(Event::ChatGone { id: id.into() });
        Ok(())
    }

    pub fn save_chat(&self, asked: Chat) -> Result<Chat, Fault> {
        let agents = db(self.store.all::<Agent>())?;
        let mut members: Vec<String> = Vec::new();
        for m in asked.members {
            if agents.iter().any(|a| a.id == m) && !members.contains(&m) {
                members.push(m);
            }
        }
        let title: String = asked.title.trim().chars().take(80).collect();
        let chat = if asked.id.is_empty() {
            if members.is_empty() || asked.kind == ChatKind::Direct {
                return Err(Fault::LastMember);
            }
            if asked.kind == ChatKind::Room && title.is_empty() {
                return Err(Fault::Empty);
            }
            if asked.kind == ChatKind::Thread {
                members.truncate(1);
            }
            for m in &members {
                if crate::settings::agent_access(self, m)? == RoleAccess::None {
                    return Err(Fault::Other("no access for this agent".into()));
                }
            }
            let id = random(8);
            Chat {
                id,
                kind: asked.kind,
                title,
                members,
                parent: asked.parent,
                options: asked.options,
                at: clock::now(),
                ..Default::default()
            }
        } else {
            let mut chat = db(self.store.get::<Chat>(&asked.id))?.ok_or(Fault::Gone)?;
            if chat.kind == ChatKind::Room {
                if members.is_empty() {
                    return Err(Fault::LastMember);
                }
                for m in &members {
                    if !chat.members.contains(m)
                        && crate::settings::agent_access(self, m)? == RoleAccess::None
                    {
                        return Err(Fault::Other("no access for this agent".into()));
                    }
                }
                for gone in chat.members.iter().filter(|m| !members.contains(m)) {
                    self.stop(&chat.id, Some(gone));
                }
                chat.members = members;
            }
            if chat.kind != ChatKind::Direct {
                chat.archived = asked.archived;
                if !title.is_empty() {
                    chat.title = title;
                }
            }
            chat.options = asked.options;
            chat
        };
        db(self.store.put(&chat))?;
        self.chat_cache_put(&chat);
        crate::settings::audit(
            self,
            if asked.id.is_empty() {
                "chat.create"
            } else {
                "chat.save"
            },
            if chat.title.is_empty() {
                &chat.id
            } else {
                &chat.title
            },
            &format!("{:?}", chat.kind),
            &format!("{} members", chat.members.len()),
        )?;
        self.tell_chat(&chat.id)?;
        db(self.store.chat(&chat.id))?.ok_or(Fault::Gone)
    }

    pub fn save_routine(&self, mut r: Routine) -> Result<Routine, Fault> {
        r.name = trimmed(&r.name, 80)?;
        r.prompt = trimmed(&r.prompt, 20_000)?;
        db(self.store.get::<Agent>(&r.agent))?.ok_or(Fault::Gone)?;
        if crate::settings::agent_access(self, &r.agent)? == RoleAccess::None {
            return Err(Fault::Other("no access for this agent".into()));
        }
        let new = r.id.is_empty();
        let old = if new {
            None
        } else {
            Some(db(self.store.get::<Routine>(&r.id))?.ok_or(Fault::Gone)?)
        };
        (r.last, r.chat, r.hook) = old
            .as_ref()
            .map(|o| (o.last, o.chat.clone(), o.hook.clone()))
            .unwrap_or_default();
        if old.as_ref().is_some_and(|o| o.agent != r.agent) {
            r.chat = None;
        }
        if r.id.is_empty() {
            r.id = random(8);
        }
        if r.when == When::Called {
            r.hook.get_or_insert_with(|| random(24));
        } else {
            r.hook = None;
        }
        r.next = clock::next(&r.when, clock::now(), &crate::settings::zone(self))
            .map_err(|_| Fault::BadTime)?;
        if r.on && r.next.is_none() && r.when != When::Called {
            return Err(Fault::BadTime);
        }
        db(self.store.put(&r))?;
        crate::settings::audit(
            self,
            if new {
                "routine.create"
            } else {
                "routine.save"
            },
            &r.name,
            if new { "new" } else { "edited" },
            &format!("on {}; agent {}", r.on, r.agent),
        )?;
        self.live().publish(Event::Routine(r.clone()));
        Ok(r)
    }

    fn renew_hook(&self, id: &str) -> Result<(), Fault> {
        let mut r = db(self.store.get::<Routine>(id))?.ok_or(Fault::Gone)?;
        if r.when == When::Called {
            r.hook = Some(random(24));
            db(self.store.put(&r))?;
            crate::settings::audit(self, "routine.hook", &r.name, "old hook", "new hook")?;
            self.live().publish(Event::Routine(r));
        }
        Ok(())
    }

    /// Wakes the agents whose routine started just before Smidvi stopped.
    pub fn catch_up(self: &Arc<Self>) {
        for r in self.store.all::<Routine>().unwrap_or_default() {
            let Some(chat) = &r.chat else { continue };
            let last = self.store.page(chat, None, 1).unwrap_or_default().0;
            if last.first().is_some_and(|m| m.author == Author::Smidvi) {
                run::wake(self, chat, &r.agent);
            }
        }
    }

    pub fn delete_routine(&self, id: &str) -> Result<(), Fault> {
        let old: Option<Routine> = db(self.store.get(id))?;
        db(self.store.drop_one::<Routine>(id))?;
        if let Some(r) = old {
            crate::settings::audit(self, "routine.delete", &r.name, &r.name, "deleted")?;
        }
        self.live().publish(Event::RoutineGone { id: id.into() });
        Ok(())
    }

    /// Puts the task of a routine in its chat and wakes the agent.
    pub fn run_routine(
        self: &Arc<Self>,
        mut r: Routine,
        called_with: Option<&str>,
    ) -> Result<(), Fault> {
        let there = match &r.chat {
            Some(id) => db(self.store.get::<Chat>(id))?.is_some(),
            None => false,
        };
        let new = (!there).then(|| Chat {
            id: random(8),
            kind: ChatKind::Thread,
            title: r.name.clone(),
            members: vec![r.agent.clone()],
            at: clock::now(),
            ..Default::default()
        });
        if let Some(chat) = &new {
            r.chat = Some(chat.id.clone());
        }
        r.last = Some(clock::now());
        let chat = r.chat.clone().unwrap_or_default();
        let mut parts = vec![Part::Text(r.prompt.clone())];
        // The second text of a task is always data from outside: `run::prompt` says so.
        if let Some(data) = called_with.filter(|d| !d.trim().is_empty()) {
            parts.push(Part::Text(format!(
                "```\n{}\n```",
                data.replace("```", "'''")
            )));
        }
        let mut task = Message {
            id: random(8),
            chat: chat.clone(),
            author: Author::Smidvi,
            at: clock::now(),
            parts,
            ..Default::default()
        };
        {
            let mut live = self.live();
            task.seq = db(self.store.begin(&r, new.as_ref(), &task))?;
            live.publish(Event::Routine(r.clone()));
            let chat = db(self.store.chat(&chat))?;
            // The app has to know a chat before it hears a message in it.
            if let Some(chat) = chat {
                live.publish(Event::Chat(chat));
            }
            live.publish(Event::Message(task));
        }
        crate::settings::audit(
            self,
            "routine.run",
            &r.name,
            if called_with.is_some() {
                "webhook"
            } else {
                "scheduled/manual"
            },
            "started",
        )?;
        run::wake(self, &chat, &r.agent);
        Ok(())
    }

    /// Runs what is due, every two seconds. A routine that was missed while Smidvi was
    /// off runs once.
    pub async fn keep_time(self: Arc<Self>) {
        let mut ticks: u64 = 0;
        loop {
            tokio::time::sleep(std::time::Duration::from_secs(2)).await;
            ticks = ticks.wrapping_add(1);
            if ticks.is_multiple_of(15) {
                crate::activity::maybe_background(&self).await;
            }
            let now = clock::now();
            for mut r in self.store.all::<Routine>().unwrap_or_default() {
                if !r.on || r.next.is_none_or(|n| n > now) {
                    continue;
                }
                r.next = clock::next(&r.when, now, &crate::settings::zone(self.as_ref()))
                    .ok()
                    .flatten();
                r.on = r.next.is_some();
                let name = r.name.clone();
                if let Err(e) = self.run_routine(r, None) {
                    eprintln!("smidvi: routine {name:?}: {e:?}");
                }
            }
        }
    }
}

pub fn trimmed(text: &str, most: usize) -> Result<String, Fault> {
    let text = text.trim();
    match text.chars().count() {
        0 => Err(Fault::Empty),
        n if n > most => Err(Fault::Most(most)),
        _ => Ok(text.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;

    #[test]
    fn a_missing_vault_key_with_data_stops_the_hub() {
        let dir = std::env::temp_dir().join(format!("smidvi-hub-{}", random(6)));
        std::fs::create_dir_all(&dir).unwrap();
        let text = format!(
            "listen='127.0.0.1:1'\ndata='{}'\nweb='/w'\nzone='Europe/Amsterdam'\ntrusted_proxy='127.0.0.1'\n",
            dir.display()
        );
        let config = Config::parse(&text).unwrap();
        let db_path = dir.join("smidvi.db");
        let hub = Hub::new(config.clone(), Store::open(&db_path).unwrap()).unwrap();
        let sealed = hub.vault.seal("secret", b"hello").unwrap();
        hub.store.put_secret_data("s", &sealed).unwrap();
        drop(hub);
        std::fs::remove_file(dir.join("keys/vault.key")).unwrap();
        let why = match Hub::new(config, Store::open(&db_path).unwrap()) {
            Err(Fault::Other(t)) => t,
            Err(other) => format!("{other:?}"),
            Ok(_) => "the hub started without its vault key".into(),
        };
        assert!(why.contains("vault key is missing"), "{why}");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn missing_or_bad_rights_is_an_error_never_full() {
        let config = Config::parse(include_str!("../../smidvi.toml")).unwrap();
        let hub = Hub::new(config, Store::empty()).unwrap();
        assert!(hub.rights().is_err());
        hub.store.claim("Sam", "$argon2id$x").unwrap();
        assert!(hub.rights().is_err());
        hub.store.set("rights_mode", Some("nonsense")).unwrap();
        assert!(hub.rights().is_err());
        hub.store.set("rights_mode", Some("shielded")).unwrap();
        assert_eq!(hub.rights().unwrap(), RightsMode::Shielded);
    }
    #[tokio::test]
    async fn role_without_access_refuses_sending_and_custom_acp_brain_works() {
        let dir = std::env::temp_dir().join(format!("smidvi-hub-role-{}", random(6)));
        std::fs::create_dir_all(&dir).unwrap();
        let text = format!(
            "listen='127.0.0.1:1'\ndata='{}'\nweb='/w'\nzone='Europe/Amsterdam'\ntrusted_proxy='127.0.0.1'\n[[brain]]\nid='plain'\nname='Plain'\ncommand='true'\n",
            dir.display()
        );
        let config = Config::parse(&text).unwrap();
        let store = Store::open(&dir.join("smidvi.db")).unwrap();
        store.claim("Sam", "$argon2id$x").unwrap();
        store.set("rights_mode", Some("full")).unwrap();
        let hub = Arc::new(Hub::new(config, store).unwrap());
        let a = hub
            .save_agent(Agent {
                name: "One".into(),
                brain: "plain".into(),
                ..Default::default()
            })
            .await
            .unwrap();
        let chat = db(hub.store.chats())
            .unwrap()
            .into_iter()
            .find(|c| c.members.contains(&a.id))
            .unwrap();
        let ok = hub.send("abcdefgh".into(), &chat.id, "hallo".into(), vec![]);
        assert!(ok.is_ok());
        let mut ev = crate::settings::roles(&hub)
            .unwrap()
            .into_iter()
            .find(|r| r.id == crate::settings::ROLE_EVERYONE)
            .unwrap();
        for x in &mut ev.agents {
            if x.agent == a.id {
                x.access = RoleAccess::None;
            }
        }
        crate::settings::save_role(&hub, ev).unwrap();
        let denied = hub
            .send("abcdefgi".into(), &chat.id, "hallo".into(), vec![])
            .unwrap_err();
        assert!(format!("{denied:?}").contains("no access"), "{denied:?}");
        let made = crate::settings::save_acp_agent(
            &hub,
            "d",
            AcpAgent {
                id: "extra".into(),
                name: "Extra".into(),
                command: "true".into(),
                args: vec![],
                description: String::new(),
                at: 0,
                updated: 0,
            },
        )
        .unwrap();
        assert!(made.providers.acp_agents.iter().any(|x| x.id == "extra"));
        assert!(hub.find_brain("extra").is_some());
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[tokio::test]
    async fn revoked_member_app_is_closed_before_stop_and_gets_no_new_events() {
        let dir = std::env::temp_dir().join(format!("smidvi-hub-revoke-{}", random(6)));
        std::fs::create_dir_all(dir.join("files")).unwrap();
        let text = format!(
            "listen='127.0.0.1:1'\ndata='{}'\nweb='/w'\nzone='Europe/Amsterdam'\ntrusted_proxy='127.0.0.1'\n[[brain]]\nid='safe'\nname='Safe'\ncommand='true'\nmember_safe=true\n",
            dir.display()
        );
        let config = Config::parse(&text).unwrap();
        let store = Store::open(&dir.join("smidvi.db")).unwrap();
        store.claim("Sam", "$argon2id$x").unwrap();
        store.set("rights_mode", Some("full")).unwrap();
        let hub = Arc::new(Hub::new(config, store).unwrap());
        hub.store
            .put(&Agent {
                id: "a1".into(),
                name: "Mia".into(),
                brain: "safe".into(),
                ..Default::default()
            })
            .unwrap();
        crate::settings::ensure_agent_in_everyone(&hub, "a1", RoleAccess::Manage).unwrap();
        let rec = crate::members::MemberRecord {
            public: Member {
                id: "m1".into(),
                name: "Gast".into(),
                role: "member".into(),
                owner: false,
                at: 1,
                active: true,
                allowed_agents: Vec::new(),
                full_agents: Vec::new(),
                limits: None,
                updated: 1,
            },
            hash: "x".into(),
        };
        hub.store
            .item_put("member", "m1", &serde_json::to_string(&rec).unwrap())
            .unwrap();
        let member = crate::members::save(
            &hub,
            "d",
            MemberEdit {
                id: "m1".into(),
                name: "Gast".into(),
                role: "member".into(),
                active: true,
                allowed_agents: vec!["a1".into()],
                full_agents: Vec::new(),
                limits: None,
            },
        )
        .await
        .unwrap();
        let chat = db(hub.store.chats())
            .unwrap()
            .into_iter()
            .find(|c| c.people.iter().any(|p| p == "m1"))
            .unwrap();
        let (_, mut rx, stop) = hub.join("dev".into(), Some(member));
        hub.live().publish(Event::Working {
            chat: chat.id.clone(),
            agent: "a1".into(),
            on: true,
        });
        assert!(rx.try_recv().is_ok());
        crate::members::save(
            &hub,
            "d",
            MemberEdit {
                id: "m1".into(),
                name: "Gast".into(),
                role: "member".into(),
                active: true,
                allowed_agents: Vec::new(),
                full_agents: Vec::new(),
                limits: None,
            },
        )
        .await
        .unwrap();
        assert!(*stop.borrow(), "revoked app must be told to stop");
        assert!(
            hub.live().apps.is_empty(),
            "revoked app must lose live access"
        );
        while rx.try_recv().is_ok() {}
        hub.live().publish(Event::Working {
            chat: chat.id.clone(),
            agent: "a1".into(),
            on: true,
        });
        assert!(rx.try_recv().is_err(), "no new event after revoke");

        // A role change closes the old socket as well.
        let m2 = crate::members::save(
            &hub,
            "d",
            MemberEdit {
                id: "m1".into(),
                name: "Gast".into(),
                role: "viewer".into(),
                active: true,
                allowed_agents: vec!["a1".into()],
                full_agents: Vec::new(),
                limits: None,
            },
        )
        .await
        .unwrap();
        let (_, _rx2, stop2) = hub.join("dev2".into(), Some(m2));
        crate::members::save(
            &hub,
            "d",
            MemberEdit {
                id: "m1".into(),
                name: "Gast".into(),
                role: "member".into(),
                active: true,
                allowed_agents: vec!["a1".into()],
                full_agents: Vec::new(),
                limits: None,
            },
        )
        .await
        .unwrap();
        assert!(*stop2.borrow(), "role change must close the old socket");
        assert!(hub.live().apps.is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn rights_per_agent_keep_every_agent_apart_unless_the_owner_says_otherwise() {
        let dir = std::env::temp_dir().join(format!("smidvi-rights-{}", crate::reply::random(8)));
        let config = Config::parse(&format!(
            "listen='127.0.0.1:1'\ndata='{}'\nweb='/w'\nzone='Europe/Amsterdam'\ntrusted_proxy='127.0.0.1'\n[[brain]]\nid='plain'\nname='Plain'\ncommand='true'\n",
            dir.display()
        ))
        .unwrap();
        std::fs::create_dir_all(&config.data).unwrap();
        let store = Store::open(&config.data.join("smidvi.db")).unwrap();
        let hub = Hub::new(config, store).unwrap();
        hub.store.set("rights_mode", Some("full")).unwrap();
        let mut agent = Agent {
            id: "a1".into(),
            brain: "plain".into(),
            ..Default::default()
        };
        hub.store.put(&agent).unwrap();
        // Without the choice, full rights stay what they were.
        assert_eq!(hub.rights_of("a1").unwrap(), RightsMode::Full);
        hub.store.set("per_agent_rights", Some("1")).unwrap();
        assert_eq!(hub.rights_of("a1").unwrap(), RightsMode::Shielded);
        assert_eq!(hub.rights_of("unknown").unwrap(), RightsMode::Shielded);
        assert!(hub.member_chat_safe(&agent, false).is_ok());
        agent.full = true;
        hub.store.put(&agent).unwrap();
        assert_eq!(hub.rights_of("a1").unwrap(), RightsMode::Full);
        assert!(hub.member_chat_safe(&agent, false).is_err());
        assert!(hub.member_chat_safe(&agent, true).is_ok());
        // A shielded Smidvi has no exceptions.
        hub.store.set("rights_mode", Some("shielded")).unwrap();
        assert_eq!(hub.rights_of("a1").unwrap(), RightsMode::Shielded);
        drop(hub);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn member_chat_safety_refuses_unsafe_full_mode_and_keeps_shielded() {
        let dir = std::env::temp_dir().join(format!("smidvi-hub-safe-{}", random(6)));
        std::fs::create_dir_all(dir.join("files")).unwrap();
        let text = format!(
            "listen='127.0.0.1:1'\ndata='{}'\nweb='/w'\nzone='Europe/Amsterdam'\ntrusted_proxy='127.0.0.1'\n[[brain]]\nid='plain'\nname='Plain'\ncommand='true'\n[[brain]]\nid='safe'\nname='Safe'\ncommand='true'\nmember_safe=true\n",
            dir.display()
        );
        let config = Config::parse(&text).unwrap();
        let store = Store::open(&dir.join("smidvi.db")).unwrap();
        store.claim("Sam", "$argon2id$x").unwrap();
        store.set("rights_mode", Some("full")).unwrap();
        let hub = Arc::new(Hub::new(config, store).unwrap());
        let plain = Agent {
            id: "plain1".into(),
            name: "Plain".into(),
            brain: "plain".into(),
            ..Default::default()
        };
        hub.store.put(&plain).unwrap();
        assert!(
            format!("{:?}", hub.member_chat_safe(&plain, false).unwrap_err())
                .contains("member chats are blocked")
        );
        let mut safe = Agent {
            id: "safe1".into(),
            name: "Safe".into(),
            brain: "safe".into(),
            ..Default::default()
        };
        assert!(hub.member_chat_safe(&safe, false).is_ok());
        safe.sudo_mode = SudoMode::Ask;
        assert!(
            format!("{:?}", hub.member_chat_safe(&safe, false).unwrap_err())
                .contains("switch off sudo")
        );
        safe.sudo_mode = SudoMode::Never;
        safe.local_login = true;
        assert!(
            format!("{:?}", hub.member_chat_safe(&safe, false).unwrap_err())
                .contains("local login")
        );
        // Shielded mode uses a separate member computer instead of refusing.
        hub.store.set("rights_mode", Some("shielded")).unwrap();
        assert!(hub.member_chat_safe(&plain, false).is_ok());
        assert_ne!(hub.member_box_key("m1", "a1"), "a1");
        assert!(hub.member_folder("m1", "a1") != hub.folder("a1"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn waiting_task_can_be_reassigned_in_room_and_direct_chat_with_member_checks() {
        let dir = std::env::temp_dir().join(format!("smidvi-hub-reassign-{}", random(6)));
        std::fs::create_dir_all(dir.join("files")).unwrap();
        let text = format!(
            "listen='127.0.0.1:1'\ndata='{}'\nweb='/w'\nzone='Europe/Amsterdam'\ntrusted_proxy='127.0.0.1'\n[[brain]]\nid='plain'\nname='Plain'\ncommand='true'\nmember_safe=true\n",
            dir.display()
        );
        let config = Config::parse(&text).unwrap();
        let store = Store::open(&dir.join("smidvi.db")).unwrap();
        store.claim("Sam", "$argon2id$x").unwrap();
        store.set("rights_mode", Some("full")).unwrap();
        let hub = Arc::new(Hub::new(config, store).unwrap());
        let a1 = Agent {
            id: "a1".into(),
            name: "Alpha".into(),
            brain: "plain".into(),
            ..Default::default()
        };
        let a2 = Agent {
            id: "a2".into(),
            name: "Beta".into(),
            brain: "plain".into(),
            ..Default::default()
        };
        hub.store.put(&a1).unwrap();
        hub.store.put(&a2).unwrap();

        // 1. Room handoff: waiting agent is cleared, target is added to room, and from's seen cursor advances.
        let room = Chat {
            id: "room1".into(),
            kind: ChatKind::Room,
            title: "Team".into(),
            members: vec!["a1".into()],
            ..Default::default()
        };
        hub.store.put(&room).unwrap();
        hub.chat_cache_put(&room);
        let msg = Message {
            id: "m1234567".into(),
            chat: "room1".into(),
            author: Author::Owner,
            at: 100,
            parts: vec![Part::Text("Please help".into())],
            ..Default::default()
        };
        assert!(hub.post(msg).unwrap());
        // Not waiting yet -> refused cleanly.
        assert!(hub.reassign(None, "room1", "a1", "a2").is_err());
        run::waiting(&hub, "room1", "a1", true);
        assert!(
            hub.start_for(None)
                .unwrap()
                .waiting
                .contains(&("room1".into(), "a1".into()))
        );

        let updated = hub.reassign(None, "room1", "a1", "a2").unwrap();
        assert_eq!(updated.id, "room1");
        assert!(updated.members.contains(&"a2".into()));
        assert!(
            !hub.live()
                .waiting
                .iter()
                .any(|(c, a)| c == "room1" && a == "a1")
        );
        assert!(hub.store.session("room1", "a1").unwrap().seen > 0);
        hub.stop("room1", None);

        // 2. Direct chat handoff: waiting message is forwarded to target's direct chat.
        let direct = Chat {
            id: "dir1".into(),
            kind: ChatKind::Direct,
            members: vec!["a1".into()],
            ..Default::default()
        };
        hub.store.put(&direct).unwrap();
        hub.chat_cache_put(&direct);
        let msg2 = Message {
            id: "m2234567".into(),
            chat: "dir1".into(),
            author: Author::Owner,
            at: 200,
            parts: vec![Part::Text("Second question".into())],
            ..Default::default()
        };
        // The running turn has read this one, so it stays where it is.
        assert!(hub.post(msg2).unwrap());
        let (_, read) = hub.store.fresh("dir1", 0, 50).unwrap();
        let running = crate::store::Session {
            brain: "plain".into(),
            id: "s1".into(),
            seen: read,
            told: "t".into(),
        };
        hub.store.set_session("dir1", "a1", &running).unwrap();
        run::waiting(&hub, "dir1", "a1", true);
        assert!(hub.reassign(None, "dir1", "a1", "a2").is_err());
        for (id, text) in [("m3234567", "Third question"), ("m4234567", "And a fourth")] {
            let more = Message {
                id: id.into(),
                chat: "dir1".into(),
                author: Author::Owner,
                at: 300,
                parts: vec![Part::Text(text.into())],
                ..Default::default()
            };
            assert!(hub.post(more).unwrap());
        }
        let target = hub.reassign(None, "dir1", "a1", "a2").unwrap();
        assert_ne!(target.id, "dir1");
        assert_eq!(target.members, vec!["a2".to_string()]);
        let (target_msgs, _) = hub.store.page(&target.id, None, 10).unwrap();
        let said: Vec<String> = target_msgs
            .iter()
            .filter(|m| m.author == Author::Owner)
            .map(|m| m.text())
            .collect();
        assert_eq!(said, ["Third question", "And a fourth"]);
        let kept = hub.store.session("dir1", "a1").unwrap();
        assert!(kept.seen > read);
        assert_eq!((kept.id.as_str(), kept.brain.as_str()), ("s1", "plain"));
        hub.stop(&target.id, None);

        // A handoff must also move more than one page of waiting messages.
        let many = Chat {
            id: "dir-many".into(),
            kind: ChatKind::Direct,
            members: vec!["a1".into()],
            ..Default::default()
        };
        hub.store.put(&many).unwrap();
        hub.chat_cache_put(&many);
        for n in 0..51 {
            let message = Message {
                id: format!("b{n:07}"),
                chat: "dir-many".into(),
                author: Author::Owner,
                at: 400,
                parts: vec![Part::Text(format!("Bulk {n}"))],
                ..Default::default()
            };
            assert!(hub.post(message).unwrap());
        }
        run::waiting(&hub, "dir-many", "a1", true);
        let bulk_target = hub.reassign(None, "dir-many", "a1", "a2").unwrap();
        let (bulk_messages, _) = hub.store.page(&bulk_target.id, None, 200).unwrap();
        let moved = bulk_messages
            .iter()
            .filter(|m| m.text().starts_with("Bulk "))
            .count();
        assert_eq!(moved, 51);
        hub.stop(&bulk_target.id, None);

        // 3. Viewer and member without access to target agent are rejected by check_ask.
        let viewer = Member {
            id: "v1".into(),
            name: "Viewer".into(),
            role: "viewer".into(),
            active: true,
            allowed_agents: vec!["a1".into(), "a2".into()],
            ..Default::default()
        };
        let member = Member {
            id: "m1".into(),
            name: "Member".into(),
            role: "member".into(),
            active: true,
            allowed_agents: vec!["a1".into()],
            ..Default::default()
        };
        let mchat = Chat {
            id: "mdir1".into(),
            kind: ChatKind::Direct,
            members: vec!["a1".into()],
            people: vec!["m1".into()],
            ..Default::default()
        };
        hub.store.put(&mchat).unwrap();
        hub.chat_cache_put(&mchat);
        let ask_reassign = Ask::Reassign {
            chat: "mdir1".into(),
            from: "a1".into(),
            to: "a2".into(),
        };
        assert!(hub.check_ask(Some(&viewer), &ask_reassign).is_err());
        assert!(hub.check_ask(Some(&member), &ask_reassign).is_err());

        drop(hub);
        let _ = std::fs::remove_dir_all(dir);
    }
}
