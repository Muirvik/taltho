//! What the app knows. Everything on the screen follows from this, and only `hear` and
//! `begin` change it with what the server says.

use leptos::prelude::*;
use leptos::task::spawn_local;
use smidvi_shared::*;

use crate::line::ask;
use crate::words;

pub(crate) fn notify_web(name: &str) {
    if let Ok(e) = web_sys::Event::new(name) {
        let _ = window().dispatch_event(&e);
    }
}

// Only send routing data, never message or approval text.
fn alert_web(kind: &str, chat: &str, agent: &str) -> bool {
    if let Ok(e) = web_sys::Event::new("smidvi-alert") {
        for (k, v) in [("category", kind), ("chat", chat), ("agent", agent)] {
            let _ = js_sys::Reflect::set(&e, &k.into(), &v.into());
        }
        let _ = window().dispatch_event(&e);
        return js_sys::Reflect::get(&e, &"allowDesktop".into())
            .ok()
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
    }
    false
}

/// Where in the app someone is. The address bar says the same.
#[derive(Clone, Debug, PartialEq)]
pub enum Place {
    Home,
    Chat(String),
    /// Empty for a new one.
    Agent(String),
    Room(String),
    Routines,
    Routine(String),
    Memory,
    Search,
    Settings,
    Devices,
    Accounts,
    /// Signing in another device.
    Pair,
    Vault,
    Ssh,
    Files,
    Skills,
    Members,
    /// A page that is made outside Leptos, by its name in the address.
    View(&'static str),
}

/// The pages of `smidvi-page`, with their titles.
pub const VIEWS: [(&str, &str, &str); 9] = [
    ("threads", "Threads", "Threads"),
    ("email", "E-mail", "Email"),
    ("planning", "Planning", "Schedule"),
    ("workflows", "Werkstromen", "Workflows"),
    ("dashboard", "Dashboard", "Dashboard"),
    ("marketplace", "Marktplaats", "Marketplace"),
    ("usage", "Gebruik", "Usage"),
    ("computers", "Computers", "Computers"),
    ("about", "Over Smidvi", "About Smidvi"),
];

impl Place {
    pub fn read(path: &str) -> Place {
        let mut parts = path.trim_matches('/').splitn(2, '/');
        let (first, id) = (
            parts.next().unwrap_or(""),
            parts.next().unwrap_or("").to_string(),
        );
        let id = if id == "new" { String::new() } else { id };
        match first {
            "chat" if !id.is_empty() => Place::Chat(id),
            "agent" => Place::Agent(id),
            "room" => Place::Room(id),
            "routines" => Place::Routines,
            "routine" => Place::Routine(id),
            "memory" => Place::Memory,
            "search" => Place::Search,
            "settings" if id == "device" => Place::Devices,
            "settings" if id == "members" => Place::Members,
            "settings" => Place::Settings,
            "accounts" => Place::Accounts,
            "pair" => Place::Pair,
            "vault" => Place::Vault,
            "ssh" => Place::Ssh,
            "files" => Place::Files,
            "skills" => Place::Skills,
            _ => VIEWS
                .iter()
                .find(|v| v.0 == first)
                .map_or(Place::Home, |v| Place::View(v.0)),
        }
    }

