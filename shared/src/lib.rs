//! Every message between the server and the web app. Both are built from this file,
//! so a change that one side forgets does not compile.

use std::collections::BTreeMap;

use serde::ser::SerializeStruct;
use serde::{Deserialize, Serialize};
use serde_json::Value;

mod persona;
pub use persona::{STARTERS, Starter};

/// The account of an agent that takes any free account of its service.
pub const POOL: &str = "pool";

/// The longest text of a character, in bytes.
pub const VOICE_MOST: usize = 8_000;

/// Milliseconds since 1970.
pub type Time = i64;
/// The chosen settings of a brain: setting id to value.
pub type Options = BTreeMap<String, Value>;

macro_rules! data {
    ($($(#[$m:meta])* $name:ident { $($(#[$fm:meta])* $field:ident: $t:ty),* $(,)? })*) => {$(
        $(#[$m])*
        #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
        #[serde(default)]
        pub struct $name { $($(#[$fm])* pub $field: $t),* }
    )*};
}

macro_rules! choice {
    ($($(#[$m:meta])* $name:ident { $first:ident $(, $other:ident)* $(,)? })*) => {$(
        $(#[$m])*
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
        #[serde(rename_all = "snake_case")]
        pub enum $name { #[default] $first $(, $other)* }
    )*};
}

choice! {
    /// How much an AI program may reach on the computer where Smidvi runs.
    RightsMode { Shielded, Full }
    /// The AI services that can have a login or key in Smidvi.
    Service { Claude, Codex, Antigravity, Opencode, Qwen, QwenTokenPlan }
    AccountKind { Login, Key }
    AccountStatus { Connected, Pending, Problem }
    /// What kind of card an agent asks the owner to answer.
    QuestionKind { Choice, Confirm }
    /// How much sudo an agent may use on the real computer.
    SudoMode { Never, Ask, Always }
    /// What an agent looks like. Auto follows from its id. The drawings are in web/src/art.rs.
    Figure { Auto, Bot, Cloud, Mushroom, Sprout, Jelly, Crystal, Cat, Ghost, Star, Flame, IceCream, Planet }
    /// Hats that came later. They have a field of their own, because version 0.5 cannot read
    /// an agent with an accessory that it does not know.
    Hat { None, Cowboy }
    /// What the face of an agent wears. The drawings are in web/src/art.rs.
    Accessory { None, Glasses, Shades, Headphones, Cap, Beanie, TopHat, Crown, Wizard, BowTie, Flower }
    /// What an agent may do without asking first.
    Trust { Ask, Allow }
    ChatKind { Direct, Room, Thread }
    /// Which account of a pool a new chat starts with.
    PoolOrder { Spread, InOrder }
    /// How long an AI keeps the start of a conversation ready for the next turn.
    PromptCache { Default, Short, Long }
    RunState { Working, Waiting, Done, Failed, Stopped }
    MailAction { Read, Unread, Trash }
    MessageState { Done, Working, Stopped, Failed }
    ToolState { Pending, Working, Done, Failed }
    Level { Info, Warning, Error }
    RoleAccess { None, Chat, Manage }
    AnswerStyle { Natural, Classic }
    SkillLearning { Ask, Off, Auto }
    SendKey { Enter, CtrlEnter }
    ChatSort { UnreadFirst, Recent, Manual }
    BubbleStyle { Full, Tint, Off }
    ThemeChoice { System, Light, Dark }
    SizeChoice { Normal, Small, Large }
    SpacingChoice { Normal, Tight, Wide }
    /// How often an agent may joke.
    Humor { None, Some, Lots }
    WidthChoice { Standard, Narrow, Wide }
    ExternalDesktop { Nobody, Admins, All }
    VaultKind { ApiKey, Login, Card, Contact, Crypto }
}

/// The chosen language of one device. New settings start in English.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LanguageChoice {
    System,
    De,
    Fr,
    Es,
    Nl,
    #[default]
    En,
}

/// How an existing encrypted vault field is changed when an item is saved.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SecretChange {
    #[default]
    Keep,
    Replace(String),
    Remove,
}

data! {
    /// One model choice for an agent: its brain, settings and optional account.
    AgentModel {
        brain: String,
        options: Options,
        account: Option<String>,
        local_login: bool,
    }
    /// Who an agent is in a conversation. Empty changes nothing.
    Persona {
        /// How it talks and what it cares about, in the owner's own words.
        voice: String,
        /// It says so when it disagrees, with a reason and another way.
        candid: bool,
        humor: Humor,
        /// It remembers decisions, corrections and lasting preferences by itself.
        grow: bool,
    }
    Agent {
        id: String,
        name: String,
        color: String,
        /// A soft light in its own colour around the face.
        glow: bool,
        figure: Figure,
        accessory: Accessory,
        /// Takes the place of the accessory.
        hat: Hat,
        /// One line about what this agent is for.
        role: String,
        persona: Persona,
        instructions: String,
        brain: String,
        options: Options,
        trust: Trust,
        /// In shielded mode: whether this agent may reach the local network.
        network: bool,
        /// Missing on older clients. A save without limits preserves existing choices.
        limits: Option<AgentLimits>,
        /// The AI account this agent uses for its brain, when chosen.
        account: Option<String>,
        /// In full mode: use the login that already exists on this computer.
        local_login: bool,
        /// Sudo on the real computer, only with full rights.
        sudo_mode: SudoMode,
        /// On a server with rights per agent: this agent works outside its own computer.
        full: bool,
        /// The main agent this subagent belongs to, when set.
        parent: Option<String>,
        /// Ordered backup models tried when the primary model fails.
        fallbacks: Vec<AgentModel>,
        at: Time,
    }
    Chat {
        id: String,
        kind: ChatKind,
        title: String,
        /// Agents in it. The first one answers when nobody is named.
        members: Vec<String>,
        /// The chat a thread was started from.
        parent: Option<String>,
        /// Brain settings for this chat only, on top of the agent's own.
        options: Options,
        at: Time,
        unread: u32,
        archived: bool,
        last: String,
        /// Member accounts that may see this chat. Empty means the owner only.
        people: Vec<String>,
        /// What the person may want to say next, as the AI guesses it.
        suggestion: String,
    }
    Message {
        id: String,
        seq: i64,
        chat: String,
        author: Author,
        at: Time,
        state: MessageState,
        parts: Vec<Part>,
    }
    Tool {
        id: String,
        title: String,
        kind: String,
        state: ToolState,
        input: String,
        output: String,
    }
    File {
        id: String,
        name: String,
        mime: String,
        size: u64,
    }
    /// One file in the overview, with the chat and agent where it was sent.
    FileEntry {
        file: File,
        at: Time,
        chat: Option<String>,
        chat_title: String,
        agent: Option<String>,
        message: Option<String>,
    }
    Step { text: String, state: ToolState }
    /// A brain that asks the person before it goes on.
    Question {
        id: String,
        chat: String,
        agent: String,
        title: String,
        detail: String,
        choices: Vec<Choice>,
        kind: QuestionKind,
    }
    Choice { id: String, name: String, kind: String }
    /// One SSH server that agents may use, without any private key.
    SshServer {
        id: String,
        name: String,
        host: String,
        port: u16,
        user: String,
        /// The pinned public host key of the server, as `type base64`.
        host_key: String,
        /// The SHA256 fingerprint of `host_key`, for the owner to check.
        fingerprint: String,
        /// Agents that may use this server.
        agents: Vec<String>,
        /// Whether the host key was checked against the server or its fingerprint confirmed.
        verified: bool,
        at: Time,
        updated: Time,
    }
    /// The public SSH key of one agent. The private key never leaves the vault.
    SshAgentKey {
        agent: String,
        public: String,
        fingerprint: String,
        at: Time,
    }
    /// A freshly read host key, before the owner pins it.
    SshHostKey {
        host: String,
        port: u16,
        host_key: String,
        fingerprint: String,
    }
    Brain {
        id: String,
        name: String,
        settings: Vec<Setting>,
        /// Why it could not start, when that is known.
        problem: String,
    }
    Setting {
        id: String,
        name: String,
        description: String,
        category: String,
        value: Value,
        /// Empty for a switch.
        choices: Vec<SettingChoice>,
    }
    SettingChoice { value: String, name: String, description: String, group: String }
    Memory {
        id: String,
        /// Whose memory it is. Without one, every agent reads it.
        agent: Option<String>,
        text: String,
        at: Time,
    }
    Routine {
        id: String,
        name: String,
        agent: String,
        prompt: String,
        when: When,
        on: bool,
        next: Option<Time>,
        last: Option<Time>,
        /// The chat with its answers.
        chat: Option<String>,
        /// The secret end of its web address, for a routine that is called.
        hook: Option<String>,
    }
    /// A saved skill without its text: enough for lists and an agent's page.
    SkillInfo {
        id: String,
        name: String,
        description: String,
        /// Whether the owner turned it on.
        on: bool,
        /// True when every agent may use it, false for only `agents`.
        all_agents: bool,
        agents: Vec<String>,
        at: Time,
        updated: Time,
    }
    /// A reusable way of working, with its Markdown text.
    Skill {
        id: String,
        name: String,
        description: String,
        body: String,
        on: bool,
        all_agents: bool,
        agents: Vec<String>,
        at: Time,
        updated: Time,
    }
    /// A new skill or an improvement that an agent suggests. It only counts once the owner keeps it.
    SkillProposal {
        id: String,
        agent: String,
        name: String,
        description: String,
        body: String,
        why: String,
        /// The skill this improves, when it already exists.
        target: Option<String>,
        at: Time,
    }
    /// One source of the skill library that ships with Smidvi.
    LibrarySource { name: String, repo: String, root: String, commit: String, local: String }
    /// One skill in that library list, before it is read.
    LibrarySkill { name: String, description: String, source: usize, path: String, extra: u32, index: usize }
    /// A page of the library search result.
    LibraryResult {
        sources: Vec<LibrarySource>,
        skills: Vec<LibrarySkill>,
        /// All skills in the library.
        total: usize,
        /// How many matched the search.
        matched: usize,
        problem: String,
    }
    /// A skill that is read but not added yet, from a file or the library.
    SkillPreview { name: String, description: String, body: String, source: String, files: u32, library: Option<usize> }
    /// A ready agent in the marketplace, before it is added.
    AgentOffer {
        id: String,
        name: String,
        category: String,
        author: String,
        color: String,
        accessory: Accessory,
        summary: String,
        job: String,
        not_job: String,
        /// Why it may not work fully, when that is so.
        limit: String,
        starters: Vec<String>,
        needs: Vec<String>,
        instructions: String,
        skills: Vec<OfferPart>,
        routines: Vec<OfferPart>,
    }
    OfferPart { name: String, description: String }
    /// What this device knows about phone notifications.
    PushState {
        /// Public VAPID key as base64url, for PushManager.subscribe.
        public_key: String,
        subscribed: bool,
        enabled: bool,
        notify_text: bool,
        muted: Vec<String>,
        /// Why push cannot work now, when that is known.
        problem: String,
    }
    /// What happened to a test notification or change.
    PushResult { ok: bool, problem: String }
    Device { id: String, name: String, at: Time, seen: Time, this: bool }
    /// One AI account. Never holds the login or key itself.
    Account {
        id: String,
        service: Service,
        name: String,
        kind: AccountKind,
        status: AccountStatus,
        /// Link, code or instructions of a login that is running.
        detail: String,
        problem: String,
        at: Time,
        checked: Option<Time>,
        /// Raised when a program refreshed the login.
        generation: u64,
        /// What the last check really verified, in the service's own words.
        note: String,
        /// Optional service address for a key account.
        base_url: String,
        /// Optional model name for a key account.
        model: String,
        /// Configured or fetched models selectable for this key account.
        #[serde(default)]
        models: Vec<String>,
        /// Optional provider name for an OpenCode key.
        provider: String,
        /// How much of its limits is used, as the service itself reports it.
        meters: Vec<Meter>,
        /// When those limits were read.
        metered: Option<Time>,
        /// Until when the pool leaves this account alone.
        resting: Option<Time>,
        /// Why it rests: `limit`, `sign_in` or `problem`.
        rest_why: String,
        /// The pool never picks it.
        paused: bool,
    }
    /// One limit of an account, such as the one of five hours.
    Meter {
        id: String,
        label: String,
        /// Percent, when the service tells it.
        used: Option<f64>,
        /// The length of its window, such as PT5H or P7D.
        window: String,
        resets: Option<Time>,
        full: bool,
    }
    /// One environment variable of an AI program. Not for secrets.
    EnvVar { name: String, value: String }
    /// How the accounts of one service work together.
    PoolSettings {
        order: PoolOrder,
        /// Account ids in the chosen order. Others come after these.
        accounts: Vec<String>,
        paused: Vec<String>,
    }
    /// Everything the owner can choose for one AI, by the id of its brain.
    ProviderOptions {
        id: String,
        off: bool,
        /// The models to choose from. Empty shows all.
        models: Vec<String>,
        env: Vec<EnvVar>,
        cache: PromptCache,
        /// Compacts a large idle chat before its cache of one hour ends.
        compact_before_expiry: bool,
        /// Compacts a nearly full chat right after an answer instead of during the next one.
        compact_background: bool,
        /// Guesses the next message, with one short extra request for each answer.
        suggest: bool,
        /// Compacts at this many tokens. 0 leaves it to the model.
        compact_at: u64,
        pool: PoolSettings,
        updated: Time,
    }
    /// What this AI can do with the options above.
    ProviderCan { cache: bool, compact_at: bool, compact: bool, pool: bool }
    WorkflowStep {
        agent: String,
        prompt: String,
        /// Waits for the owner before this step.
        ask_first: bool,
    }
    /// Steps that agents do one after the other in one thread.
    Workflow {
        id: String,
        name: String,
        description: String,
        steps: Vec<WorkflowStep>,
        at: Time,
        updated: Time,
        last: Option<Time>,
    }
    /// One time that a workflow runs, with the steps as they were at its start.
    WorkflowRun {
        id: String,
        workflow: String,
        name: String,
        chat: String,
        steps: Vec<WorkflowStep>,
        /// The step it is at, from 0.
        step: u32,
        state: RunState,
        problem: String,
        at: Time,
        ended: Option<Time>,
    }
    WorkflowsView { list: Vec<Workflow>, runs: Vec<WorkflowRun> }
    /// A mailbox, never with its password.
    MailAccount {
        id: String,
        name: String,
        address: String,
        user: String,
        imap_host: String,
        imap_port: u16,
        smtp_host: String,
        smtp_port: u16,
        at: Time,
        updated: Time,
    }
    MailHead {
        uid: u32,
        from: String,
        subject: String,
        at: Time,
        seen: bool,
        answered: bool,
    }
    MailList { heads: Vec<MailHead>, total: u32, unread: u32, more: bool }
    MailMessage {
        uid: u32,
        from: String,
        reply_to: String,
        to: String,
        cc: String,
        subject: String,
        at: Time,
        text: String,
        /// Names and sizes. Smidvi does not open attachments.
        files: Vec<File>,
        cut: bool,
    }
    MailDraft {
        account: String,
        to: String,
        cc: String,
        subject: String,
        text: String,
        /// The message this one answers.
        answers: Option<u32>,
    }
    /// What an AI reported as cost.
    CostSlice { provider: String, currency: String, month: f64, total: f64 }
    /// One secret in the vault, without its value.
    Secret {
        id: String,
        name: String,
        /// Agents that may use this secret. Empty means none.
        agents: Vec<String>,
        at: Time,
        updated: Time,
    }
    /// The computer of one agent in shielded mode.
    Computer {
        mode: RightsMode,
        exists: bool,
        running: bool,
        used_bytes: u64,
        limit_bytes: u64,
        /// Empty, or a notice starting with # when the computer has a problem.
        problem: String,
    }
    /// What the app hears before it is signed in.
    Hello {
        /// There is no owner yet.
        setup: bool,
        signed_in: bool,
        version: String,
        /// The rights that the settings suggest for a new Smidvi.
        rights: RightsMode,
        /// True when Smidvi runs inside Docker.
        container: bool,
    }
    SignIn {
        name: String,
        password: String,
        /// How this device is called in the settings.
        device: String,
        /// Only for the very first time: the code from the log of the server.
        code: String,
        /// Only for the very first time: the rights that Smidvi will use.
        mode: Option<RightsMode>,
        /// For an app of its own, such as on a phone: gives the key as `DeviceKey` instead
        /// of in a cookie.
        key: bool,
    }
    /// The key of a device. An app sends it as `Authorization: Bearer KEY`.
    DeviceKey { key: String }
    /// A code that signs in one more device, once and for a short time.
    Pairing { code: String, until: Time }
    Found { chat: String, message: String, author: Author, at: Time, text: String }
    NotificationException { target: String, mute: bool }
    Shortcut { action: String, keys: String }
    Profile {
        id: String, name: String, display_name: String, bio: String, avatar_file: String,
        share_enabled: bool, share_id: String, updated: Time,
    }
    ProfileEdit { display_name: String, bio: String, avatar_file: String, share_enabled: bool }
    ActivityDay { day: String, count: u32 }
    UsageSlice { name: String, value: u64 }
    TeammateUsage { agent: String, name: String, tokens: u64, messages: u64 }
    ProfileStats {
        tokens_total: u64, tokens_year: u64, tokens_today: u64, tokens_estimated: bool,
        busiest_day: String, busiest_day_tokens: u64,
        messages_total: u64, messages_year: u64,
        current_streak: u32, longest_streak: u32, longest_from: String, longest_to: String,
        active_days_year: u32, heatmap: Vec<ActivityDay>, providers: Vec<UsageSlice>,
        models: Vec<UsageSlice>, teammates: Vec<TeammateUsage>,
        /// Only what an AI itself reported. Subscriptions often report a worth, not a bill.
        costs: Vec<CostSlice>,
    }
    ProfileView { profile: Profile, stats: ProfileStats }
    ProactivitySettings {
        enabled: bool, deadlines: bool, answers: bool, next_steps: bool, ideas: bool,
        ongoing: bool, notifications: bool, sources: Vec<String>, servers: Vec<String>,
        primary_agent: String, updated: Time,
        #[serde(default = "default_proactivity_interval")] interval_minutes: u32,
        last_run: Option<Time>,
    }
    ProviderInfo {
        id: String, name: String, kind: String, connected: bool, accounts: u32,
        detail: String, update_state: String, models: Vec<String>,
        version: String, agents: u32, options: ProviderOptions, can: ProviderCan,
        /// Every model the AI itself named, also those the owner hides.
        choices: Vec<SettingChoice>,
    }
    ProviderCheck {
        id: String, name: String, version: String, status: String,
        detail: String, checked_at: Time,
    }
    LocalModel { id: String, provider: String, name: String, endpoint: String }
    AcpAgent {
        id: String, name: String, command: String, args: Vec<String>, description: String,
        at: Time, updated: Time,
    }
    AgentAccess { agent: String, access: RoleAccess }
    AgentVoice { agent: String, speech: String, answer: String }
    AgentPolicyOverride {
        agent: String,
        local_scripts: Option<bool>, start_new_chats: Option<bool>,
        plan_before_long_tasks: Option<bool>, steer_while_working: Option<String>,
    }
    StorageSettings {
        auto_cleanup: bool,
        max_total_bytes: u64,
        #[serde(default = "default_cleanup_hours")] cleanup_after_hours: u32,
        updated: Time,
    }
    StorageCategory { id: String, name: String, bytes: u64 }
    AgentStorage { agent: String, name: String, bytes: u64, files: u32, chats: u32 }
    StorageView {
        total_bytes: u64, disk_free_bytes: u64, measured_at: Time,
        categories: Vec<StorageCategory>, agents: Vec<AgentStorage>, settings: StorageSettings,
    }
    StorageCandidate {
        id: String, kind: String, name: String, bytes: u64, at: Time, reason: String,
    }
    StorageCleanupPreview {
        id: String, generated_at: Time, total_bytes: u64, planned_bytes: u64,
        keep_bytes: u64, candidates: Vec<StorageCandidate>, note: String,
    }
    StorageCleanupResult {
        preview_id: String, freed_bytes: u64, removed: u32, skipped: u32, at: Time,
    }
    UpdateSettings { check_on_start: bool, updated: Time }
    UpdateView {
        current_version: String, host_managed: bool, detail: String,
        checked_at: Option<Time>, settings: UpdateSettings,
        latest_version: String, update_available: bool, check_error: String, release_url: String,
    }
    ExternalDesktopSettings { access: ExternalDesktop, updated: Time }
    GoogleAppsSettings { enabled: bool, updated: Time }
    BrowserProfile {
        id: String, name: String, agent: String, proxy: String, user_agent: String,
        enabled: bool, at: Time, updated: Time,
    }
    Site {
        id: String, name: String, url: String, note: String, agents: Vec<String>,
        at: Time, updated: Time,
    }
    McpRule { id: String, name: String, server: String, agents: Vec<String>, access: RoleAccess }
    McpAccessSettings { enabled: bool, rules: Vec<McpRule>, updated: Time }
    FeatureFlag { id: String, enabled: bool, description: String }
    ExperimentalSettings { flags: Vec<FeatureFlag>, updated: Time }
    Invite {
        id: String, label: String, role: String, until: Time, max_uses: u32, uses: u32,
        revoked: bool, at: Time,
    }
    InviteMade { invite: Invite, code: String }
    BillingSettings { credits_enabled: bool, balance: u64, ask_above: u64, updated: Time }
    BillingView { settings: BillingSettings, usage: ProfileStats }
    AgentLimits { no_files: bool, offline: bool }
    MemberLimits { no_files: bool, offline: bool, lan: bool }
    Member {
        limits: Option<BTreeMap<String,MemberLimits>>,
        id: String, name: String, role: String, owner: bool, at: Time,
        active: bool, allowed_agents: Vec<String>, full_agents: Vec<String>, updated: Time,
    }
    MemberEdit {
        limits: Option<BTreeMap<String,MemberLimits>>,
        id: String, name: String, role: String, active: bool, allowed_agents: Vec<String>,
        /// Agents with full rights that this member may use all the same.
        full_agents: Vec<String>,
    }
    MemoryReview { agent: String, turns: u32, memories: u32, due: bool, note: String }
    ProactiveRun { ran: bool, agent: String, chat: String, reason: String, at: Time }
    SpeechStatus {
        live_codex: bool, live_gemini: bool, gemini_key_set: bool,
        speech_to_text_model: String, voices: Vec<AgentVoice>, available: bool, note: String,
    }
    ConnectionsView {
        accounts_connected: u32, accounts_total: u32, ssh_servers: u32,
        browser_profiles: u32, sites: u32, mcp_rules: u32,
        google_enabled: bool, email_enabled: bool, signal_server: String,
        external_desktop: ExternalDesktop, update_checked_at: Option<Time>, note: String,
    }
    TotpCode {
        item_id: String, item_name: String, code: String,
        seconds_left: u32, period: u32, digits: u32, at: Time,
    }
    Role {
        id: String, name: String, description: String, builtin: bool, agents: Vec<AgentAccess>,
        at: Time, updated: Time,
    }
    AuditEntry {
        id: String, at: Time, actor: String, action: String, target: String, before: String,
        after: String,
    }
    AuditPage { entries: Vec<AuditEntry>, more: bool }
    VaultItem {
        id: String, name: String, kind: VaultKind, username: String, url: String,
        env_name: String, agents: Vec<String>, secret_names: Vec<String>,
        at: Time, updated: Time,
    }
    VaultField { name: String, change: SecretChange }
    VaultItemInput {
        id: String, name: String, kind: VaultKind, username: String, url: String,
        env_name: String, agents: Vec<String>, fields: Vec<VaultField>,
    }
    VaultImport { imported: u32, skipped: u32 }
}

/// All the app needs to draw its first screen.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Start {
    pub owner: String,
    pub version: String,
    pub zone: String,
    pub rights: RightsMode,
    /// Each agent has its own computer, except the ones that the owner gave full rights.
    pub per_agent: bool,
    pub workspace_limits: bool,
    /// True when Smidvi runs inside Docker, so full rights do not reach the host computer.
    pub container: bool,
    /// Whether a sudo password for the real computer is stored in the vault.
    pub sudo_set: bool,
    /// The address for other devices in the home network, when Smidvi lets them in.
    pub near: String,
    pub max_upload_mb: u64,
    pub agents: Vec<Agent>,
    pub chats: Vec<Chat>,
    pub brains: Vec<Brain>,
    pub routines: Vec<Routine>,
    pub skills: Vec<SkillInfo>,
    pub skill_proposals: Vec<SkillProposal>,
    pub questions: Vec<Question>,
    /// Who is at work: chat and agent.
    pub working: Vec<(String, String)>,
    /// Who is queued to answer in a chat while finishing another task first.
    pub waiting: Vec<(String, String)>,
    /// What the AIs reported as cost, for the menu of the owner.
    pub costs: Vec<CostSlice>,
    /// How many people can sign in.
    pub people: u32,
    /// The signed-in member when this is a member view; None for the owner.
    pub member: Option<Member>,
    /// How the owner arranged the menu.
    pub menu: Menu,
}

/// The parts of the menu in their usual order. `line` is the line between two groups, and
/// `agents` is a part only where the agents have no list of their own (the phone).
pub const MENU: [&str; 18] = [
    "chats",
    "agents",
    "threads",
    "email",
    "planning",
    "workflows",
    "dashboard",
    "marketplace",
    "usage",
    "library",
    "computers",
    "members",
    "line",
    "memory",
    "skills",
    "accounts",
    "vault",
    "ssh",
];

/// The menu of the owner, the same on every device. Empty is the usual menu.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Menu {
    pub order: Vec<String>,
    pub hidden: Vec<String>,
}

impl Menu {
    /// Every part once. A part that the order does not know, because it is newer, comes
    /// after the part it usually follows.
    pub fn parts(&self) -> Vec<&'static str> {
        let mut list: Vec<&'static str> = Vec::with_capacity(MENU.len());
        for id in &self.order {
            if let Some(known) = MENU.iter().find(|m| *m == id)
                && !list.contains(known)
            {
                list.push(known);
            }
        }
        for (n, id) in MENU.iter().enumerate() {
            if !list.contains(id) {
                let at = MENU[..n]
                    .iter()
                    .rev()
                    .find_map(|before| list.iter().position(|l| l == before))
                    .map_or(0, |p| p + 1);
                list.insert(at, id);
            }
        }
        list
    }

    /// The conversations are always there.
    pub fn shows(&self, id: &str) -> bool {
        id == "chats" || !self.hidden.iter().any(|h| h == id)
    }

    /// Only known parts, each once, and nothing at all for the usual menu.
    pub fn tidy(&self) -> Menu {
        let parts = self.parts();
        Menu {
            hidden: parts
                .iter()
                .filter(|p| !self.shows(p))
                .map(|p| p.to_string())
                .collect(),
            order: if parts == MENU {
                Vec::new()
            } else {
                parts.iter().map(|p| p.to_string()).collect()
            },
        }
    }

    /// Puts a part at a place among all parts.
    pub fn place(&mut self, id: &str, at: usize) {
        let mut parts = self.parts();
        if let Some(from) = parts.iter().position(|p| *p == id) {
            let part = parts.remove(from);
            parts.insert(at.min(parts.len()), part);
            self.order = parts.iter().map(|p| p.to_string()).collect();
        }
    }
}

/// The only agent fields a member may see. Instructions, brains, options, accounts
/// and permission flags stay on the owner side.
#[derive(Serialize)]
pub struct PublicAgent<'a> {
    id: &'a str,
    name: &'a str,
    color: &'a str,
    glow: bool,
    figure: Figure,
    accessory: Accessory,
    hat: Hat,
    role: &'a str,
    at: Time,
    #[serde(skip_serializing_if = "Option::is_none")]
    limits: Option<AgentLimits>,
}

impl Agent {
    /// A member sees only whether this chat can exchange attachments.
    pub fn for_member(&self, files_off: bool) -> PublicAgent<'_> {
        PublicAgent {
            id: &self.id,
            name: &self.name,
            color: &self.color,
            glow: self.glow,
            figure: self.figure,
            accessory: self.accessory,
            hat: self.hat,
            role: &self.role,
            at: self.at,
            limits: files_off.then_some(AgentLimits {
                no_files: true,
                offline: false,
            }),
        }
    }
}

impl Serialize for Start {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        let mut st = serializer.serialize_struct("Start", 23)?;
        st.serialize_field("owner", &self.owner)?;
        st.serialize_field("version", &self.version)?;
        st.serialize_field("zone", &self.zone)?;
        st.serialize_field("rights", &self.rights)?;
        st.serialize_field("per_agent", &self.per_agent)?;
        st.serialize_field("workspace_limits", &self.workspace_limits)?;
        st.serialize_field("container", &self.container)?;
        st.serialize_field("sudo_set", &self.sudo_set)?;
        st.serialize_field("near", &self.near)?;
        st.serialize_field("max_upload_mb", &self.max_upload_mb)?;
        if self.member.is_some() {
            let public: Vec<PublicAgent<'_>> = self
                .agents
                .iter()
                .map(|a| a.for_member(a.limits.as_ref().is_some_and(|l| l.no_files)))
                .collect();
            st.serialize_field("agents", &public)?;
        } else {
            st.serialize_field("agents", &self.agents)?;
        }
        st.serialize_field("chats", &self.chats)?;
        st.serialize_field("brains", &self.brains)?;
        st.serialize_field("routines", &self.routines)?;
        st.serialize_field("skills", &self.skills)?;
        st.serialize_field("skill_proposals", &self.skill_proposals)?;
        st.serialize_field("questions", &self.questions)?;
        st.serialize_field("working", &self.working)?;
        st.serialize_field("waiting", &self.waiting)?;
        st.serialize_field("costs", &self.costs)?;
        st.serialize_field("people", &self.people)?;
        st.serialize_field("member", &self.member)?;
        st.serialize_field("menu", &self.menu)?;
        st.end()
    }
}