    pub fn path(&self) -> String {
        let one =
            |kind: &str, id: &str| format!("/{kind}/{}", if id.is_empty() { "new" } else { id });
        match self {
            Place::Home => "/".into(),
            Place::Chat(id) => one("chat", id),
            Place::Agent(id) => one("agent", id),
            Place::Room(id) => one("room", id),
            Place::Routine(id) => one("routine", id),
            Place::Routines => "/routines".into(),
            Place::Memory => "/memory".into(),
            Place::Search => "/search".into(),
            Place::Devices => "/settings/device".into(),
            Place::Settings => "/settings".into(),
            Place::Accounts => "/accounts".into(),
            Place::Pair => "/pair".into(),
            Place::Vault => "/vault".into(),
            Place::Ssh => "/ssh".into(),
            Place::Files => "/files".into(),
            Place::Skills => "/skills".into(),
            Place::Members => "/settings/members".into(),
            Place::View(name) => format!("/{name}"),
        }
    }
}

/// One message on the screen. Every part changes by itself, so that a word that is added
/// redraws one paragraph and not the conversation.
#[derive(Clone)]
pub struct Row {
    pub id: String,
    /// The message without its parts.
    pub head: ArcRwSignal<Message>,
    pub parts: ArcRwSignal<Vec<ArcRwSignal<Part>>>,
}

impl Row {
    fn new(m: Message) -> Row {
        let row = Row {
            id: m.id.clone(),
            head: ArcRwSignal::default(),
            parts: ArcRwSignal::default(),
        };
        row.set(m);
        row
    }

    fn set(&self, mut m: Message) {
        let new = std::mem::take(&mut m.parts);
        self.head.maybe_update(|h| {
            let changed = *h != m;
            *h = m;
            changed
        });
        let old = self.parts.get_untracked();
        for (o, n) in old.iter().zip(&new) {
            o.maybe_update(|o| {
                let changed = o != n;
                if changed {
                    *o = n.clone();
                }
                changed
            });
        }
        if old.len() != new.len() {
            self.parts.update(|p| {
                p.truncate(new.len());
                p.extend(new.into_iter().skip(old.len()).map(ArcRwSignal::new));
            });
        }
    }

    pub fn notices(&self) -> Vec<String> {
        let parts = self.parts.get_untracked();
        let notices = parts.iter().filter_map(|p| match p.get_untracked() {
            Part::Notice { text, .. } => Some(text),
            _ => None,
        });
        notices.collect()
    }

    pub fn text(&self) -> String {
        Message {
            parts: self
                .parts
                .get_untracked()
                .iter()
                .map(|p| p.get_untracked())
                .collect(),
            ..Default::default()
        }
        .text()
    }
}

/// Something that was sent, but not taken by the server yet.
#[derive(Clone, PartialEq)]
pub struct Letter {
    pub id: String,
    pub chat: String,
    pub text: String,
    pub files: Vec<File>,
}

#[derive(Clone, Copy)]
pub struct Smidvi {
    pub place: RwSignal<Place>,
    /// The first answer of the server is in.
    pub ready: RwSignal<bool>,
    pub online: RwSignal<bool>,
    /// The parts of `Start` that never change while the app is open.
    pub about: RwSignal<Start>,
    /// Whether AI programs are shielded or run with full rights.
    pub rights: RwSignal<RightsMode>,
    /// Each agent has its own computer unless it has full rights itself.
    pub per_agent: RwSignal<bool>,
    pub agents: RwSignal<Vec<Agent>>,
    pub chats: RwSignal<Vec<Chat>>,
    pub brains: RwSignal<Vec<Brain>>,
    pub agent_defaults: RwSignal<(String, String, String)>,
    pub server_identity: RwSignal<(String, String)>,
    pub routines: RwSignal<Vec<Routine>>,
    pub skills: RwSignal<Vec<SkillInfo>>,
    pub proposals: RwSignal<Vec<SkillProposal>>,
    pub push: RwSignal<PushState>,
    pub questions: RwSignal<Vec<Question>>,
    pub accounts: RwSignal<Vec<Account>>,
    pub ssh_servers: RwSignal<Vec<SshServer>>,
    pub secrets: RwSignal<Vec<Secret>>,
    pub working: RwSignal<Vec<(String, String)>>,
    pub waiting: RwSignal<Vec<(String, String)>>,
    /// The chat on the screen, and its messages.
    pub open: RwSignal<String>,
    pub rows: RwSignal<Vec<Row>>,
    pub loaded: RwSignal<bool>,
    pub more: RwSignal<bool>,
    pub letters: RwSignal<Vec<Letter>>,
    /// The message that a search leads to, until the chat has shown it.
    pub goal: RwSignal<String>,
    /// The AI account that the next new agent starts with, chosen on the accounts page.
    pub begin_with: RwSignal<String>,
    /// The main agent that the next new sub-agent belongs to, chosen on the agent page.
    pub begin_parent: RwSignal<String>,
    /// A short word at the bottom of the screen.
    pub toast: RwSignal<String>,
    /// The menu of the owner, and how many changes to it are still on their way.
    pub menu: RwSignal<Menu>,
    menu_waits: RwSignal<u32>,
}

pub fn smidvi() -> Smidvi {
    expect_context()
}

fn put<T: Clone + PartialEq + Send + Sync + 'static>(
    list: RwSignal<Vec<T>>,
    one: T,
    same: impl Fn(&T) -> bool,
) {
    list.maybe_update(|l| match l.iter_mut().find(|o| same(o)) {
        Some(o) if *o == one => false,
        Some(o) => {
            *o = one;
            true
        }
        None => {
            l.push(one);
            true
        }
    });
}

impl Smidvi {
    pub fn new() -> Smidvi {
        let path = window().location().pathname().unwrap_or_default();
        Smidvi {
            place: RwSignal::new(Place::read(&path)),
            ready: RwSignal::default(),
            online: RwSignal::default(),
            about: RwSignal::default(),
            rights: RwSignal::default(),
            per_agent: RwSignal::default(),
            agents: RwSignal::default(),
            chats: RwSignal::default(),
            brains: RwSignal::default(),
            agent_defaults: RwSignal::default(),
            server_identity: RwSignal::default(),
            routines: RwSignal::default(),
            skills: RwSignal::default(),
            proposals: RwSignal::default(),
            push: RwSignal::default(),
            questions: RwSignal::default(),
            accounts: RwSignal::default(),
            ssh_servers: RwSignal::default(),
            secrets: RwSignal::default(),
            working: RwSignal::default(),
            waiting: RwSignal::default(),
            open: RwSignal::default(),
            rows: RwSignal::default(),
            loaded: RwSignal::default(),
            more: RwSignal::default(),
            letters: RwSignal::default(),
            goal: RwSignal::default(),
            begin_with: RwSignal::default(),
            begin_parent: RwSignal::default(),
            toast: RwSignal::default(),
            menu: RwSignal::default(),
            menu_waits: RwSignal::default(),
        }
    }

    pub fn member(self) -> bool {
        self.about.with_untracked(|s| s.member.is_some())
    }

    pub fn viewer(self) -> bool {
        self.about
            .with_untracked(|s| s.member.as_ref().is_some_and(|m| m.role == "viewer"))
    }

    pub fn allowed_page(self, place: Place) -> Place {
        if self.member()
            && !matches!(
                &place,
                Place::Home | Place::Devices | Place::Chat(_) | Place::View("about")
            )
        {
            return Place::Home;
        }
        place
    }

    pub fn go(self, place: Place) {
        let place = self.allowed_page(place);
        if self.place.get_untracked() != place {
            let _ = window().history().and_then(|h| {
                h.push_state_with_url(&wasm_bindgen::JsValue::NULL, "", Some(&place.path()))
            });
            self.place.set(place);
        }
    }

    /// Opens a page by its address, for parts that are not a place of their own.
    pub fn go_path(self, path: &str) {
        let _ = window()
            .history()
            .and_then(|h| h.push_state_with_url(&wasm_bindgen::JsValue::NULL, "", Some(path)));
        self.place.set(self.allowed_page(Place::read(path)));
    }

    /// What the server knows, unless this screen is already further.
    fn take_menu(self, menu: Menu) {
        if self.menu_waits.get_untracked() == 0 && self.menu.with_untracked(|m| *m != menu) {
            self.menu.set(menu);
        }
    }