fn default_proactivity_interval() -> u32 {
    60
}
fn default_cleanup_hours() -> u32 {
    24
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NotificationPrefs {
    pub questions: bool,
    pub approvals: bool,
    pub signin_requests: bool,
    pub browser_handoffs: bool,
    pub answers: bool,
    pub failures: bool,
    pub routine_results: bool,
    pub thread_replies: bool,
    pub only_my_agents: bool,
    pub exceptions: Vec<NotificationException>,
    pub share_usage_metadata: bool,
    pub away_only: bool,
    pub away_after_seconds: u32,
    pub task_sound: String,
    pub action_sound: String,
    pub proactivity: bool,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PersonalSettings {
    pub send_key: SendKey,
    pub chat_sort: ChatSort,
    pub show_steps: bool,
    pub show_acp_notices: bool,
    pub compact_messages: bool,
    pub share_referrer: bool,
    pub language: LanguageChoice,
    pub theme: ThemeChoice,
    pub bubble_style: BubbleStyle,
    pub chat_background: String,
    pub text_weight: SizeChoice,
    pub letter_spacing: SpacingChoice,
    pub chat_text_size: SizeChoice,
    pub chat_line_height: SpacingChoice,
    pub chat_width: WidthChoice,
    pub wallpaper_file: String,
    pub glass: bool,
    pub moving_faces: bool,
    pub pixel_animations: bool,
    pub start_animation: bool,
    pub push_to_talk: Vec<String>,
    pub live_codex: bool,
    pub live_codex_model: String,
    pub live_codex_account: String,
    pub live_gemini: bool,
    pub notifications: NotificationPrefs,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProviderSettings {
    pub default_provider: String,
    pub default_model: String,
    pub default_effort: String,
    pub auto_discover_local: bool,
    pub scan_hosts: Vec<String>,
    pub providers: Vec<ProviderInfo>,
    pub local_models: Vec<LocalModel>,
    pub acp_agents: Vec<AcpAgent>,
    pub refreshed_at: Option<Time>,
    pub note: String,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PersonalitySettings {
    pub answer_style: AnswerStyle,
    pub own_behavior: bool,
    pub about_me: String,
    pub rules: String,
    pub updated: Time,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AgentDefaults {
    pub timezone: String,
    pub threads_total: u32,
    pub parallel_per_agent: u32,
    pub max_agents: u32,
    pub credits_enabled: bool,
    pub ask_above_credits: u32,
    pub local_scripts: bool,
    pub start_new_chats: bool,
    pub plan_before_long_tasks: bool,
    pub steer_while_working: String,
    pub include_in_commits: bool,
    pub speech_to_text_model: String,
    pub gemini_key_set: bool,
    pub agents: Vec<AgentPolicyOverride>,
    pub voices: Vec<AgentVoice>,
    pub updated: Time,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ServerGeneral {
    pub server_name: String,
    pub server_logo: String,
    pub signal_server: String,
    pub external_content: bool,
    pub email_enabled: bool,
    pub updated: Time,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MemorySettings {
    pub memories_per_agent: u32,
    pub review_every_turns: u32,
    pub skills_per_agent: u32,
    pub skill_learning: SkillLearning,
    pub learn_from_browser: bool,
    pub updated: Time,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SettingsView {
    pub profile: Profile,
    pub stats: ProfileStats,
    pub preferences: PersonalSettings,
    pub shortcuts: Vec<Shortcut>,
    pub proactivity: ProactivitySettings,
    pub server: ServerGeneral,
    pub providers: ProviderSettings,
    pub personality: PersonalitySettings,
    pub defaults: AgentDefaults,
    pub memory: MemorySettings,
    pub storage: StorageView,
    pub updates: UpdateView,
    pub external_desktop: ExternalDesktopSettings,
    pub google_apps: GoogleAppsSettings,
    pub browser_profiles: Vec<BrowserProfile>,
    pub sites: Vec<Site>,
    pub mcp_access: McpAccessSettings,
    pub experimental: ExperimentalSettings,
    pub invites: Vec<Invite>,
    pub billing: BillingView,
    pub roles: Vec<Role>,
    pub members: Vec<Member>,
    pub vault_count: u32,
    pub audit_count: u32,
}
impl Default for PersonalitySettings {
    fn default() -> Self {
        PersonalitySettings {
            answer_style: AnswerStyle::Natural,
            own_behavior: true,
            about_me: String::new(),
            rules: String::new(),
            updated: 0,
        }
    }
}
impl Default for NotificationPrefs {
    fn default() -> Self {
        NotificationPrefs {
            questions: true,
            approvals: true,
            signin_requests: true,
            browser_handoffs: true,
            answers: true,
            failures: true,
            routine_results: true,
            thread_replies: true,
            only_my_agents: false,
            exceptions: Vec::new(),
            share_usage_metadata: false,
            away_only: false,
            away_after_seconds: 30,
            task_sound: "none".into(),
            action_sound: "none".into(),
            proactivity: true,
        }
    }
}
impl Default for PersonalSettings {
    fn default() -> Self {
        PersonalSettings {
            send_key: SendKey::Enter,
            chat_sort: ChatSort::UnreadFirst,
            show_steps: false,
            show_acp_notices: false,
            compact_messages: false,
            share_referrer: false,
            language: LanguageChoice::default(),
            theme: ThemeChoice::System,
            bubble_style: BubbleStyle::Full,
            chat_background: "default".into(),
            text_weight: SizeChoice::Normal,
            letter_spacing: SpacingChoice::Normal,
            chat_text_size: SizeChoice::Normal,
            chat_line_height: SpacingChoice::Normal,
            chat_width: WidthChoice::Standard,
            wallpaper_file: String::new(),
            glass: true,
            moving_faces: true,
            pixel_animations: true,
            start_animation: true,
            push_to_talk: Vec::new(),
            live_codex: false,
            live_codex_model: String::new(),
            live_codex_account: String::new(),
            live_gemini: false,
            notifications: NotificationPrefs::default(),
        }
    }
}
impl Default for ServerGeneral {
    fn default() -> Self {
        ServerGeneral {
            server_name: "Smidvi".into(),
            server_logo: String::new(),
            signal_server: "auto".into(),
            external_content: false,
            email_enabled: false,
            updated: 0,
        }
    }
}
impl Default for AgentDefaults {
    fn default() -> Self {
        AgentDefaults {
            timezone: String::new(),
            threads_total: 0,
            parallel_per_agent: 4,
            max_agents: 100,
            credits_enabled: false,
            ask_above_credits: 50,
            local_scripts: false,
            start_new_chats: true,
            plan_before_long_tasks: true,
            steer_while_working: "steer".into(),
            include_in_commits: false,
            speech_to_text_model: "tinyasr".into(),
            gemini_key_set: false,
            agents: Vec::new(),
            voices: Vec::new(),
            updated: 0,
        }
    }
}
impl Default for MemorySettings {
    fn default() -> Self {
        MemorySettings {
            memories_per_agent: 512,
            review_every_turns: 10,
            skills_per_agent: 128,
            skill_learning: SkillLearning::Ask,
            learn_from_browser: false,
            updated: 0,
        }
    }
}

impl Service {
    /// Maps legacy `QwenTokenPlan` onto the unified `Qwen` service.
    pub fn canonical(self) -> Service {
        match self {
            Service::QwenTokenPlan => Service::Qwen,
            other => other,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Service::Claude => "claude",
            Service::Codex => "codex",
            Service::Antigravity => "antigravity",
            Service::Opencode => "opencode",
            Service::Qwen => "qwen",
            Service::QwenTokenPlan => "qwen_token_plan",
        }
    }

    pub fn parse(text: &str) -> Option<Service> {
        match text.trim().to_lowercase().as_str() {
            "claude" => Some(Service::Claude),
            "codex" => Some(Service::Codex),
            "antigravity" => Some(Service::Antigravity),
            "opencode" => Some(Service::Opencode),
            "qwen" | "qwen_token_plan" | "qwen-token-plan" => Some(Service::Qwen),
            _ => None,
        }
    }

    /// The service that belongs to a brain id in smidvi.toml.
    pub fn of_brain(id: &str) -> Option<Service> {
        let lower = id.to_lowercase();
        if lower.contains("claude") {
            return Some(Service::Claude);
        }
        if lower.contains("codex") {
            return Some(Service::Codex);
        }
        if lower.contains("antigravity") {
            return Some(Service::Antigravity);
        }
        if lower.contains("opencode") {
            return Some(Service::Opencode);
        }
        if lower.contains("qwen") {
            return Some(Service::Qwen);
        }
        None
    }
}

impl RightsMode {
    /// The word in the settings and in the database.
    pub fn as_str(self) -> &'static str {
        match self {
            RightsMode::Shielded => "shielded",
            RightsMode::Full => "full",
        }
    }

    pub fn parse(text: &str) -> Option<RightsMode> {
        match text.trim() {
            "shielded" => Some(RightsMode::Shielded),
            "full" => Some(RightsMode::Full),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Author {
    #[default]
    Owner,
    Agent(String),
    /// Smidvi itself, such as a routine that starts.
    Smidvi,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Part {
    Text(String),
    Thought(String),
    Tool(Tool),
    File(File),
    Plan(Vec<Step>),
    Notice { level: Level, text: String },
}

/// When a routine runs, in the time zone of `smidvi.toml`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum When {
    Every {
        minutes: u32,
    },
    /// Days are 1 (Monday) to 7. None at all means every day.
    Daily {
        hour: u8,
        minute: u8,
        days: Vec<u8>,
    },
    Once {
        at: Time,
    },
    /// Another program calls its web address.
    Called,
}

impl Default for When {
    fn default() -> Self {
        When::Daily {
            hour: 9,
            minute: 0,
            days: vec![],
        }
    }
}

/// From the app to the server.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Call {
    pub id: u32,
    pub ask: Ask,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Ask {
    Start,
    /// Messages of a chat, the newest first page or the page before `before`.
    Messages {
        chat: String,
        before: Option<i64>,
    },
    /// `id` is made by the app, so that a second try never sends twice.
    Send {
        id: String,
        chat: String,
        text: String,
        files: Vec<File>,
    },
    Stop {
        chat: String,
    },
    /// Hands a waiting turn in a chat over from one busy agent to another agent.
    Reassign {
        chat: String,
        from: String,
        to: String,
    },
    Read {
        chat: String,
    },
    Decide {
        question: String,
        choice: Option<String>,
        /// Language of the answer card, for the ordinary line after a restart.
        #[serde(default)]
        lang: String,
    },
    SaveAgent(Agent),
    DeleteAgent {
        id: String,
    },
    /// Makes a room or thread, or changes its title, members, settings or archive.
    SaveChat(Chat),
    DeleteChat {
        id: String,
    },
    /// Asks a brain which models and settings it has right now.
    Brain {
        id: String,
        options: Options,
        #[serde(default)]
        account: Option<String>,
    },
    Memories,
    SaveMemory(Memory),
    DeleteMemory {
        id: String,
    },
    SaveRoutine(Routine),
    DeleteRoutine {
        id: String,
    },
    /// A new address for a routine that other programs call. The old one stops working.
    RenewHook {
        id: String,
    },
    RunRoutine {
        id: String,
    },
    Search {
        text: String,
    },
    Devices,
    /// A new code to sign in another device. An older code stops working.
    Pair,
    DropDevice {
        id: String,
    },
    Password {
        old: String,
        new: String,
    },
    /// Changes the rights of the whole Smidvi. Only the owner can ask this.
    SetRights {
        mode: RightsMode,
    },
    /// With full rights on the server: give each agent its own computer unless it has
    /// full rights itself. Only the owner can ask this.
    SetPerAgent {
        on: bool,
    },
    /// What the computer of this agent is doing, in shielded mode.
    Computer {
        agent: String,
    },
    BoxRestart {
        agent: String,
    },
    /// Empties the computer of this agent: its files and its home are gone.
    BoxClear {
        agent: String,
    },
    Accounts,
    /// Starts the official login command of one service in a fresh home.
    StartAccountLogin {
        service: Service,
        name: String,
    },
    /// Adds a key (API key) as an account.
    AccountKey {
        service: Service,
        name: String,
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
    /// Updates an existing key account (endpoint URL, models, provider and optionally a new key).
    UpdateAccountKey {
        id: String,
        #[serde(default)]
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
    /// Fetches available models from an OpenAI-compatible endpoint URL using a supplied or stored key.
    AccountModels {
        service: Service,
        base_url: String,
        #[serde(default)]
        key: String,
        #[serde(default)]
        account_id: Option<String>,
    },
    RetryAccount {
        id: String,
    },
    AccountCode {
        id: String,
        code: String,
    },
    CancelAccount {
        id: String,
    },
    DeleteAccount {
        id: String,
    },
    CheckAccount {
        id: String,
    },
    /// Gives an account another name. The login and the agents that use it stay as they are.
    RenameAccount {
        id: String,
        name: String,
    },
    SetSudoPassword {
        password: String,
    },
    Files,
    DeleteFile {
        id: String,
    },
    SshServers,
    SaveSshServer(SshServer),
    DeleteSshServer {
        id: String,
    },
    SshHostKey {
        host: String,
        port: u16,
    },
    SshAgentKey {
        agent: String,
    },
    SshTest {
        id: String,
        agent: String,
    },
    Secrets,
    SaveSecret {
        id: String,
        name: String,
        value: Option<String>,
        agents: Vec<String>,
    },
    DeleteSecret {
        id: String,
    },
    /// All saved skills, without their text.
    Skills,
    /// One saved skill with its full text.
    Skill {
        id: String,
    },
    SaveSkill(Skill),
    DeleteSkill {
        id: String,
    },
    /// Searches the bundled skill library. Empty query gives the first page.
    SkillLibrary {
        query: String,
        source: Option<usize>,
    },
    /// The ready agents of the marketplace.
    AgentLibrary,
    /// Adds a ready agent with its skills, and its routines switched off.
    AddLibraryAgent {
        id: String,
        brain: String,
    },
    /// Reads one skill of the library, without adding it.
    SkillLibraryPreview {
        index: usize,
    },
    /// Keeps or refuses what an agent proposed.
    KeepProposal {
        id: String,
        accept: bool,
    },
    PushState,
    /// Registers the push subscription of this signed-in device.
    PushSubscribe {
        endpoint: String,
        p256dh: String,
        auth: String,
        lang: String,
    },
    PushUnsubscribe,
    SetPushEnabled {
        on: bool,
    },
    SetNotifyText {
        on: bool,
    },
    TestPush,
    /// Mutes phone notifications for one chat on this device.
    MuteChat {
        chat: String,
        muted: bool,
    },
    /// Which chat this app shows right now. Only sent by this app, not stored.
    Viewing {
        chat: Option<String>,
    },
    Settings,
    SaveProfile(ProfileEdit),
    SavePreferences(PersonalSettings),
    /// The order of the menu and what it hides, for every device of the owner.
    SaveMenu(Menu),
    SaveShortcuts {
        shortcuts: Vec<Shortcut>,
    },
    SaveNotificationPrefs(NotificationPrefs),
    SaveProactivity(ProactivitySettings),
    SaveServerGeneral(ServerGeneral),
    SaveProviderSettings {
        default_provider: String,
        default_model: String,
        default_effort: String,
        auto_discover_local: bool,
        scan_hosts: Vec<String>,
    },
    RefreshProviders,
    SaveAcpAgent(AcpAgent),
    DeleteAcpAgent {
        id: String,
        confirm: bool,
    },
    SavePersonality(PersonalitySettings),
    SaveAgentDefaults(AgentDefaults),
    SetGeminiLiveKey {
        key: String,
    },
    ClearGeminiLiveKey,
    SaveMemorySettings(MemorySettings),
    SaveStorageSettings(StorageSettings),
    RemeasureStorage,
    SaveUpdateSettings(UpdateSettings),
    CheckUpdates,
    SaveExternalDesktop(ExternalDesktopSettings),
    SaveGoogleApps(GoogleAppsSettings),
    SaveBrowserProfile(BrowserProfile),
    DeleteBrowserProfile {
        id: String,
        confirm: bool,
    },
    SaveSite(Site),
    DeleteSite {
        id: String,
        confirm: bool,
    },
    SaveMcpAccess(McpAccessSettings),
    SaveExperimental(ExperimentalSettings),
    CreateInvite {
        label: String,
        role: String,
        hours: u32,
        max_uses: u32,
    },
    RevokeInvite {
        id: String,
    },
    SaveBilling(BillingSettings),
    VaultItems,
    VaultItem {
        id: String,
    },
    SaveVaultItem(VaultItemInput),
    DeleteVaultItem {
        id: String,
        confirm: bool,
    },
    ImportVaultCsv {
        csv: String,
        confirm: bool,
    },
    VaultTotp {
        id: String,
    },
    Roles,
    SaveRole(Role),
    DeleteRole {
        id: String,
        confirm: bool,
    },
    Members,
    Audit {
        query: String,
        action: String,
        before: Option<Time>,
        limit: u32,
    },
    PreviewStorageCleanup,
    ApplyStorageCleanup {
        preview_id: String,
        confirm: bool,
    },
    CheckProviderUpdates {
        id: String,
    },
    SaveMember(MemberEdit),
    DeleteMember {
        id: String,
        confirm: bool,
    },
    RunProactivity,
    ReviewMemories {
        agent: String,
    },
    SpeechStatus,
    ConnectionStatus,
    SaveProviderOptions(ProviderOptions),
    /// Starts the AI for a moment to read the limits of one account. It asks the model nothing.
    AccountLimits {
        id: String,
    },
    /// Ends the rest of an account, for example after its limit was raised.
    WakeAccount {
        id: String,
    },
    /// Lets every agent of this AI use its pool.
    PoolAgents {
        provider: String,
    },
    Workflows,
    SaveWorkflow(Workflow),
    DeleteWorkflow {
        id: String,
    },
    RunWorkflow {
        id: String,
        #[serde(default)]
        input: String,
    },
    /// Goes on with a run that waits or failed, or ends it.
    ContinueWorkflow {
        run: String,
        go: bool,
    },
    MailAccounts,
    SaveMailAccount {
        account: MailAccount,
        /// Empty keeps the stored one.
        #[serde(default)]
        password: String,
    },
    DeleteMailAccount {
        id: String,
        confirm: bool,
    },
    Mail {
        account: String,
        #[serde(default)]
        query: String,
        /// Only messages with a lower number in the mailbox.
        #[serde(default)]
        before: Option<u32>,
    },
    MailMessage {
        account: String,
        uid: u32,
    },
    MarkMail {
        account: String,
        uid: u32,
        action: MailAction,
    },
    SendMail(MailDraft),
    /// Gives one message to an agent, with what to do with it. The answer comes in its chat.
    MailToAgent {
        account: String,
        uid: u32,
        agent: String,
        task: String,
    },
}

/// From the server to the app.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Said {
    Answer {
        id: u32,
        answer: Answer,
    },
    /// The ask could not be done. The text is for the person.
    Refused {
        id: u32,
        why: Fault,
    },
    Event(Event),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Answer {
    Done,
    Start(Box<Start>),
    Messages { list: Vec<Message>, more: bool },
    Agent(Agent),
    Chat(Chat),
    Brain(Brain),
    Memories(Vec<Memory>),
    Routine(Routine),
    Found(Vec<Found>),
    Devices(Vec<Device>),
    Pairing(Pairing),
    Computer(Computer),
    Accounts(Vec<Account>),
    Account(Account),
    AccountModels(Vec<String>),
    Files(Vec<FileEntry>),
    SshServers(Vec<SshServer>),
    SshServer(SshServer),
    SshHostKey(SshHostKey),
    SshAgentKey(SshAgentKey),
    SshTest(String),
    Secrets(Vec<Secret>),
    Skills(Vec<SkillInfo>),
    Skill(Skill),
    Library(LibraryResult),
    SkillPreview(SkillPreview),
    AgentLibrary(Vec<AgentOffer>),
    PushState(PushState),
    PushResult(PushResult),
    Settings(Box<SettingsView>),
    VaultItems(Vec<VaultItem>),
    VaultItem(VaultItem),
    VaultImport(VaultImport),
    Totp(TotpCode),
    Roles(Vec<Role>),
    Role(Role),
    Members(Vec<Member>),
    InviteMade(InviteMade),
    Audit(AuditPage),
    StoragePreview(StorageCleanupPreview),
    StorageCleanup(StorageCleanupResult),
    ProviderCheck(ProviderCheck),
    Member(Member),
    MemoryReview(MemoryReview),
    Proactive(ProactiveRun),
    SpeechStatus(SpeechStatus),
    Connections(ConnectionsView),
    Workflows(WorkflowsView),
    Workflow(Workflow),
    WorkflowRun(WorkflowRun),
    MailAccounts(Vec<MailAccount>),
    Mail(MailList),
    MailMessage(MailMessage),
}

/// Something changed. Every open app hears it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Event {
    PerAgent {
        on: bool,
    },
    Agent(Agent),
    AgentGone {
        id: String,
    },
    Chat(Chat),
    ChatGone {
        id: String,
    },
    Message(Message),
    /// Part number `at` of a message is new or changed.
    Part {
        chat: String,
        message: String,
        at: usize,
        part: Part,
    },
    /// More text for part `at`, that has `from` bytes so far. An app with fewer missed something.
    More {
        chat: String,
        message: String,
        at: usize,
        from: usize,
        text: String,
    },
    Working {
        chat: String,
        agent: String,
        on: bool,
    },
    /// An agent is queued in a chat while finishing another task, or is no longer waiting.
    Waiting {
        chat: String,
        agent: String,
        on: bool,
    },
    Question(Question),
    QuestionGone {
        id: String,
    },
    Routine(Routine),
    RoutineGone {
        id: String,
    },
    Brain(Brain),
    Rights {
        mode: RightsMode,
    },
    Menu(Menu),
    Account(Account),
    AccountGone {
        id: String,
    },
    FileGone {
        id: String,
    },
    SshServer(SshServer),
    SshServerGone {
        id: String,
    },
    Secret(Secret),
    SecretGone {
        id: String,
    },
    Skill(SkillInfo),
    SkillGone {
        id: String,
    },
    SkillProposal(SkillProposal),
    SkillProposalGone {
        id: String,
    },
}

/// Why something failed, as a word, so that the app can say it in the right language.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Fault {
    Gone,
    Empty,
    TooLong,
    /// A name or text with more characters than this.
    Most(usize),
    NoBrain,
    WrongPassword,
    WeakPassword,
    /// A pairing code that is wrong, used or too old.
    BadCode,
    BadTime,
    LastMember,
    TooMany,
    /// A problem outside Smidvi, in its own words.
    Other(String),
}

impl Skill {
    /// The same skill without its text, for lists and events.
    pub fn info(&self) -> SkillInfo {
        SkillInfo {
            id: self.id.clone(),
            name: self.name.clone(),
            description: self.description.clone(),
            on: self.on,
            all_agents: self.all_agents,
            agents: self.agents.clone(),
            at: self.at,
            updated: self.updated,
        }
    }
}

impl Message {
    /// Only the written text, without thoughts and tools.
    pub fn text(&self) -> String {
        let texts: Vec<&str> = self
            .parts
            .iter()
            .filter_map(|p| {
                if let Part::Text(t) = p {
                    Some(t.trim())
                } else {
                    None
                }
            })
            .filter(|t| !t.is_empty())
            .collect();
        texts.join("\n\n")
    }
}

impl Agent {
    pub fn handle(&self) -> String {
        handle(&self.name)
    }
}

/// The name after an `@`: lower case, without spaces.
pub fn handle(name: &str) -> String {
    name.chars()
        .filter(|c| c.is_alphanumeric() || *c == '_' || *c == '-')
        .flat_map(char::to_lowercase)
        .collect()
}

/// Which of `agents` a text names with `@`. `@everyone` and `@iedereen` name them all.
pub fn named<'a>(text: &str, agents: &'a [Agent]) -> Vec<&'a Agent> {
    let mut found: Vec<&Agent> = Vec::new();
    let mut before = ' ';
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        rest = &rest[c.len_utf8()..];
        if c == '@' && !before.is_alphanumeric() {
            let end = rest
                .find(|c: char| !(c.is_alphanumeric() || c == '_' || c == '-'))
                .unwrap_or(rest.len());
            let word = rest[..end].to_lowercase();
            for a in agents {
                let all = matches!(word.as_str(), "everyone" | "iedereen");
                if !word.is_empty()
                    && (all || word == a.handle())
                    && !found.iter().any(|f| f.id == a.id)
                {
                    found.push(a);
                }
            }
        }
        before = c;
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_in_a_text() {
        let agents: Vec<Agent> = ["Genie", "Big Bob", "Zoë"]
            .iter()
            .map(|n| Agent {
                id: n.to_string(),
                name: n.to_string(),
                ..Default::default()
            })
            .collect();
        let who = |t: &str| {
            named(t, &agents)
                .iter()
                .map(|a| a.name.clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(who("hi @genie, and @BigBob!"), ["Genie", "Big Bob"]);
        assert_eq!(who("(@zoë) @genie @genie"), ["Zoë", "Genie"]);
        assert_eq!(who("@iedereen"), ["Genie", "Big Bob", "Zoë"]);
        assert!(who("mail@genie.nl @ @geniee genie").is_empty());
    }

    #[test]
    fn a_message_survives_the_trip() {
        let said = Said::Event(Event::Message(Message {
            author: Author::Agent("a".into()),
            parts: vec![
                Part::Text("x".into()),
                Part::Tool(Tool::default()),
                Part::Notice {
                    level: Level::Error,
                    text: "y".into(),
                },
            ],
            ..Default::default()
        }));
        assert_eq!(
            serde_json::from_str::<Said>(&serde_json::to_string(&said).unwrap()).unwrap(),
            said
        );
    }
    #[test]
    fn settings_types_round_trip_and_keep_safe_defaults() {
        let p = PersonalSettings::default();
        assert_eq!(p.language, LanguageChoice::En);
        assert_eq!(
            LanguageChoice::System,
            serde_json::from_str("\"system\"").unwrap()
        );
        assert!(
            p.start_animation && p.notifications.answers && !p.notifications.share_usage_metadata
        );
        let n = serde_json::to_string(&p).unwrap();
        assert_eq!(serde_json::from_str::<PersonalSettings>(&n).unwrap(), p);
        let s = ServerGeneral::default();
        assert_eq!(s.server_name, "Smidvi");
        assert!(!s.external_content && !s.email_enabled);
        let v = VaultItemInput {
            id: String::new(),
            name: "x".into(),
            kind: VaultKind::Login,
            username: String::new(),
            url: String::new(),
            env_name: String::new(),
            agents: vec![],
            fields: vec![VaultField {
                name: "password".into(),
                change: SecretChange::Replace("secret".into()),
            }],
        };
        let text = serde_json::to_string(&v).unwrap();
        assert_eq!(serde_json::from_str::<VaultItemInput>(&text).unwrap(), v);
        assert_eq!(
            serde_json::from_str::<SecretChange>("\"keep\"").unwrap(),
            SecretChange::Keep
        );
    }

    #[test]
    fn a_new_part_of_the_menu_finds_its_place() {
        let mut m = Menu::default();
        assert_eq!(m.parts(), MENU);
        assert_eq!(m.tidy(), Menu::default());
        m.place("vault", 1);
        assert_eq!(&m.parts()[..3], ["chats", "vault", "agents"]);
        // A menu of an older version: without the part it did not know yet.
        m.order.retain(|p| p != "threads");
        assert_eq!(&m.parts()[..4], ["chats", "vault", "agents", "threads"]);
        m.place("vault", 99);
        assert_eq!(m.parts().last(), Some(&"vault"));
        m.hidden = vec!["chats".into(), "line".into()];
        assert!(m.shows("chats") && !m.shows("line"));
        assert_eq!(m.tidy().hidden, ["line"]);
    }
}