    /// Changes the menu here at once, and then on every device.
    pub fn keep_menu(self, menu: Menu) {
        let menu = menu.tidy();
        let old = self.menu.get_untracked();
        if menu == old {
            return;
        }
        self.menu.set(menu.clone());
        self.menu_waits.update(|n| *n += 1);
        spawn_local(async move {
            let kept = self.ask(Ask::SaveMenu(menu.clone())).await.is_some();
            self.menu_waits.update(|n| *n -= 1);
            // Not kept: back to how it was, unless there is a newer change.
            if !kept && self.menu.with_untracked(|m| *m == menu) {
                self.menu.set(old);
            }
        });
    }

    pub fn say(self, text: impl Into<String>) {
        self.toast.set(text.into());
    }

    /// Asks something and says it when that fails.
    pub async fn ask(self, what: Ask) -> Option<Answer> {
        match ask(what).await {
            Ok(a) => Some(a),
            Err(why) => {
                self.say(words::fault(&why));
                None
            }
        }
    }

    pub fn tell(self, what: Ask) {
        spawn_local(async move {
            self.ask(what).await;
        });
    }

    /// Does something once, however often it is asked while it is still going on.
    pub fn once(self, busy: RwSignal<bool>, work: impl Future<Output = ()> + 'static) {
        if !busy.get_untracked() {
            busy.set(true);
            spawn_local(async move {
                work.await;
                busy.try_set(false);
            });
        }
    }

    pub fn agent(self, id: &str) -> Option<Agent> {
        self.agents.with(|l| l.iter().find(|a| a.id == id).cloned())
    }

    pub fn chat(self, id: &str) -> Option<Chat> {
        self.chats.with(|l| l.iter().find(|c| c.id == id).cloned())
    }

    pub fn title(self, c: &Chat) -> String {
        if c.kind == ChatKind::Direct || c.title.is_empty() {
            c.members
                .first()
                .and_then(|m| self.agent(m))
                .map(|a| a.name)
                .unwrap_or_default()
        } else {
            c.title.clone()
        }
    }

    /// The connection is there: get everything, then catch up with the open chat.
    pub async fn begin(self) {
        let Ok(Answer::Start(s)) = ask(Ask::Start).await else {
            return;
        };
        if s.version != env!("CARGO_PKG_VERSION") {
            crate::reload_once("update");
        }
        let mut s = *s;
        // Never reuse drafts, queues or visible history across identities or grant changes.
        if self.ready.get_untracked()
            && (self
                .about
                .with_untracked(|old| old.member != s.member || old.owner != s.owner)
                || (s.member.is_some()
                    && self.chats.with_untracked(|old| {
                        old.iter()
                            .any(|c| !s.chats.iter().any(|new| new.id == c.id))
                    })))
        {
            crate::line::end_session();
            let _ = window().location().reload();
            return;
        }
        self.agents.set(std::mem::take(&mut s.agents));
        self.chats.set(std::mem::take(&mut s.chats));
        self.brains.set(std::mem::take(&mut s.brains));
        self.routines.set(std::mem::take(&mut s.routines));
        self.skills.set(std::mem::take(&mut s.skills));
        self.proposals.set(std::mem::take(&mut s.skill_proposals));
        self.questions.set(std::mem::take(&mut s.questions));
        self.working.set(std::mem::take(&mut s.working));
        self.waiting.set(std::mem::take(&mut s.waiting));
        self.rights.set(s.rights);
        self.per_agent.set(s.per_agent);
        self.take_menu(std::mem::take(&mut s.menu));
        self.about.set(s);
        self.place
            .set(self.allowed_page(self.place.get_untracked()));
        self.online.set(true);
        self.ready.set(true);
        notify_web(if self.member() {
            "smidvi-member"
        } else {
            "smidvi-ready"
        });
        self.load().await;
        if !self.member() {
            if let Ok(Answer::Accounts(list)) = ask(Ask::Accounts).await {
                self.accounts.set(list);
            }
            if let Ok(Answer::SshServers(list)) = ask(Ask::SshServers).await {
                self.ssh_servers.set(list);
            }
        }
        if let Ok(Answer::PushState(p)) = ask(Ask::PushState).await {
            self.push.set(p);
        }
        for letter in self.letters.get_untracked() {
            self.post(letter);
        }
    }

    /// Reads the newest messages of the open chat.
    pub async fn load(self) {
        let chat = self.open.get_untracked();
        if chat.is_empty() {
            return;
        }
        // Until the answer is here, every event about this chat is in that answer too.
        self.loaded.set(false);
        let Ok(Answer::Messages { list, more }) = ask(Ask::Messages {
            chat: chat.clone(),
            before: None,
        })
        .await
        else {
            return;
        };
        if self.open.get_untracked() != chat {
            return;
        }
        let old = self.rows.get_untracked();
        let mut rows: Vec<Row> = list.into_iter().map(|m| self.row(&old, m)).collect();
        // Older pages that were open stay, when they join up with the new one.
        let joined = rows
            .first()
            .and_then(|r| old.iter().position(|o| o.id == r.id));
        if let Some(n) = joined.filter(|n| *n > 0) {
            rows.splice(0..0, old[..n].iter().cloned());
        } else {
            self.more.set(more);
        }
        self.rows.set(rows);
        self.loaded.set(true);
        self.forget_letters();
        self.read();
    }

    fn row(self, old: &[Row], m: Message) -> Row {
        match old.iter().find(|r| r.id == m.id) {
            Some(r) => {
                r.set(m);
                r.clone()
            }
            None => Row::new(m),
        }
    }

    /// Adds the page before the first message. `hold` runs just before that, and what it
    /// gives just after, so that the screen can stay where it is.
    pub async fn earlier<F: FnOnce()>(self, hold: impl FnOnce() -> F) {
        let chat = self.open.get_untracked();
        let Some(before) = self
            .rows
            .with_untracked(|r| r.first().map(|r| r.head.with_untracked(|h| h.seq)))
        else {
            return;
        };
        let Some(Answer::Messages { list, more }) = self
            .ask(Ask::Messages {
                chat: chat.clone(),
                before: Some(before),
            })
            .await
        else {
            return;
        };
        let still = self.rows.with_untracked(|r| {
            r.first()
                .is_some_and(|r| r.head.with_untracked(|h| h.seq == before))
        });
        if self.open.get_untracked() == chat && still {
            self.more.set(more);
            let settle = hold();
            self.rows
                .update(|r| drop(r.splice(0..0, list.into_iter().map(Row::new))));
            leptos::task::tick().await;
            settle();
        }
    }

    /// The person sees the open chat, so nothing in it is new any more.
    pub fn read(self) {
        let id = self.open.get_untracked();
        let seen = document().visibility_state() == web_sys::VisibilityState::Visible;
        let new = self
            .chats
            .with_untracked(|l| l.iter().any(|c| c.id == id && c.unread > 0));
        if seen && new && matches!(self.place.get_untracked(), Place::Chat(p) if p == id) {
            spawn_local(async move { drop(ask(Ask::Read { chat: id }).await) });
        }
    }

    /// Sends a message. It is on the screen at once, and goes out when there is a line.
    pub fn post(self, letter: Letter) {
        put(self.letters, letter.clone(), |l| l.id == letter.id);
        spawn_local(async move {
            let Letter {
                id,
                chat,
                text,
                files,
            } = letter.clone();
            match ask(Ask::Send {
                id: id.clone(),
                chat,
                text,
                files,
            })
            .await
            {
                Err(Fault::Other(t)) if t == "offline" => {}
                Err(why) => {
                    self.letters.update(|l| l.retain(|l| l.id != id));
                    self.say(words::fault(&why));
                }
                // The message itself takes its place. In another chat there is nothing to wait for.
                Ok(_) if self.open.get_untracked() != letter.chat => {
                    self.letters.update(|l| l.retain(|l| l.id != id))
                }
                Ok(_) => {}
            }
        });
    }

    fn forget_letters(self) {
        self.letters.maybe_update(|l| {
            let before = l.len();
            self.rows
                .with_untracked(|rows| l.retain(|l| !rows.iter().any(|r| r.id == l.id)));
            l.len() != before
        });
    }

    fn part(self, chat: &str, message: &str, f: impl FnOnce(&Row) -> bool) {
        if !self.loaded.get_untracked() || self.open.with_untracked(|o| o != chat) {
            return;
        }
        let row = self
            .rows
            .with_untracked(|rows| rows.iter().rev().find(|r| r.id == message).cloned());
        // Something was missed. The server has it all.
        if row.is_none_or(|r| !f(&r)) {
            spawn_local(self.load());
        }
    }

    // Only the signed-in socket supplies notifications. Never read a different
    // conversation from the UI or from a local server database.
    fn desktop_notice(self, kind: &str, chat: &str, agent: &str, preview: Option<&str>) {
        if !crate::pages::in_desktop()
            || !self.ready.get_untracked()
            || !self.online.get_untracked()
        {
            return;
        }
        let member = self.member();
        if !self.chats.with_untracked(|chats| {
            chats
                .iter()
                .any(|c| c.id == chat && (member || c.people.is_empty()))
        }) {
            return;
        }
        let name = self.agents.with_untracked(|agents| {
            agents
                .iter()
                .find(|a| a.id == agent)
                .map(|a| a.name.clone())
                .unwrap_or_default()
        });
        let encode = |v: &str| String::from(js_sys::encode_uri_component(v));
        let mut path = format!(
            "{kind}?chat={}&name={}&lang={}",
            encode(chat),
            encode(&name),
            words::language()
        );
        if !member
            && crate::pages::desktop_notify_text()
            && let Some(text) = preview
        {
            path.push_str("#text=");
            path.push_str(&encode(&text.chars().take(300).collect::<String>()));
        }
        crate::pages::desktop_action(&path);
    }

    pub fn hear(self, event: Event) {
        match event {
            Event::Agent(a) => {
                let id = a.id.clone();
                put(self.agents, a, |o| o.id == id);
            }
            Event::AgentGone { id } => self.agents.update(|l| l.retain(|a| a.id != id)),
            Event::Chat(c) => {
                let id = c.id.clone();
                put(self.chats, c, |o| o.id == id);
                self.read();
            }
            Event::ChatGone { id } => {
                self.chats.update(|l| l.retain(|c| c.id != id));
                if self.place.get_untracked() == Place::Chat(id) {
                    self.go(Place::Home);
                }
            }
            Event::Message(m) => {
                if let Author::Agent(agent) = &m.author {
                    if m.state == MessageState::Failed {
                        alert_web("failures", &m.chat, agent);
                    } else if m.state == MessageState::Done {
                        let thread = self.chats.with_untracked(|chats| {
                            chats
                                .iter()
                                .any(|c| c.id == m.chat && c.kind == ChatKind::Thread)
                        });
                        if alert_web(
                            if thread { "thread_replies" } else { "answers" },
                            &m.chat,
                            agent,
                        ) {
                            self.desktop_notice(
                                "answer",
                                &m.chat,
                                agent,
                                m.parts.iter().find_map(|part| match part {
                                    Part::Text(text) => Some(text.as_str()),
                                    _ => None,
                                }),
                            );
                        }
                    }
                }
                if !self.loaded.get_untracked() || self.open.with_untracked(|o| *o != m.chat) {
                    return;
                }
                let known = self
                    .rows
                    .with_untracked(|rows| rows.iter().find(|r| r.id == m.id).cloned());
                match known {
                    Some(r) => r.set(m),
                    None => {
                        self.rows.update(|rows| rows.push(Row::new(m)));
                        self.forget_letters();
                    }
                }
            }
            Event::Part {
                chat,
                message,
                at,
                part,
            } => self.part(&chat, &message, |row| {
                let parts = row.parts.get_untracked();
                match parts.get(at) {
                    Some(p) => p.set(part),
                    None if at == parts.len() => {
                        row.parts.update(|p| p.push(ArcRwSignal::new(part)))
                    }
                    None => return false,
                }
                true
            }),
            Event::More {
                chat,
                message,
                at,
                from,
                text,
            } => self.part(&chat, &message, |row| {
                let Some(p) = row.parts.with_untracked(|p| p.get(at).cloned()) else {
                    return false;
                };
                let mut fits = true;
                p.maybe_update(|p| match p {
                    Part::Text(have) | Part::Thought(have) => {
                        fits = have.len() >= from;
                        // Longer means that this piece came with the whole message already.
                        let new = have.len() == from;
                        if new {
                            have.push_str(&text);
                        }
                        new
                    }
                    _ => {
                        fits = false;
                        false
                    }
                });
                fits
            }),
            Event::Working { chat, agent, on } => self.working.update(|l| {
                l.retain(|(c, a)| !(c == &chat && a == &agent));
                if on {
                    l.push((chat, agent));
                }
            }),
            Event::Waiting { chat, agent, on } => self.waiting.update(|l| {
                l.retain(|(c, a)| !(c == &chat && a == &agent));
                if on {
                    l.push((chat, agent));
                }
            }),
            Event::Question(q) => {
                let category = match q.kind {
                    QuestionKind::Choice => "questions",
                    QuestionKind::Confirm => "approvals",
                };
                if alert_web(category, &q.chat, &q.agent) {
                    self.desktop_notice("question", &q.chat, &q.agent, None);
                }
                let id = q.id.clone();
                put(self.questions, q, |o| o.id == id);
            }
            Event::QuestionGone { id } => self.questions.update(|l| l.retain(|q| q.id != id)),
            Event::Routine(r) => {
                let id = r.id.clone();
                put(self.routines, r, |o| o.id == id);
            }
            Event::RoutineGone { id } => self.routines.update(|l| l.retain(|r| r.id != id)),
            Event::Brain(b) => {
                let id = b.id.clone();
                put(self.brains, b, |o| o.id == id);
            }
            Event::Rights { mode } => self.rights.set(mode),
            Event::PerAgent { on } => self.per_agent.set(on),
            Event::Menu(menu) => self.take_menu(menu),
            Event::Account(a) => {
                let id = a.id.clone();
                put(self.accounts, a, |o| o.id == id);
            }
            Event::AccountGone { id } => self.accounts.update(|l| l.retain(|a| a.id != id)),
            Event::SshServer(s) => {
                let id = s.id.clone();
                put(self.ssh_servers, s, |o| o.id == id);
            }
            Event::SshServerGone { id } => self.ssh_servers.update(|l| l.retain(|s| s.id != id)),
            Event::Secret(s) => {
                let id = s.id.clone();
                put(self.secrets, s, |o| o.id == id);
            }
            Event::SecretGone { id } => self.secrets.update(|l| l.retain(|s| s.id != id)),
            Event::Skill(skill) => {
                let id = skill.id.clone();
                put(self.skills, skill, |o| o.id == id);
            }
            Event::SkillGone { id } => self.skills.update(|l| l.retain(|s| s.id != id)),
            Event::SkillProposal(p) => {
                let id = p.id.clone();
                put(self.proposals, p, |o| o.id == id);
            }
            Event::SkillProposalGone { id } => self.proposals.update(|l| l.retain(|p| p.id != id)),
            Event::FileGone { .. } => {}
        }
    }
}
