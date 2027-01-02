//! All personal and server settings, profile statistics, storage, audit and roles.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;

use serde::Serialize;
use serde::de::DeserializeOwned;
use smidvi_shared::*;

use crate::clock;
use crate::hub::{Hub, db};
use crate::reply::random;

pub const ROLE_EVERYONE: &str = "everyone";
const ROLE: &str = "role";
const ACP_AGENT: &str = "acp_agent";
const BROWSER_PROFILE: &str = "browser_profile";
const SITE: &str = "site";
const INVITE: &str = "invite";
const INVITE_CODE: &str = "invite_code";

fn load<T: DeserializeOwned + Default>(hub: &Hub, key: &str) -> Result<T, Fault> {
    match db(hub.store.setting(key))? {
        Some(text) if !text.is_empty() => serde_json::from_str(&text)
            .map_err(|_| Fault::Other(format!("stored setting {key} is damaged"))),
        _ => Ok(T::default()),
    }
}

fn save<T: Serialize>(hub: &Hub, key: &str, value: &T) -> Result<(), Fault> {
    let text = serde_json::to_string(value).map_err(|e| Fault::Other(e.to_string()))?;
    db(hub.store.set(key, Some(&text)))
}

fn now() -> Time {
    clock::now()
}

pub fn audit(
    hub: &Hub,
    action: &str,
    target: &str,
    before: &str,
    after: &str,
) -> Result<(), Fault> {
    let cut = |s: &str| s.chars().take(400).collect::<String>();
    let entry = AuditEntry {
        id: random(8),
        at: now(),
        actor: "owner".into(),
        action: action.into(),
        target: cut(target),
        before: cut(before),
        after: cut(after),
    };
    db(hub.store.audit_add(&entry))
}

fn check_name(name: &str, most: usize, what: &str) -> Result<String, Fault> {
    let name = name.trim();
    if name.is_empty() {
        return Err(Fault::Empty);
    }
    if name.chars().count() > most {
        return Err(Fault::Most(most));
    }
    if name.chars().any(char::is_control) {
        return Err(Fault::Other(format!("{what} has a control character")));
    }
    Ok(name.to_string())
}

fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

// ---------- Seed and roles ----------

/// Creates the built-in role for every existing agent, once.
pub fn ensure_defaults(store: &crate::store::Store) -> Result<(), Fault> {
    if store
        .item_get(ROLE, ROLE_EVERYONE)
        .map_err(|_| Fault::Other("roles could not be read".into()))?
        .is_none()
    {
        let agents: Vec<Agent> = store
            .all::<Agent>()
            .map_err(|_| Fault::Other("agents could not be read".into()))?;
        let at = now();
        let role = Role {
            id: ROLE_EVERYONE.into(),
            name: "Everyone".into(),
            description: "All agents".into(),
            builtin: true,
            agents: agents
                .iter()
                .map(|a| AgentAccess {
                    agent: a.id.clone(),
                    access: RoleAccess::Manage,
                })
                .collect(),
            at,
            updated: at,
        };
        store
            .item_put(ROLE, ROLE_EVERYONE, &serde_json::to_string(&role).unwrap())
            .map_err(|_| Fault::Other("the role could not be stored".into()))?;
    }
    Ok(())
}

pub fn roles(hub: &Hub) -> Result<Vec<Role>, Fault> {
    let mut list: Vec<Role> = db(hub.store.item_all(ROLE))?
        .into_iter()
        .filter_map(|s| serde_json::from_str(&s).ok())
        .collect();
    let agents = db(hub.store.all::<Agent>())?;
    for r in &mut list {
        r.agents.retain(|a| agents.iter().any(|x| x.id == a.agent));
    }
    list.sort_by_key(|r| (!r.builtin, r.name.clone()));
    Ok(list)
}

pub fn ensure_agent_in_everyone(hub: &Hub, agent: &str, access: RoleAccess) -> Result<(), Fault> {
    let Some(mut role) = db(hub.store.item_get(ROLE, ROLE_EVERYONE))?
        .and_then(|s| serde_json::from_str::<Role>(&s).ok())
    else {
        return ensure_defaults(&hub.store);
    };
    if !role.agents.iter().any(|a| a.agent == agent) {
        role.agents.push(AgentAccess {
            agent: agent.into(),
            access,
        });
        role.updated = now();
        db(hub
            .store
            .item_put(ROLE, ROLE_EVERYONE, &serde_json::to_string(&role).unwrap()))?;
    }
    Ok(())
}

pub fn remove_agent_from_roles(hub: &Hub, agent: &str) -> Result<(), Fault> {
    for mut role in roles(hub)? {
        if role.agents.iter().any(|a| a.agent == agent) {
            role.agents.retain(|a| a.agent != agent);
            role.updated = now();
            db(hub
                .store
                .item_put(ROLE, &role.id, &serde_json::to_string(&role).unwrap()))?;
        }
    }
    Ok(())
}

pub fn agent_access(hub: &Hub, agent: &str) -> Result<RoleAccess, Fault> {
    let mut best = RoleAccess::None;
    for role in roles(hub)? {
        for a in role.agents {
            if a.agent == agent {
                let rank = match a.access {
                    RoleAccess::None => 0,
                    RoleAccess::Chat => 1,
                    RoleAccess::Manage => 2,
                };
                let have = match best {
                    RoleAccess::None => 0,
                    RoleAccess::Chat => 1,
                    RoleAccess::Manage => 2,
                };
                if rank > have {
                    best = a.access;
                }
            }
        }
    }
    Ok(best)
}

pub fn may_manage(hub: &Hub, agent: &str) -> bool {
    agent_access(hub, agent).ok() == Some(RoleAccess::Manage)
}

pub fn save_role(hub: &Hub, mut role: Role) -> Result<Role, Fault> {
    role.name = check_name(&role.name, 80, "role name")?;
    role.description = role.description.trim().chars().take(300).collect();
    if role.id.is_empty() {
        role.id = random(8);
    } else if !valid_id(&role.id) && role.id != ROLE_EVERYONE {
        return Err(Fault::Other("role id has invalid characters".into()));
    }
    let existing =
        db(hub.store.item_get(ROLE, &role.id))?.and_then(|s| serde_json::from_str::<Role>(&s).ok());
    if role.id == ROLE_EVERYONE && existing.is_none() {
        return Err(Fault::Other(
            "the built-in role cannot be created again".into(),
        ));
    }
    if role.id == ROLE_EVERYONE {
        role.builtin = true;
    } else if existing.as_ref().is_some_and(|r| r.builtin) {
        return Err(Fault::Other("a built-in role cannot change id".into()));
    } else {
        role.builtin = false;
    }
    let agents = db(hub.store.all::<Agent>())?;
    let mut seen = HashSet::new();
    for a in &role.agents {
        if !agents.iter().any(|x| x.id == a.agent) {
            return Err(Fault::Gone);
        }
        if !seen.insert(a.agent.clone()) {
            return Err(Fault::Other("an agent is listed twice in this role".into()));
        }
    }
    let before = existing
        .as_ref()
        .map(|r| format!("{} with {} agent rules", r.name, r.agents.len()))
        .unwrap_or_else(|| "none".into());
    if existing.is_none() {
        role.at = now();
    } else if let Some(old) = &existing {
        role.at = old.at;
    }
    role.updated = now();
    db(hub
        .store
        .item_put(ROLE, &role.id, &serde_json::to_string(&role).unwrap()))?;
    hub.refresh_member_access();
    audit(
        hub,
        "role.save",
        &role.name,
        &before,
        &format!("{} with {} agent rules", role.name, role.agents.len()),
    )?;
    Ok(role)
}

pub fn delete_role(hub: &Hub, id: &str, confirm: bool) -> Result<(), Fault> {
    if !confirm {
        return Err(Fault::Other("confirmation is required".into()));
    }
    if id == ROLE_EVERYONE {
        return Err(Fault::Other("the built-in role cannot be deleted".into()));
    }
    let old: Option<Role> =
        db(hub.store.item_get(ROLE, id))?.and_then(|s| serde_json::from_str(&s).ok());
    let role = old.ok_or(Fault::Gone)?;
    if role.builtin {
        return Err(Fault::Other("a built-in role cannot be deleted".into()));
    }
    db(hub.store.item_drop(ROLE, id))?;
    hub.refresh_member_access();
    audit(hub, "role.delete", &role.name, &role.name, "deleted")?;
    Ok(())
}

pub fn members(hub: &Hub) -> Result<Vec<Member>, Fault> {
    crate::members::all(hub)
}

// ---------- Personal settings per device ----------

fn personal_key(device: &str) -> String {
    format!("prefs:{device}")
}

fn shortcuts_key(device: &str) -> String {
    format!("shortcuts:{device}")
}

pub fn preferences(hub: &Hub, device: &str) -> Result<PersonalSettings, Fault> {
    load(hub, &personal_key(device))
}

pub fn shortcuts(hub: &Hub, device: &str) -> Result<Vec<Shortcut>, Fault> {
    load(hub, &shortcuts_key(device))
}

fn validate_target(hub: &Hub, target: &str) -> Result<(), Fault> {
    if target == "server" {
        return Ok(());
    }
    let (kind, id) = target.split_once(':').ok_or(Fault::Other(
        "notification exception target is not valid".into(),
    ))?;
    if id.is_empty() || id.len() > 64 {
        return Err(Fault::Other(
            "notification exception target is not valid".into(),
        ));
    }
    match kind {
        "agent" => {
            if db(hub.store.get::<Agent>(id))?.is_some() {
                Ok(())
            } else {
                Err(Fault::Gone)
            }
        }
        "chat" => {
            if db(hub.store.chat(id))?.is_some() {
                Ok(())
            } else {
                Err(Fault::Gone)
            }
        }
        _ => Err(Fault::Other(
            "notification exception target is not valid".into(),
        )),
    }
}

fn validate_notifications(hub: &Hub, n: &NotificationPrefs) -> Result<(), Fault> {
    if n.away_after_seconds > 3600 {
        return Err(Fault::Other("away_after_seconds is 0 to 3600".into()));
    }
    if n.exceptions.len() > 100 {
        return Err(Fault::TooMany);
    }
    for e in &n.exceptions {
        validate_target(hub, &e.target)?;
    }
    if n.task_sound.len() > 40 || n.action_sound.len() > 40 {
        return Err(Fault::TooLong);
    }
    Ok(())
}

fn validate_preferences(hub: &Hub, p: &PersonalSettings) -> Result<(), Fault> {
    if p.chat_background.chars().count() > 80
        || p.wallpaper_file.chars().count() > 64
        || p.live_codex_model.chars().count() > 120
        || p.live_codex_account.chars().count() > 120
    {
        return Err(Fault::TooLong);
    }
    if p.push_to_talk.len() > 8 || p.push_to_talk.iter().any(|k| k.chars().count() > 40) {
        return Err(Fault::Most(40));
    }
    if !p.wallpaper_file.is_empty() && db(hub.store.file(&p.wallpaper_file))?.is_none() {
        return Err(Fault::Gone);
    }
    validate_notifications(hub, &p.notifications)
}

pub fn save_preferences(
    hub: &Hub,
    device: &str,
    p: PersonalSettings,
) -> Result<SettingsView, Fault> {
    validate_preferences(hub, &p)?;
    let language = p.language;
    save(hub, &personal_key(device), &p)?;
    crate::push::sync_language(hub, device, language)?;
    audit(
        hub,
        "preferences.save",
        "this device",
        "preferences",
        "updated",
    )?;
    settings_view(hub, device)
}

/// The menu of the owner. One that cannot be read never keeps the app closed.
pub fn menu(hub: &Hub) -> Menu {
    load::<Menu>(hub, "menu").unwrap_or_default().tidy()
}

/// Keeps the menu for every device of the owner, and shows it in the open apps at once.
pub fn save_menu(hub: &Hub, menu: Menu) -> Result<(), Fault> {
    if menu.order.len() > 100 || menu.hidden.len() > 100 {
        return Err(Fault::TooMany);
    }
    let menu = menu.tidy();
    save(hub, "menu", &menu)?;
    hub.live().publish(Event::Menu(menu));
    Ok(())
}

pub fn save_notifications(
    hub: &Hub,
    device: &str,
    n: NotificationPrefs,
) -> Result<SettingsView, Fault> {
    validate_notifications(hub, &n)?;
    let mut p = preferences(hub, device)?;
    p.notifications = n;
    save(hub, &personal_key(device), &p)?;
    audit(
        hub,
        "notifications.save",
        "this device",
        "notifications",
        "updated",
    )?;
    settings_view(hub, device)
}

pub fn save_shortcuts(hub: &Hub, device: &str, list: Vec<Shortcut>) -> Result<SettingsView, Fault> {
    if list.len() > 100 {
        return Err(Fault::TooMany);
    }
    let mut clean = Vec::new();
    let mut seen = HashSet::new();
    for s in list {
        let action = check_name(&s.action, 48, "shortcut action")?;
        let keys = check_name(&s.keys, 80, "shortcut keys")?;
        if !seen.insert(action.clone()) {
            return Err(Fault::Other("a shortcut action is listed twice".into()));
        }
        clean.push(Shortcut { action, keys });
    }
    save(hub, &shortcuts_key(device), &clean)?;
    audit(hub, "shortcuts.save", "this device", "shortcuts", "updated")?;
    settings_view(hub, device)
}

// ---------- Profile ----------

pub fn profile(hub: &Hub) -> Result<Profile, Fault> {
    let owner = db(hub.store.setting("owner"))?.unwrap_or_else(|| "Owner".into());
    let mut p: Profile = load(hub, "profile")?;
    if p.id.is_empty() {
        p.id = "owner".into();
        p.name = owner.clone();
        p.display_name = owner.clone();
    }
    if p.name.is_empty() {
        p.name = owner;
    }
    Ok(p)
}

pub fn save_profile(hub: &Hub, device: &str, edit: ProfileEdit) -> Result<SettingsView, Fault> {
    let mut p = profile(hub)?;
    let old = p.display_name.clone();
    p.display_name = check_name(&edit.display_name, 80, "display name")?;
    p.bio = edit.bio.trim().chars().take(1000).collect();
    if edit.avatar_file.chars().count() > 64 {
        return Err(Fault::TooLong);
    }
    if !edit.avatar_file.is_empty() && db(hub.store.file(&edit.avatar_file))?.is_none() {
        return Err(Fault::Gone);
    }
    p.avatar_file = edit.avatar_file;
    p.share_enabled = edit.share_enabled;
    if p.share_enabled && p.share_id.is_empty() {
        p.share_id = random(16);
    }
    p.updated = now();
    save(hub, "profile", &p)?;
    audit(hub, "profile.save", &p.display_name, &old, &p.display_name)?;
    settings_view(hub, device)
}

fn day_key(at: Time, zone: &str) -> String {
    clock::local(at, zone)
        .map(|z| z.date().to_string())
        .unwrap_or_else(|_| String::new())
}

fn text_tokens(text: &str) -> u64 {
    (text.chars().count() as u64).div_ceil(4)
}

fn message_tokens(m: &Message) -> u64 {
    match &m.author {
        Author::Agent(_) | Author::Owner => text_tokens(&m.text()),
        Author::Smidvi => 0,
    }
}

pub fn stats(hub: &Hub) -> Result<ProfileStats, Fault> {
    let zone = zone(hub);
    let now_at = now();
    let messages = db(hub.store.all_messages())?;
    let agents = db(hub.store.all::<Agent>())?;
    let chats = db(hub.store.chats())?;
    let chat_map: HashMap<String, Chat> = chats.iter().map(|c| (c.id.clone(), c.clone())).collect();
    let agent_map: HashMap<String, Agent> =
        agents.iter().map(|a| (a.id.clone(), a.clone())).collect();
    let today = day_key(now_at, &zone);
    // The last 365 calendar days, oldest first, with unique date strings.
    let mut days: Vec<String> = Vec::new();
    for n in (0..365).rev() {
        let d = day_key(now_at - n * 86_400_000, &zone);
        if !d.is_empty() && days.last() != Some(&d) {
            days.push(d);
        }
    }
    let day_set: HashSet<String> = days.iter().cloned().collect();
    let mut per_day_msgs: HashMap<String, u64> = HashMap::new();
    let mut per_day_tokens: HashMap<String, u64> = HashMap::new();
    let mut providers: HashMap<String, u64> = HashMap::new();
    let mut models: HashMap<String, u64> = HashMap::new();
    let mut teammates: HashMap<String, (u64, u64)> = HashMap::new();
    let (mut tokens_total, mut tokens_year, mut tokens_today, mut msgs_year) = (0, 0, 0, 0);
    for m in &messages {
        let tk = message_tokens(m);
        tokens_total += tk;
        let d = day_key(m.at, &zone);
        if day_set.contains(&d) {
            tokens_year += tk;
            msgs_year += 1;
            *per_day_msgs.entry(d.clone()).or_default() += 1;
            *per_day_tokens.entry(d.clone()).or_default() += tk;
        }
        if d == today {
            tokens_today += tk;
        }
        match &m.author {
            Author::Agent(id) => {
                let failover = m.parts.iter().find_map(|p| match p {
                    Part::Notice { text, .. } => text.strip_prefix("#failover ").and_then(|rest| {
                        let mut fields = rest.split('\t');
                        let brain = fields.next().unwrap_or("").trim().to_string();
                        if brain.is_empty() {
                            return None;
                        }
                        let model = fields
                            .next()
                            .map(str::trim)
                            .filter(|s| !s.is_empty() && *s != "-" && *s != "default")
                            .map(str::to_string);
                        Some((brain, model))
                    }),
                    _ => None,
                });
                let failover_brain = failover.as_ref().map(|(brain, _)| brain.clone());
                let brain = failover_brain
                    .clone()
                    .or_else(|| agent_map.get(id).map(|a| a.brain.clone()))
                    .unwrap_or_default();
                let provider = if brain.is_empty() {
                    "smidvi".to_string()
                } else {
                    brain
                };
                *providers.entry(provider).or_default() += tk;
                let chat = chat_map.get(&m.chat);
                let model = if let Some((fb_brain, recorded_model)) = failover {
                    recorded_model.unwrap_or_else(|| {
                        agent_map
                            .get(id)
                            .and_then(|a| a.fallbacks.iter().find(|f| f.brain == fb_brain))
                            .and_then(|f| f.options.get("model"))
                            .and_then(|v| v.as_str())
                            .unwrap_or("default")
                            .to_string()
                    })
                } else {
                    chat.and_then(|c| c.options.get("model"))
                        .and_then(|v| v.as_str())
                        .or_else(|| {
                            agent_map
                                .get(id)
                                .and_then(|a| a.options.get("model"))
                                .and_then(|v| v.as_str())
                        })
                        .unwrap_or("default")
                        .to_string()
                };
                *models.entry(model).or_default() += tk;
                let name = agent_map
                    .get(id)
                    .map(|a| a.name.clone())
                    .unwrap_or_default();
                let e = teammates.entry(id.clone()).or_insert((0, 0));
                e.0 += tk;
                e.1 += 1;
                let _ = name;
            }
            Author::Owner => {
                *providers.entry("person".into()).or_default() += tk;
            }
            Author::Smidvi => {}
        }
    }
    let busiest = days
        .iter()
        .max_by_key(|d| per_day_tokens.get(*d).copied().unwrap_or(0))
        .cloned()
        .unwrap_or_default();
    let busiest_tokens = per_day_tokens.get(&busiest).copied().unwrap_or(0);
    let heatmap: Vec<ActivityDay> = days
        .iter()
        .map(|d| ActivityDay {
            day: d.clone(),
            count: per_day_msgs.get(d).copied().unwrap_or(0) as u32,
        })
        .collect();
    let active_days_year = heatmap.iter().filter(|d| d.count > 0).count() as u32;
    let mut current_streak = 0;
    let start = if per_day_msgs.get(&today).copied().unwrap_or(0) > 0 {
        days.len() as i64 - 1
    } else {
        days.len() as i64 - 2
    };
    let mut i = start;
    while i >= 0 {
        let d = &days[i as usize];
        if per_day_msgs.get(d).copied().unwrap_or(0) > 0 {
            current_streak += 1;
            i -= 1;
        } else {
            break;
        }
    }
    let (mut longest, mut run, mut from) = (0u32, 0u32, String::new());
    let (mut longest_from, mut longest_to) = (String::new(), String::new());
    for d in &days {
        if per_day_msgs.get(d).copied().unwrap_or(0) > 0 {
            if run == 0 {
                from = d.clone();
            }
            run += 1;
            if run > longest {
                longest = run;
                longest_from = from.clone();
                longest_to = d.clone();
            }
        } else {
            run = 0;
        }
    }
    let slices = |map: HashMap<String, u64>| {
        let mut v: Vec<(String, u64)> = map.into_iter().collect();
        v.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        v.into_iter()
            .take(8)
            .map(|(name, value)| UsageSlice { name, value })
            .collect::<Vec<_>>()
    };
    let mut team: Vec<TeammateUsage> = teammates
        .into_iter()
        .map(|(agent, (tokens, msgs))| TeammateUsage {
            name: agent_map
                .get(&agent)
                .map(|a| a.name.clone())
                .unwrap_or_default(),
            agent,
            tokens,
            messages: msgs,
        })
        .collect();
    team.sort_by(|a, b| b.tokens.cmp(&a.tokens).then_with(|| a.name.cmp(&b.name)));
    team.truncate(8);
    Ok(ProfileStats {
        tokens_total,
        tokens_year,
        tokens_today,
        tokens_estimated: true,
        busiest_day: busiest,
        busiest_day_tokens: busiest_tokens,
        messages_total: messages.len() as u64,
        messages_year: msgs_year,
        current_streak,
        longest_streak: longest,
        longest_from,
        longest_to,
        active_days_year,
        costs: crate::pool::costs(hub),
        heatmap,
        providers: slices(providers),
        models: slices(models),
        teammates: team,
    })
}

// ---------- Proactivity, server, personality, defaults, memory ----------

pub fn proactivity(hub: &Hub) -> Result<ProactivitySettings, Fault> {
    let mut p: ProactivitySettings = load(hub, "proactivity")?;
    if db(hub.store.setting("proactivity"))?.is_none() && p.interval_minutes == 0 {
        p.interval_minutes = 60;
    }
    Ok(p)
}

pub fn save_proactivity(
    hub: &Hub,
    device: &str,
    mut p: ProactivitySettings,
) -> Result<SettingsView, Fault> {
    let clean = |list: Vec<String>| -> Result<Vec<String>, Fault> {
        let mut out = Vec::new();
        for s in list.into_iter().take(100) {
            let s: String = s.trim().chars().take(100).collect();
            if s.is_empty() {
                continue;
            }
            if s.chars().any(char::is_control) {
                return Err(Fault::Other(
                    "a source or server name has a control character".into(),
                ));
            }
            out.push(s);
        }
        Ok(out)
    };
    p.sources = clean(p.sources)?;
    p.servers = clean(p.servers)?;
    if !p.primary_agent.is_empty() && db(hub.store.get::<Agent>(&p.primary_agent))?.is_none() {
        return Err(Fault::Gone);
    }
    if p.interval_minutes > 10_080 {
        return Err(Fault::Most(10080));
    }
    let old = proactivity(hub)?;
    p.last_run = old.last_run;
    p.updated = now();
    save(hub, "proactivity", &p)?;
    audit(
        hub,
        "proactivity.save",
        "proactivity",
        "off/on",
        if p.enabled { "enabled" } else { "disabled" },
    )?;
    settings_view(hub, device)
}

pub fn server_general(hub: &Hub) -> Result<ServerGeneral, Fault> {
    load(hub, "server_general")
}

pub fn save_server_general(
    hub: &Hub,
    device: &str,
    mut g: ServerGeneral,
) -> Result<SettingsView, Fault> {
    g.server_name = check_name(&g.server_name, 80, "server name")?;
    if g.server_logo.chars().count() > 64 {
        return Err(Fault::TooLong);
    }
    if !g.server_logo.is_empty() && db(hub.store.file(&g.server_logo))?.is_none() {
        return Err(Fault::Gone);
    }
    if !matches!(g.signal_server.as_str(), "auto" | "custom" | "off") {
        return Err(Fault::Other("signal_server is auto, custom or off".into()));
    }
    g.updated = now();
    save(hub, "server_general", &g)?;
    audit(
        hub,
        "server.save",
        &g.server_name,
        "server settings",
        &g.server_name,
    )?;
    settings_view(hub, device)
}

pub fn personality(hub: &Hub) -> Result<PersonalitySettings, Fault> {
    load(hub, "personality")
}

pub fn save_personality(
    hub: &Hub,
    device: &str,
    mut p: PersonalitySettings,
) -> Result<SettingsView, Fault> {
    p.about_me = p.about_me.chars().take(6000).collect();
    p.rules = p.rules.chars().take(12000).collect();
    p.updated = now();
    save(hub, "personality", &p)?;
    audit(hub, "personality.save", "personality", "old", "updated")?;
    settings_view(hub, device)
}

pub fn billing_settings(hub: &Hub) -> Result<BillingSettings, Fault> {
    load(hub, "billing")
}

pub fn agent_defaults(hub: &Hub) -> Result<AgentDefaults, Fault> {
    let mut d: AgentDefaults = load(hub, "agent_defaults")?;
    let b = billing_settings(hub)?;
    d.credits_enabled = b.credits_enabled;
    d.ask_above_credits = b.ask_above as u32;
    d.gemini_key_set = db(hub.store.setting("gemini_live_key"))?.is_some();
    let agents = db(hub.store.all::<Agent>())?;
    d.agents.retain(|o| agents.iter().any(|a| a.id == o.agent));
    d.voices.retain(|v| agents.iter().any(|a| a.id == v.agent));
    if !d.timezone.is_empty() && jiff::tz::TimeZone::get(&d.timezone).is_err() {
        d.timezone.clear();
    }
    if d.max_agents == 0 {
        d.max_agents = 100;
    }
    if d.parallel_per_agent == 0 {
        d.parallel_per_agent = 4;
    }
    Ok(d)
}

pub fn save_agent_defaults(
    hub: &Hub,
    device: &str,
    mut d: AgentDefaults,
) -> Result<SettingsView, Fault> {
    if !d.timezone.is_empty() && jiff::tz::TimeZone::get(&d.timezone).is_err() {
        return Err(Fault::BadTime);
    }
    if d.max_agents == 0 || d.max_agents > 10_000 {
        return Err(Fault::Most(10000));
    }
    if d.parallel_per_agent == 0 || d.parallel_per_agent > 64 || d.threads_total > 256 {
        return Err(Fault::Most(256));
    }
    if d.ask_above_credits > 1_000_000 {
        return Err(Fault::Most(1000000));
    }
    if !matches!(d.steer_while_working.as_str(), "steer" | "queue" | "off") {
        return Err(Fault::Other(
            "steer_while_working is steer, queue or off".into(),
        ));
    }
    if d.speech_to_text_model.chars().count() > 120 {
        return Err(Fault::TooLong);
    }
    let agents = db(hub.store.all::<Agent>())?;
    let mut seen = HashSet::new();
    for o in &d.agents {
        if !agents.iter().any(|a| a.id == o.agent) {
            return Err(Fault::Gone);
        }
        if !seen.insert(o.agent.clone()) {
            return Err(Fault::Other("an agent is listed twice".into()));
        }
        if let Some(s) = &o.steer_while_working
            && !matches!(s.as_str(), "steer" | "queue" | "off")
        {
            return Err(Fault::Other(
                "steer_while_working is steer, queue or off".into(),
            ));
        }
    }
    let mut vseen = HashSet::new();
    for v in &d.voices {
        if !agents.iter().any(|a| a.id == v.agent) {
            return Err(Fault::Gone);
        }
        if !vseen.insert(v.agent.clone()) {
            return Err(Fault::Other("a voice is listed twice".into()));
        }
        if v.speech.chars().count() > 80 || v.answer.chars().count() > 80 {
            return Err(Fault::TooLong);
        }
    }
    d.gemini_key_set = db(hub.store.setting("gemini_live_key"))?.is_some();
    d.updated = now();
    let billing = BillingSettings {
        credits_enabled: d.credits_enabled,
        balance: billing_settings(hub)?.balance,
        ask_above: d.ask_above_credits as u64,
        updated: d.updated,
    };
    save(hub, "billing", &billing)?;
    save(hub, "agent_defaults", &d)?;
    hub.limits.notify();
    audit(hub, "defaults.save", "agent defaults", "old", "updated")?;
    settings_view(hub, device)
}

pub fn set_gemini_key(hub: &Hub, device: &str, key: String) -> Result<SettingsView, Fault> {
    let key = key.trim();
    if key.is_empty() {
        return Err(Fault::Empty);
    }
    if key.len() > 4096 || key.chars().any(char::is_control) {
        return Err(Fault::TooLong);
    }
    let sealed = hub.vault.seal("gemini_live", key.as_bytes())?;
    db(hub.store.set("gemini_live_key", Some(&sealed)))?;
    hub.refresh_redactions();
    audit(hub, "gemini.key", "speech", "not set/set", "replaced")?;
    settings_view(hub, device)
}

pub fn clear_gemini_key(hub: &Hub, device: &str) -> Result<SettingsView, Fault> {
    db(hub.store.set("gemini_live_key", None))?;
    hub.refresh_redactions();
    audit(hub, "gemini.key", "speech", "set", "cleared")?;
    settings_view(hub, device)
}

pub fn memory_settings(hub: &Hub) -> Result<MemorySettings, Fault> {
    load(hub, "memory_settings")
}

pub fn save_memory_settings(
    hub: &Hub,
    device: &str,
    mut m: MemorySettings,
) -> Result<SettingsView, Fault> {
    if m.memories_per_agent == 0 || m.memories_per_agent > 100_000 {
        return Err(Fault::Most(100000));
    }
    if m.review_every_turns > 1000 {
        return Err(Fault::Most(1000));
    }
    if m.skills_per_agent == 0 || m.skills_per_agent > 10_000 {
        return Err(Fault::Most(10000));
    }
    m.updated = now();
    save(hub, "memory_settings", &m)?;
    audit(hub, "memory.save", "memory settings", "old", "updated")?;
    settings_view(hub, device)
}

// ---------- Providers and ACP agents ----------

pub fn acp_agents(hub: &Hub) -> Result<Vec<AcpAgent>, Fault> {
    let mut list: Vec<AcpAgent> = db(hub.store.item_all(ACP_AGENT))?
        .into_iter()
        .filter_map(|s| serde_json::from_str(&s).ok())
        .collect();
    list.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(list)
}

pub fn save_acp_agent(hub: &Hub, device: &str, mut a: AcpAgent) -> Result<SettingsView, Fault> {
    a.name = check_name(&a.name, 80, "agent name")?;
    a.command = check_name(&a.command, 200, "command")?;
    if !valid_id(&a.id) {
        if a.id.is_empty() {
            a.id = format!("acp_{}", random(6));
        } else {
            return Err(Fault::Other("agent id has invalid characters".into()));
        }
    }
    if hub.config.brain.iter().any(|b| b.id == a.id) {
        return Err(Fault::Other(
            "that brain id already exists in smidvi.toml".into(),
        ));
    }
    if a.args.len() > 20
        || a.args
            .iter()
            .any(|x| x.chars().count() > 200 || x.chars().any(char::is_control))
    {
        return Err(Fault::TooLong);
    }
    if a.description.chars().count() > 300 {
        return Err(Fault::Most(300));
    }
    let old = db(hub.store.item_get(ACP_AGENT, &a.id))?
        .and_then(|s| serde_json::from_str::<AcpAgent>(&s).ok());
    if let Some(old) = &old {
        a.at = old.at;
    } else {
        a.at = now();
    }
    a.updated = now();
    db(hub
        .store
        .item_put(ACP_AGENT, &a.id, &serde_json::to_string(&a).unwrap()))?;
    audit(hub, "acp.save", &a.name, "old", &a.command)?;
    crate::run::forget_brain(hub, &a.id);
    hub.live().brains.insert(
        a.id.clone(),
        Brain {
            id: a.id.clone(),
            name: a.name.clone(),
            ..Default::default()
        },
    );
    settings_view(hub, device)
}

pub fn delete_acp_agent(
    hub: &Hub,
    device: &str,
    id: &str,
    confirm: bool,
) -> Result<SettingsView, Fault> {
    if !confirm {
        return Err(Fault::Other("confirmation is required".into()));
    }
    let old: AcpAgent = db(hub.store.item_get(ACP_AGENT, id))?
        .and_then(|s| serde_json::from_str(&s).ok())
        .ok_or(Fault::Gone)?;
    if db(hub.store.all::<Agent>())?.iter().any(|a| a.brain == id) {
        return Err(Fault::Other("agents still use this brain".into()));
    }
    db(hub.store.item_drop(ACP_AGENT, id))?;
    crate::run::forget_brain(hub, id);
    hub.live().brains.remove(id);
    audit(hub, "acp.delete", &old.name, &old.name, "deleted")?;
    settings_view(hub, device)
}

pub fn provider_settings(hub: &Hub) -> Result<ProviderSettings, Fault> {
    let mut p: ProviderSettings = load(hub, "provider_settings")?;
    p.acp_agents = acp_agents(hub)?;
    let accounts: Vec<Account> = db(hub.store.all::<Account>())?;
    let mut providers = Vec::new();
    let agents: Vec<Agent> = db(hub.store.all())?;
    for b in hub.all_brains() {
        let accounts_for = accounts
            .iter()
            .filter(|a| {
                Service::of_brain(&b.id).map(Service::canonical) == Some(a.service.canonical())
            })
            .count() as u32;
        let connected = accounts_for > 0 || !b.command.is_empty();
        providers.push(ProviderInfo {
            id: b.id.clone(),
            name: b.name.clone(),
            kind: if hub.config.brain.iter().any(|c| c.id == b.id) {
                "builtin".into()
            } else {
                "acp".into()
            },
            connected,
            accounts: accounts_for,
            detail: String::new(),
            update_state: "unknown".into(),
            models: Vec::new(),
            agents: agents.iter().filter(|a| a.brain == b.id).count() as u32,
            options: crate::pool::options(hub, &b.id),
            can: crate::pool::can(&b.id),
            choices: hub
                .live()
                .brains
                .get(&b.id)
                .and_then(|known| known.settings.iter().find(|s| s.category == "model"))
                .map(|s| s.choices.clone())
                .unwrap_or_default(),
            ..Default::default()
        });
    }
    for svc in [
        Service::Claude,
        Service::Codex,
        Service::Antigravity,
        Service::Opencode,
        Service::Qwen,
    ] {
        let n = accounts
            .iter()
            .filter(|a| a.service.canonical() == svc)
            .count() as u32;
        if n > 0
            && !providers
                .iter()
                .any(|x| x.id == svc.as_str() || Service::of_brain(&x.id) == Some(svc))
        {
            providers.push(ProviderInfo {
                id: svc.as_str().into(),
                name: format!("{svc:?}"),
                kind: "account".into(),
                connected: true,
                accounts: n,
                detail: String::new(),
                update_state: "unknown".into(),
                models: Vec::new(),
                ..Default::default()
            });
        }
    }
    let local_models: Vec<LocalModel> = db(hub.store.setting("local_models"))?
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default();
    let mut local_groups: BTreeMap<String, (String, Vec<String>)> = BTreeMap::new();
    for m in &local_models {
        let key = format!("local:{:?}:{}", m.provider, m.endpoint);
        let entry = local_groups
            .entry(key)
            .or_insert_with(|| (m.provider.clone(), Vec::new()));
        if !entry.1.contains(&m.name) {
            entry.1.push(m.name.clone());
        }
    }
    for (id, (provider, models)) in local_groups {
        providers.push(ProviderInfo {
            id,
            name: if provider == "ollama" {
                "Ollama".into()
            } else {
                "OpenAI compatible".into()
            },
            kind: "local".into(),
            connected: !models.is_empty(),
            accounts: 0,
            detail: format!("{} local model(s)", models.len()),
            update_state: "local".into(),
            models,
            ..Default::default()
        });
    }
    for provider in &mut providers {
        if provider.kind == "account" || provider.kind == "builtin" {
            let mut models: Vec<String> = accounts
                .iter()
                .filter(|a| {
                    Some(a.service) == Service::of_brain(&provider.id)
                        || a.service.as_str() == provider.id
                })
                .map(|a| a.model.trim().to_string())
                .filter(|m| !m.is_empty())
                .collect();
            models.sort();
            models.dedup();
            provider.models = models;
            if provider.accounts > 0 && provider.detail.is_empty() {
                provider.detail = format!("{} configured account(s)", provider.accounts);
            }
        }
        if let Some(text) = db(hub
            .store
            .setting(&format!("provider_check:{}", provider.id)))?
            && let Ok(check) = serde_json::from_str::<ProviderCheck>(&text)
        {
            provider.version = check.version.clone();
            provider.update_state = check.status;
            provider.detail = if check.version.is_empty() {
                check.detail
            } else {
                format!("version {}; {}", check.version, check.detail)
            };
        }
        if provider.update_state == "unknown" && provider.kind == "builtin" {
            provider.update_state = "available".into();
        }
    }
    p.providers = providers;
    p.local_models = local_models;
    p.note = if p.note.is_empty() {
        "Local discovery only checks loopback hosts that you list; no internet request is made."
            .into()
    } else {
        p.note.clone()
    };
    Ok(p)
}

pub fn save_provider_settings(
    hub: &Hub,
    device: &str,
    default_provider: String,
    default_model: String,
    default_effort: String,
    auto_discover_local: bool,
    scan_hosts: Vec<String>,
) -> Result<SettingsView, Fault> {
    let mut p = provider_settings(hub)?;
    for (name, val, most) in [
        ("default provider", &default_provider, 80usize),
        ("default model", &default_model, 160),
        ("default effort", &default_effort, 80),
    ] {
        if val.chars().count() > most || val.chars().any(char::is_control) {
            return Err(Fault::Other(format!("{name} is too long or invalid")));
        }
    }
    if scan_hosts.len() > 16 {
        return Err(Fault::TooMany);
    }
    let mut hosts = Vec::new();
    for h in scan_hosts {
        let h = h.trim();
        if h.is_empty() {
            continue;
        }
        if h.chars().count() > 80 || h.contains(['/', ' ', '@', '?', '#']) {
            return Err(Fault::Other(
                "a local scan host must be a loopback host or host:port".into(),
            ));
        }
        let host = if let Some(rest) = h.strip_prefix('[') {
            rest.split_once(']').map(|(x, _)| x).unwrap_or("")
        } else if h.matches(':').count() == 1 {
            h.split(':').next().unwrap_or(h)
        } else {
            h
        };
        if !matches!(host, "127.0.0.1" | "localhost" | "::1") {
            return Err(Fault::Other(
                "local discovery only allows loopback hosts".into(),
            ));
        }
        if crate::connections::split_host(h).is_none() {
            return Err(Fault::Other("local scan host or port is not valid".into()));
        }
        hosts.push(h.to_string());
    }
    p.default_provider = default_provider.trim().into();
    p.default_model = default_model.trim().into();
    p.default_effort = default_effort.trim().into();
    p.auto_discover_local = auto_discover_local;
    p.scan_hosts = hosts;
    p.acp_agents.clear();
    save(hub, "provider_settings", &p)?;
    audit(hub, "providers.save", "providers", "old", "updated")?;
    settings_view(hub, device)
}

fn refresh_providers(hub: &Hub) -> Result<Vec<LocalModel>, String> {
    crate::connections::refresh_local_models(hub)
}

pub fn do_refresh_providers(hub: &Hub, device: &str) -> Result<SettingsView, Fault> {
    let found = refresh_providers(hub).unwrap_or_default();
    let text = serde_json::to_string(&found).unwrap_or_else(|_| "[]".into());
    db(hub.store.set("local_models", Some(&text)))?;
    let mut p: ProviderSettings = load(hub, "provider_settings")?;
    p.refreshed_at = Some(now());
    p.note = if p.scan_hosts.is_empty() {
        "No local hosts configured. Add a loopback host such as 127.0.0.1:11434.".into()
    } else if found.is_empty() {
        "No local models answered.".into()
    } else {
        format!("{} local models found.", found.len())
    };
    save(hub, "provider_settings", &p)?;
    audit(
        hub,
        "providers.refresh",
        "local models",
        "old",
        &format!("{} found", found.len()),
    )?;
    settings_view(hub, device)
}

// ---------- Storage ----------

fn dir_size(path: &Path) -> u64 {
    let mut total = 0;
    let Ok(rd) = std::fs::read_dir(path) else {
        return 0;
    };
    for entry in rd.flatten() {
        let p = entry.path();
        if let Ok(md) = entry.metadata() {
            if md.is_dir() {
                total += dir_size(&p);
            } else {
                total += md.len();
            }
        }
    }
    total
}

fn disk_free(path: &Path) -> u64 {
    let out = std::process::Command::new("df")
        .arg("-Pk")
        .arg(path)
        .output();
    let Ok(out) = out else {
        return 0;
    };
    let text = String::from_utf8_lossy(&out.stdout);
    text.lines()
        .nth(1)
        .and_then(|l| l.split_whitespace().nth(3))
        .and_then(|n| n.parse::<u64>().ok())
        .map(|kb| kb * 1024)
        .unwrap_or(0)
}

pub fn storage_settings(hub: &Hub) -> Result<StorageSettings, Fault> {
    let mut s: StorageSettings = load(hub, "storage_settings")?;
    if s.cleanup_after_hours == 0 {
        s.cleanup_after_hours = 24;
    }
    Ok(s)
}

pub fn save_storage_settings(
    hub: &Hub,
    device: &str,
    mut s: StorageSettings,
) -> Result<SettingsView, Fault> {
    if s.cleanup_after_hours == 0 || s.cleanup_after_hours > 8760 {
        return Err(Fault::Most(8760));
    }
    if s.max_total_bytes > 1_000_000_000_000_000 {
        return Err(Fault::Most(1000000000000000));
    }
    s.updated = now();
    save(hub, "storage_settings", &s)?;
    audit(
        hub,
        "storage.save",
        "storage",
        "old",
        if s.auto_cleanup {
            "auto cleanup on"
        } else {
            "auto cleanup off"
        },
    )?;
    settings_view(hub, device)
}

pub fn storage_view(hub: &Hub) -> Result<StorageView, Fault> {
    let data = &hub.config.data;
    let db_bytes = ["smidvi.db", "smidvi.db-wal", "smidvi.db-shm"]
        .iter()
        .map(|n| {
            std::fs::metadata(data.join(n))
                .map(|m| m.len())
                .unwrap_or(0)
        })
        .sum();
    let files_bytes = dir_size(&data.join("files"));
    let agents_bytes = dir_size(&data.join("agents"));
    let keys_bytes = dir_size(&data.join("keys"));
    let run_bytes = dir_size(&data.join("run"));
    let accounts_bytes = dir_size(&data.join("accounts"));
    let trash_bytes = dir_size(&data.join("trash"));
    let total_bytes = db_bytes
        + files_bytes
        + agents_bytes
        + keys_bytes
        + run_bytes
        + accounts_bytes
        + trash_bytes;
    let categories = vec![
        StorageCategory {
            id: "chat_history".into(),
            name: "Chat history".into(),
            bytes: db_bytes,
        },
        StorageCategory {
            id: "chat_files".into(),
            name: "Chat files".into(),
            bytes: files_bytes,
        },
        StorageCategory {
            id: "agent_workspaces".into(),
            name: "Agent workspaces".into(),
            bytes: agents_bytes,
        },
        StorageCategory {
            id: "runtimes".into(),
            name: "Provider runtimes".into(),
            bytes: accounts_bytes,
        },
        StorageCategory {
            id: "app_data".into(),
            name: "App data".into(),
            bytes: keys_bytes + run_bytes,
        },
        StorageCategory {
            id: "trash".into(),
            name: "Deleted agents".into(),
            bytes: trash_bytes,
        },
    ];
    let agents = db(hub.store.all::<Agent>())?;
    let chats = db(hub.store.chats())?;
    let messages = db(hub.store.all_messages())?;
    let files = db(hub.store.all_files())?;
    let fmap: HashMap<String, u64> = files.into_iter().map(|f| (f.0, f.1)).collect();
    let mut agent_rows = Vec::new();
    for a in &agents {
        let own_dir = data.join("agents").join(&a.id);
        let dir = dir_size(&own_dir);
        let mut ids = HashSet::new();
        for m in messages
            .iter()
            .filter(|m| m.author == Author::Agent(a.id.clone()))
        {
            for p in &m.parts {
                if let Part::File(f) = p {
                    ids.insert(f.id.clone());
                }
            }
        }
        let file_bytes: u64 = ids.iter().filter_map(|id| fmap.get(id)).sum();
        let chat_count = chats
            .iter()
            .filter(|c| c.members.iter().any(|x| x == &a.id))
            .count() as u32;
        agent_rows.push(AgentStorage {
            agent: a.id.clone(),
            name: a.name.clone(),
            bytes: dir + file_bytes,
            files: ids.len() as u32,
            chats: chat_count,
        });
    }
    agent_rows.sort_by_key(|a| std::cmp::Reverse(a.bytes));
    Ok(StorageView {
        total_bytes,
        disk_free_bytes: disk_free(data),
        measured_at: now(),
        categories,
        agents: agent_rows,
        settings: storage_settings(hub)?,
    })
}

// ---------- Updates, external desktop, google, browser, sites, MCP, experimental, invites, billing ----------

pub fn update_settings(hub: &Hub) -> Result<UpdateSettings, Fault> {
    load(hub, "update_settings")
}

pub fn update_view(hub: &Hub) -> Result<UpdateView, Fault> {
    crate::updates::view(hub)
}

pub fn save_update_settings(
    hub: &Hub,
    device: &str,
    mut s: UpdateSettings,
) -> Result<SettingsView, Fault> {
    s.updated = now();
    save(hub, "update_settings", &s)?;
    audit(hub, "updates.save", "updates", "old", "updated")?;
    settings_view(hub, device)
}

pub fn external_desktop(hub: &Hub) -> Result<ExternalDesktopSettings, Fault> {
    load(hub, "external_desktop")
}

pub fn save_external_desktop(
    hub: &Hub,
    device: &str,
    mut s: ExternalDesktopSettings,
) -> Result<SettingsView, Fault> {
    s.updated = now();
    save(hub, "external_desktop", &s)?;
    audit(
        hub,
        "external_desktop.save",
        "external desktop",
        "old",
        match s.access {
            ExternalDesktop::Nobody => "nobody",
            ExternalDesktop::Admins => "admins",
            ExternalDesktop::All => "all",
        },
    )?;
    settings_view(hub, device)
}

pub fn google_apps(hub: &Hub) -> Result<GoogleAppsSettings, Fault> {
    load(hub, "google_apps")
}

pub fn save_google_apps(
    hub: &Hub,
    device: &str,
    mut s: GoogleAppsSettings,
) -> Result<SettingsView, Fault> {
    s.updated = now();
    save(hub, "google_apps", &s)?;
    audit(
        hub,
        "google.save",
        "google apps",
        "old",
        if s.enabled { "enabled" } else { "disabled" },
    )?;
    settings_view(hub, device)
}

pub fn browser_profiles(hub: &Hub) -> Result<Vec<BrowserProfile>, Fault> {
    let mut v: Vec<BrowserProfile> = db(hub.store.item_all(BROWSER_PROFILE))?
        .into_iter()
        .filter_map(|s| serde_json::from_str(&s).ok())
        .collect();
    v.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(v)
}

pub fn save_browser_profile(
    hub: &Hub,
    device: &str,
    mut p: BrowserProfile,
) -> Result<SettingsView, Fault> {
    p.name = check_name(&p.name, 80, "profile name")?;
    if p.agent.is_empty() || db(hub.store.get::<Agent>(&p.agent))?.is_none() {
        return Err(Fault::Gone);
    }
    if p.proxy.chars().count() > 300 || p.user_agent.chars().count() > 300 {
        return Err(Fault::TooLong);
    }
    if p.proxy.chars().any(char::is_control) || p.user_agent.chars().any(char::is_control) {
        return Err(Fault::Other(
            "browser profile has a control character".into(),
        ));
    }
    if !p.proxy.trim().is_empty() {
        let proxy = url::Url::parse(p.proxy.trim())
            .map_err(|_| Fault::Other("browser proxy is not a valid url".into()))?;
        if !matches!(proxy.scheme(), "http" | "https" | "socks5" | "socks5h") {
            return Err(Fault::Other(
                "browser proxy must be http, https, socks5 or socks5h".into(),
            ));
        }
        if !proxy.username().is_empty() || proxy.password().is_some() {
            return Err(Fault::Other(
                "proxy credentials must not be stored in plain text".into(),
            ));
        }
        p.proxy = proxy.to_string();
    }
    if p.id.is_empty() {
        p.id = random(8);
    } else if !valid_id(&p.id) {
        return Err(Fault::Other("profile id has invalid characters".into()));
    }
    let old = db(hub.store.item_get(BROWSER_PROFILE, &p.id))?
        .and_then(|s| serde_json::from_str::<BrowserProfile>(&s).ok());
    if let Some(o) = &old {
        p.at = o.at;
    } else {
        p.at = now();
    }
    p.updated = now();
    db(hub
        .store
        .item_put(BROWSER_PROFILE, &p.id, &serde_json::to_string(&p).unwrap()))?;
    audit(hub, "browser.save", &p.name, "old", "updated")?;
    settings_view(hub, device)
}

pub fn delete_browser_profile(
    hub: &Hub,
    device: &str,
    id: &str,
    confirm: bool,
) -> Result<SettingsView, Fault> {
    if !confirm {
        return Err(Fault::Other("confirmation is required".into()));
    }
    let old: BrowserProfile = db(hub.store.item_get(BROWSER_PROFILE, id))?
        .and_then(|s| serde_json::from_str(&s).ok())
        .ok_or(Fault::Gone)?;
    db(hub.store.item_drop(BROWSER_PROFILE, id))?;
    audit(hub, "browser.delete", &old.name, &old.name, "deleted")?;
    settings_view(hub, device)
}

pub fn sites(hub: &Hub) -> Result<Vec<Site>, Fault> {
    let mut v: Vec<Site> = db(hub.store.item_all(SITE))?
        .into_iter()
        .filter_map(|s| serde_json::from_str(&s).ok())
        .collect();
    v.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(v)
}

pub fn save_site(hub: &Hub, device: &str, mut s: Site) -> Result<SettingsView, Fault> {
    s.name = check_name(&s.name, 80, "site name")?;
    let url =
        url::Url::parse(s.url.trim()).map_err(|_| Fault::Other("site url is not valid".into()))?;
    if !matches!(url.scheme(), "http" | "https") {
        return Err(Fault::Other("site url must be http or https".into()));
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err(Fault::Other("site url must not contain credentials".into()));
    }
    if s.url.chars().count() > 1000 || s.note.chars().count() > 1000 || s.agents.len() > 100 {
        return Err(Fault::TooLong);
    }
    let agents = db(hub.store.all::<Agent>())?;
    s.agents.retain(|a| agents.iter().any(|x| &x.id == a));
    if s.id.is_empty() {
        s.id = random(8);
    } else if !valid_id(&s.id) {
        return Err(Fault::Other("site id has invalid characters".into()));
    }
    let old =
        db(hub.store.item_get(SITE, &s.id))?.and_then(|x| serde_json::from_str::<Site>(&x).ok());
    if let Some(o) = &old {
        s.at = o.at;
    } else {
        s.at = now();
    }
    s.updated = now();
    db(hub
        .store
        .item_put(SITE, &s.id, &serde_json::to_string(&s).unwrap()))?;
    audit(hub, "site.save", &s.name, "old", &s.url)?;
    settings_view(hub, device)
}

pub fn delete_site(
    hub: &Hub,
    device: &str,
    id: &str,
    confirm: bool,
) -> Result<SettingsView, Fault> {
    if !confirm {
        return Err(Fault::Other("confirmation is required".into()));
    }
    let old: Site = db(hub.store.item_get(SITE, id))?
        .and_then(|s| serde_json::from_str(&s).ok())
        .ok_or(Fault::Gone)?;
    db(hub.store.item_drop(SITE, id))?;
    audit(hub, "site.delete", &old.name, &old.url, "deleted")?;
    settings_view(hub, device)
}

pub fn mcp_access(hub: &Hub) -> Result<McpAccessSettings, Fault> {
    load(hub, "mcp_access")
}

pub fn save_mcp_access(
    hub: &Hub,
    device: &str,
    mut m: McpAccessSettings,
) -> Result<SettingsView, Fault> {
    if m.rules.len() > 100 {
        return Err(Fault::TooMany);
    }
    let agents = db(hub.store.all::<Agent>())?;
    let mut seen = HashSet::new();
    for r in &mut m.rules {
        if r.id.is_empty() {
            r.id = random(8);
        }
        if !valid_id(&r.id) {
            return Err(Fault::Other("MCP rule id has invalid characters".into()));
        }
        if !seen.insert(r.id.clone()) {
            return Err(Fault::Other("MCP rule id is listed twice".into()));
        }
        r.name = check_name(&r.name, 80, "MCP rule name")?;
        r.server = check_name(&r.server, 200, "MCP server")?;
        r.agents.retain(|a| agents.iter().any(|x| &x.id == a));
    }
    m.updated = now();
    save(hub, "mcp_access", &m)?;
    audit(
        hub,
        "mcp.save",
        "MCP access",
        "old",
        if m.enabled { "enabled" } else { "disabled" },
    )?;
    settings_view(hub, device)
}

fn default_flags() -> Vec<FeatureFlag> {
    vec![
        FeatureFlag {
            id: "live_speech".into(),
            enabled: false,
            description: "Live speech providers".into(),
        },
        FeatureFlag {
            id: "browser_automation".into(),
            enabled: false,
            description: "Agents in a browser".into(),
        },
        FeatureFlag {
            id: "proactive_sources".into(),
            enabled: false,
            description: "Proactive source suggestions".into(),
        },
    ]
}

pub fn experimental(hub: &Hub) -> Result<ExperimentalSettings, Fault> {
    let mut e: ExperimentalSettings = load(hub, "experimental")?;
    if e.flags.is_empty() {
        e.flags = default_flags();
    }
    Ok(e)
}

pub fn save_experimental(
    hub: &Hub,
    device: &str,
    mut e: ExperimentalSettings,
) -> Result<SettingsView, Fault> {
    if e.flags.len() > 50 {
        return Err(Fault::TooMany);
    }
    let mut seen = HashSet::new();
    for f in &mut e.flags {
        f.id = check_name(&f.id, 48, "flag id")?;
        if !valid_id(&f.id) {
            return Err(Fault::Other("flag id has invalid characters".into()));
        }
        if !seen.insert(f.id.clone()) {
            return Err(Fault::Other("flag id is listed twice".into()));
        }
        f.description = f.description.chars().take(300).collect();
    }
    e.updated = now();
    save(hub, "experimental", &e)?;
    audit(hub, "experimental.save", "experimental", "old", "updated")?;
    settings_view(hub, device)
}

pub fn invites(hub: &Hub) -> Result<Vec<Invite>, Fault> {
    let mut v: Vec<Invite> = db(hub.store.item_all(INVITE))?
        .into_iter()
        .filter_map(|s| serde_json::from_str(&s).ok())
        .collect();
    v.sort_by_key(|a| std::cmp::Reverse(a.at));
    Ok(v)
}

pub fn create_invite(
    hub: &Hub,
    label: String,
    role: String,
    hours: u32,
    max_uses: u32,
) -> Result<InviteMade, Fault> {
    let label = check_name(&label, 80, "invite label")?;
    let role = check_name(&role, 40, "invite role")?;
    if !crate::members::valid_role(&role) {
        return Err(Fault::Other("invite role is member or viewer".into()));
    }
    if !(1..=24 * 30).contains(&hours) {
        return Err(Fault::Most(720));
    }
    if !(1..=100).contains(&max_uses) {
        return Err(Fault::Most(100));
    }
    let id = random(8);
    let code = random(16).to_uppercase();
    let at = now();
    let invite = Invite {
        id: id.clone(),
        label,
        role,
        until: at + i64::from(hours) * 3_600_000,
        max_uses,
        uses: 0,
        revoked: false,
        at,
    };
    db(hub
        .store
        .item_put(INVITE, &id, &serde_json::to_string(&invite).unwrap()))?;
    db(hub
        .store
        .item_data_put(INVITE_CODE, &id, &crate::reply::sha(code.as_bytes())))?;
    audit(
        hub,
        "invite.create",
        &invite.label,
        "none",
        &format!("expires {} max uses {}", invite.until, max_uses),
    )?;
    Ok(InviteMade { invite, code })
}

/// Consumes one use of a valid invitation and returns it.
pub fn redeem_invite(hub: &Hub, code: &str) -> Result<Invite, Fault> {
    let code = code.trim().to_uppercase();
    if code.is_empty() || code.len() > 80 || code.chars().any(char::is_control) {
        return Err(Fault::BadCode);
    }
    let wanted = crate::reply::sha(code.as_bytes());
    let mut found: Option<Invite> = None;
    for inv in invites(hub)? {
        let stored = db(hub.store.item_data_get(INVITE_CODE, &inv.id))?;
        if stored.as_deref() == Some(wanted.as_str()) {
            found = Some(inv);
            break;
        }
    }
    let mut inv = found.ok_or(Fault::BadCode)?;
    let at = now();
    if inv.revoked || inv.until <= at || inv.uses >= inv.max_uses {
        return Err(Fault::BadCode);
    }
    inv.uses += 1;
    db(hub.store.item_put(
        INVITE,
        &inv.id,
        &serde_json::to_string(&inv).map_err(|e| Fault::Other(e.to_string()))?,
    ))?;
    audit(
        hub,
        "invite.use",
        &inv.label,
        &format!("{} uses", inv.uses.saturating_sub(1)),
        &format!("{} uses", inv.uses),
    )?;
    Ok(inv)
}

pub fn revoke_invite(hub: &Hub, device: &str, id: &str) -> Result<SettingsView, Fault> {
    let mut inv: Invite = db(hub.store.item_get(INVITE, id))?
        .and_then(|s| serde_json::from_str(&s).ok())
        .ok_or(Fault::Gone)?;
    inv.revoked = true;
    db(hub
        .store
        .item_put(INVITE, id, &serde_json::to_string(&inv).unwrap()))?;
    audit(hub, "invite.revoke", &inv.label, "active", "revoked")?;
    settings_view(hub, device)
}

pub fn save_billing(
    hub: &Hub,
    device: &str,
    mut b: BillingSettings,
) -> Result<SettingsView, Fault> {
    if b.ask_above > 1_000_000 || b.balance > 1_000_000_000 {
        return Err(Fault::Most(1000000000));
    }
    let old = billing_settings(hub)?;
    b.updated = now();
    save(hub, "billing", &b)?;
    let mut d = agent_defaults(hub)?;
    d.credits_enabled = b.credits_enabled;
    d.ask_above_credits = b.ask_above as u32;
    d.updated = b.updated;
    save(hub, "agent_defaults", &d)?;
    audit(
        hub,
        "billing.save",
        "credits",
        &format!("enabled {} balance {}", old.credits_enabled, old.balance),
        &format!("enabled {} balance {}", b.credits_enabled, b.balance),
    )?;
    settings_view(hub, device)
}

pub fn audit_page(
    hub: &Hub,
    query: &str,
    action: &str,
    before: Option<Time>,
    limit: u32,
) -> Result<AuditPage, Fault> {
    let limit = if limit == 0 { 100 } else { limit.min(200) } as usize;
    let q = query.trim().to_lowercase();
    let all = db(hub.store.audit_all())?;
    let mut matched = Vec::new();
    for e in all {
        if before.is_some_and(|b| e.at >= b) {
            continue;
        }
        if !action.is_empty()
            && !(e.action == action || e.action.starts_with(&format!("{action}.")))
        {
            continue;
        }
        if !q.is_empty() {
            let hay = format!(
                "{} {} {} {} {}",
                e.actor, e.action, e.target, e.before, e.after
            )
            .to_lowercase();
            if !hay.contains(&q) {
                continue;
            }
        }
        matched.push(e);
    }
    let more = matched.len() > limit;
    matched.truncate(limit);
    Ok(AuditPage {
        entries: matched,
        more,
    })
}

// ---------- Aggregate ----------

pub fn settings_view(hub: &Hub, device: &str) -> Result<SettingsView, Fault> {
    let prof = profile(hub)?;
    let stats = stats(hub)?;
    let preferences = preferences(hub, device)?;
    let shortcuts = shortcuts(hub, device)?;
    let proactivity = proactivity(hub)?;
    let server = server_general(hub)?;
    let providers = provider_settings(hub)?;
    let personality = personality(hub)?;
    let defaults = agent_defaults(hub)?;
    let memory = memory_settings(hub)?;
    let storage = storage_view(hub)?;
    let updates = update_view(hub)?;
    let external_desktop = external_desktop(hub)?;
    let google_apps = google_apps(hub)?;
    let browser_profiles = browser_profiles(hub)?;
    let sites = sites(hub)?;
    let mcp_access = mcp_access(hub)?;
    let experimental = experimental(hub)?;
    let invites = invites(hub)?;
    let billing = BillingView {
        settings: billing_settings(hub)?,
        usage: stats.clone(),
    };
    let roles = roles(hub)?;
    let members = members(hub)?;
    let vault_count = crate::vault_items::count(hub)?;
    let audit_count = db(hub.store.audit_count())?;
    Ok(SettingsView {
        profile: prof,
        stats,
        preferences,
        shortcuts,
        proactivity,
        server,
        providers,
        personality,
        defaults,
        memory,
        storage,
        updates,
        external_desktop,
        google_apps,
        browser_profiles,
        sites,
        mcp_access,
        experimental,
        invites,
        billing,
        roles,
        members,
        vault_count,
        audit_count,
    })
}

pub fn zone(hub: &Hub) -> String {
    agent_defaults(hub)
        .ok()
        .map(|d| d.timezone)
        .filter(|z| !z.is_empty())
        .unwrap_or_else(|| hub.config.zone.clone())
}

pub fn notice_allowed(
    hub: &Hub,
    device: &str,
    kind: &str,
    chat: &str,
    agent: Option<&str>,
) -> bool {
    let Ok(p) = preferences(hub, device) else {
        return true;
    };
    let n = &p.notifications;
    let category = match kind {
        "question" => n.questions,
        "approval" => n.approvals,
        "signin" => n.signin_requests,
        "handoff" => n.browser_handoffs,
        "answer" => n.answers,
        "thread_answer" => n.thread_replies,
        "failed" => n.failures,
        "routine_failed" => n.routine_results,
        "proactive" => n.proactivity,
        _ => true,
    };
    if !category {
        return false;
    }
    if n.exceptions.iter().any(|e| {
        e.mute
            && (e.target == "server"
                || (!chat.is_empty() && e.target == format!("chat:{chat}"))
                || agent.is_some_and(|a| e.target == format!("agent:{a}")))
    }) {
        return false;
    }
    if n.away_only && !hub.device_is_away(device, n.away_after_seconds) {
        return false;
    }
    true
}

pub fn instruction_extras(hub: &Hub, agent: &Agent) -> String {
    let mut s = String::new();
    if let Ok(p) = personality(hub)
        && p.own_behavior
    {
        s.push_str("\n\nHow to answer and behave:");
        s.push_str(match p.answer_style {
            AnswerStyle::Natural => {
                " use a natural, concise style with short progress updates when useful."
            }
            AnswerStyle::Classic => " answer once, clearly, when you are done.",
        });
        if !p.about_me.trim().is_empty() {
            s.push_str(&format!("\nAbout the owner:\n{}", p.about_me.trim()));
        }
        if !p.rules.trim().is_empty() {
            s.push_str(&format!("\nRules for every agent:\n{}", p.rules.trim()));
        }
    }
    if let Ok(d) = agent_defaults(hub) {
        let o = d.agents.iter().find(|o| o.agent == agent.id);
        let local = o.and_then(|x| x.local_scripts).unwrap_or(d.local_scripts);
        let chats = o
            .and_then(|x| x.start_new_chats)
            .unwrap_or(d.start_new_chats);
        let plan = o
            .and_then(|x| x.plan_before_long_tasks)
            .unwrap_or(d.plan_before_long_tasks);
        let steer = o
            .and_then(|x| x.steer_while_working.clone())
            .unwrap_or_else(|| d.steer_while_working.clone());
        s.push_str(&format!(
            "\nAgent policy: local scripts {}; start new chats {}; plan before long tasks {}; steering while working: {}; mention Smidvi in commits: {}.",
            if local { "allowed" } else { "not allowed" },
            if chats { "allowed" } else { "not allowed" },
            if plan { "yes" } else { "no" },
            steer,
            if d.include_in_commits { "yes" } else { "no" },
        ));
        if let Some(v) = d.voices.iter().find(|v| v.agent == agent.id) {
            s.push_str(&format!(
                "\nVoice preferences: spoken chat = {}, spoken answers = {}.",
                if v.speech.is_empty() {
                    "default"
                } else {
                    &v.speech
                },
                if v.answer.is_empty() {
                    "default"
                } else {
                    &v.answer
                }
            ));
        }
    }
    if let Ok(p) = proactivity(hub)
        && p.enabled
    {
        s.push_str(
            "\nProactivity is on. You may suggest proactive ideas only in the enabled categories:",
        );
        let mut any = false;
        for (on, name) in [
            (p.deadlines, "deadlines"),
            (p.answers, "answers"),
            (p.next_steps, "next steps"),
            (p.ideas, "ideas"),
        ] {
            if on {
                s.push_str(&format!(" {name};"));
                any = true;
            }
        }
        if !any {
            s.push_str(" none; do not start proactive suggestions.");
        }
        if !p.primary_agent.is_empty() && p.primary_agent != agent.id {
            s.push_str("\nAnother agent is the primary proactive agent.");
        }
    } else {
        s.push_str("\nDo not start unsolicited proactive suggestions.");
    }
    if let Ok(m) = memory_settings(hub) {
        s.push_str(&format!(
            "\nMemory policy: keep at most {} memories per agent; review memories about every {} turns; skills per agent {}; skill learning {}; learning from the browser {}.",
            m.memories_per_agent,
            m.review_every_turns,
            m.skills_per_agent,
            match m.skill_learning {
                SkillLearning::Off => "off",
                SkillLearning::Ask => "propose for owner approval",
                SkillLearning::Auto => "automatic",
            },
            if m.learn_from_browser { "allowed" } else { "not allowed" },
        ));
    }
    if let Ok(list) = sites(hub) {
        let mine: Vec<&Site> = list
            .iter()
            .filter(|s| s.agents.is_empty() || s.agents.contains(&agent.id))
            .collect();
        if !mine.is_empty() {
            s.push_str("\nSaved sites for this agent:");
            for site in mine {
                s.push_str(&format!("\n- {}: {}", site.name, site.url));
            }
        }
    }
    if let Ok(profiles) = browser_profiles(hub) {
        let mine: Vec<&BrowserProfile> = profiles
            .iter()
            .filter(|p| p.enabled && p.agent == agent.id)
            .collect();
        if !mine.is_empty() {
            s.push_str("\nBrowser profiles configured for this agent:");
            for p in mine {
                s.push_str(&format!("\n- {}", p.name));
            }
        }
    }
    s
}

#[allow(dead_code)]
fn _unused(_: BTreeMap<String, String>) {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use crate::store::Store;
    use std::sync::Arc;

    fn temp_hub() -> (Arc<Hub>, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("smidvi-settings-{}", random(6)));
        std::fs::create_dir_all(dir.join("files")).unwrap();
        let text = format!(
            "listen='127.0.0.1:1'\ndata='{}'\nweb='/w'\nzone='Europe/Amsterdam'\ntrusted_proxy='127.0.0.1'\n[[brain]]\nid='plain'\nname='Plain'\ncommand='true'\n",
            dir.display()
        );
        let config = Config::parse(&text).unwrap();
        let store = Store::open(&dir.join("smidvi.db")).unwrap();
        store.claim("Sam", "$argon2id$x").unwrap();
        store.set("rights_mode", Some("full")).unwrap();
        let hub = Arc::new(Hub::new(config, store).unwrap());
        (hub, dir)
    }

    fn sample_agent(id: &str) -> Agent {
        Agent {
            id: id.into(),
            name: id.into(),
            brain: "plain".into(),
            ..Default::default()
        }
    }

    #[test]
    fn safe_defaults_and_aggregate_view() {
        let (hub, dir) = temp_hub();
        let v = settings_view(&hub, "dev1").unwrap();
        assert_eq!(v.server.server_name, "Smidvi");
        assert!(!v.server.external_content && !v.server.email_enabled);
        assert!(!v.proactivity.enabled && !v.proactivity.deadlines && !v.proactivity.ideas);
        assert!(!v.google_apps.enabled);
        assert!(!v.defaults.credits_enabled && !v.defaults.local_scripts);
        assert!(!v.defaults.gemini_key_set);
        assert_eq!(v.external_desktop.access, ExternalDesktop::Nobody);
        assert!(v.updates.host_managed && v.updates.checked_at.is_none());
        assert!(!v.storage.settings.auto_cleanup);
        assert_eq!(v.memory.skill_learning, SkillLearning::Ask);
        assert_eq!(v.memory.memories_per_agent, 512);
        assert_eq!(v.preferences.theme, ThemeChoice::System);
        assert!(!v.preferences.notifications.share_usage_metadata);
        assert_eq!(v.roles.len(), 1);
        assert_eq!(v.roles[0].id, ROLE_EVERYONE);
        assert!(v.roles[0].builtin);
        assert_eq!(v.members.len(), 1);
        assert!(v.members[0].owner);
        assert_eq!(v.audit_count, 0);
        assert_eq!(v.vault_count, 0);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn the_menu_is_kept_and_tidied() {
        let (hub, _dir) = temp_hub();
        assert_eq!(menu(&hub), Menu::default());
        let of = |l: &[&str]| l.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        save_menu(
            &hub,
            Menu {
                order: of(&["ssh", "chats", "ssh", "nonsense"]),
                hidden: of(&["chats", "email", "email", "nonsense"]),
            },
        )
        .unwrap();
        let m = menu(&hub);
        assert_eq!(m.order.len(), MENU.len());
        assert_eq!(&m.order[..3], ["ssh", "chats", "agents"]);
        assert_eq!(m.hidden, ["email"]);
        let many = Menu {
            order: vec!["x".into(); 101],
            ..Menu::default()
        };
        assert!(matches!(save_menu(&hub, many), Err(Fault::TooMany)));
        assert_eq!(menu(&hub), m);
        // The usual order is stored as nothing, so later versions can still improve it.
        save_menu(
            &hub,
            Menu {
                order: of(&MENU),
                hidden: Vec::new(),
            },
        )
        .unwrap();
        assert_eq!(menu(&hub), Menu::default());
        hub.store.set("menu", Some("{broken")).unwrap();
        assert_eq!(menu(&hub), Menu::default());
    }

    #[test]
    fn profile_preferences_notifications_and_shortcuts() {
        let (hub, dir) = temp_hub();
        let v = save_profile(
            &hub,
            "dev1",
            ProfileEdit {
                display_name: "Sam Example".into(),
                bio: "Eigenaar".into(),
                avatar_file: String::new(),
                share_enabled: true,
            },
        )
        .unwrap();
        assert_eq!(v.profile.display_name, "Sam Example");
        assert!(v.profile.share_enabled && !v.profile.share_id.is_empty());

        let mut p = preferences(&hub, "dev1").unwrap();
        assert_eq!(p.language, LanguageChoice::En);
        p.theme = ThemeChoice::Dark;
        p.language = LanguageChoice::Nl;
        p.chat_width = WidthChoice::Wide;
        p.push_to_talk = vec!["Ctrl+Space".into()];
        p.notifications.questions = false;
        p.notifications.exceptions.push(NotificationException {
            target: "chat:c1".into(),
            mute: true,
        });
        let err = save_preferences(&hub, "dev1", p.clone()).unwrap_err();
        assert!(matches!(err, Fault::Gone));
        p.notifications.exceptions.clear();
        let v = save_preferences(&hub, "dev1", p).unwrap();
        assert_eq!(v.preferences.theme, ThemeChoice::Dark);
        assert_eq!(
            preferences(&hub, "dev2").unwrap().theme,
            ThemeChoice::System
        );
        assert!(!notice_allowed(&hub, "dev1", "question", "c1", None));
        assert!(notice_allowed(&hub, "dev1", "answer", "c1", None));
        assert!(notice_allowed(&hub, "dev2", "question", "c1", None));

        let mut n = preferences(&hub, "dev1").unwrap().notifications;
        n.questions = true;
        n.exceptions.push(NotificationException {
            target: "agent:a1".into(),
            mute: true,
        });
        // No such agent: refused and nothing changes.
        assert!(save_notifications(&hub, "dev1", n.clone()).is_err());
        let a = sample_agent("a1");
        hub.store.put(&a).unwrap();
        save_notifications(&hub, "dev1", n).unwrap();
        assert!(!notice_allowed(&hub, "dev1", "answer", "c1", Some("a1")));
        assert!(notice_allowed(&hub, "dev1", "answer", "c2", Some("a2")));

        let list = vec![Shortcut {
            action: "search".into(),
            keys: "Ctrl+K".into(),
        }];
        save_shortcuts(&hub, "dev1", list.clone()).unwrap();
        assert_eq!(shortcuts(&hub, "dev1").unwrap(), list);
        assert!(
            save_shortcuts(
                &hub,
                "dev1",
                vec![
                    Shortcut {
                        action: "x".into(),
                        keys: "a".into()
                    },
                    Shortcut {
                        action: "x".into(),
                        keys: "b".into()
                    }
                ]
            )
            .is_err()
        );
        let page = audit_page(&hub, "profile", "", None, 50).unwrap();
        assert!(page.entries.iter().any(|e| e.action == "profile.save"));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn personality_proactivity_and_agent_policy_reach_the_prompt() {
        let (hub, dir) = temp_hub();
        let a = sample_agent("a1");
        hub.store.put(&a).unwrap();
        let mut p = personality(&hub).unwrap();
        p.about_me = "De eigenaar houdt van korte antwoorden.".into();
        p.rules = "Nooit geheimen tonen.".into();
        p.answer_style = AnswerStyle::Classic;
        save_personality(&hub, "d", p).unwrap();
        let mut pr = proactivity(&hub).unwrap();
        save_proactivity(&hub, "d", pr.clone()).unwrap();
        let text = instruction_extras(&hub, &a);
        assert!(text.contains("Nooit geheimen tonen."));
        assert!(text.contains("Classic") || text.contains("answer once"));
        assert!(text.contains("Do not start unsolicited proactive suggestions"));
        pr.enabled = true;
        pr.deadlines = true;
        save_proactivity(&hub, "d", pr).unwrap();
        let text = instruction_extras(&hub, &a);
        assert!(text.contains("deadlines"));
        let mut d = agent_defaults(&hub).unwrap();
        d.local_scripts = true;
        d.start_new_chats = false;
        d.include_in_commits = true;
        d.agents.push(AgentPolicyOverride {
            agent: "a1".into(),
            local_scripts: Some(false),
            start_new_chats: None,
            plan_before_long_tasks: None,
            steer_while_working: None,
        });
        d.voices.push(AgentVoice {
            agent: "a1".into(),
            speech: "Klassiek".into(),
            answer: "Zacht".into(),
        });
        save_agent_defaults(&hub, "d", d).unwrap();
        let text = instruction_extras(&hub, &a);
        assert!(text.contains("local scripts not allowed"));
        assert!(text.contains("start new chats not allowed"));
        assert!(text.contains("mention Smidvi in commits: yes"));
        assert!(text.contains("Klassiek"));
        assert!(
            save_agent_defaults(
                &hub,
                "d",
                AgentDefaults {
                    timezone: "Not/AZone".into(),
                    ..Default::default()
                }
            )
            .is_err()
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn providers_storage_updates_external_sites_and_invites() {
        let (hub, dir) = temp_hub();
        let a = sample_agent("a1");
        hub.store.put(&a).unwrap();
        let mut acp = AcpAgent {
            id: "mine".into(),
            name: "Mijn ACP".into(),
            command: "/bin/true".into(),
            args: vec!["--acp".into()],
            description: "test".into(),
            at: 0,
            updated: 0,
        };
        let v = save_acp_agent(&hub, "d", acp.clone()).unwrap();
        assert!(v.providers.acp_agents.iter().any(|x| x.id == "mine"));
        assert!(hub.find_brain("mine").is_some());
        assert!(save_acp_agent(&hub, "d", acp.clone()).is_ok());
        acp.id = "plain".into();
        assert!(save_acp_agent(&hub, "d", acp).is_err());
        assert!(
            save_provider_settings(
                &hub,
                "d",
                String::new(),
                "model".into(),
                String::new(),
                true,
                vec!["8.8.8.8:11434".into()]
            )
            .is_err()
        );
        let v = save_provider_settings(
            &hub,
            "d",
            "plain".into(),
            "m".into(),
            "low".into(),
            true,
            vec!["127.0.0.1:11434".into()],
        )
        .unwrap();
        assert_eq!(v.providers.default_model, "m");
        let v = refresh_provider_for_test(&hub);
        assert!(v.providers.refreshed_at.is_some());
        assert!(delete_acp_agent(&hub, "d", "mine", false).is_err());
        assert!(
            delete_acp_agent(&hub, "d", "mine", true)
                .unwrap()
                .providers
                .acp_agents
                .is_empty()
        );

        std::fs::write(hub.config.data.join("files").join("x.txt"), vec![7u8; 1234]).unwrap();
        let before = storage_view(&hub).unwrap().total_bytes;
        assert!(before >= 1234);
        let mut s = storage_settings(&hub).unwrap();
        s.auto_cleanup = true;
        assert!(
            save_storage_settings(&hub, "d", s)
                .unwrap()
                .storage
                .settings
                .auto_cleanup
        );
        let u = crate::updates::view(&hub).unwrap();
        assert!(u.host_managed);
        assert!(u.detail.contains("desktop app updates itself"));
        let ed = save_external_desktop(
            &hub,
            "d",
            ExternalDesktopSettings {
                access: ExternalDesktop::Admins,
                updated: 0,
            },
        )
        .unwrap();
        assert_eq!(ed.external_desktop.access, ExternalDesktop::Admins);
        assert!(
            save_google_apps(
                &hub,
                "d",
                GoogleAppsSettings {
                    enabled: true,
                    updated: 0
                }
            )
            .unwrap()
            .google_apps
            .enabled
        );
        let bp = BrowserProfile {
            id: String::new(),
            name: "Werk".into(),
            agent: "a1".into(),
            proxy: "http://127.0.0.1:8080".into(),
            user_agent: "UA".into(),
            enabled: true,
            at: 0,
            updated: 0,
        };
        let v = save_browser_profile(&hub, "d", bp).unwrap();
        let bpid = v.browser_profiles[0].id.clone();
        assert!(delete_browser_profile(&hub, "d", &bpid, false).is_err());
        assert!(
            delete_browser_profile(&hub, "d", &bpid, true)
                .unwrap()
                .browser_profiles
                .is_empty()
        );
        let site = Site {
            id: String::new(),
            name: "Docs".into(),
            url: "https://example.com/docs".into(),
            note: "lezen".into(),
            agents: vec!["a1".into()],
            at: 0,
            updated: 0,
        };
        let v = save_site(&hub, "d", site).unwrap();
        let sid = v.sites[0].id.clone();
        assert!(
            save_site(
                &hub,
                "d",
                Site {
                    name: "Bad".into(),
                    url: "file:///etc/passwd".into(),
                    ..Default::default()
                }
            )
            .is_err()
        );
        assert!(delete_site(&hub, "d", &sid, true).unwrap().sites.is_empty());
        let mcp = save_mcp_access(
            &hub,
            "d",
            McpAccessSettings {
                enabled: true,
                rules: vec![McpRule {
                    id: String::new(),
                    name: "Docs".into(),
                    server: "docs".into(),
                    agents: vec!["a1".into()],
                    access: RoleAccess::Chat,
                }],
                updated: 0,
            },
        )
        .unwrap();
        assert!(mcp.mcp_access.enabled && mcp.mcp_access.rules.len() == 1);
        let exp = save_experimental(
            &hub,
            "d",
            ExperimentalSettings {
                flags: vec![FeatureFlag {
                    id: "live_speech".into(),
                    enabled: true,
                    description: "x".into(),
                }],
                updated: 0,
            },
        )
        .unwrap();
        assert!(exp.experimental.flags[0].enabled);
        let made = create_invite(&hub, "Vriend".into(), "member".into(), 24, 1).unwrap();
        assert!(made.code.len() >= 8 && made.invite.uses == 0);
        assert!(revoke_invite(&hub, "d", &made.invite.id).unwrap().invites[0].revoked);
        let bill = save_billing(
            &hub,
            "d",
            BillingSettings {
                credits_enabled: true,
                balance: 100,
                ask_above: 50,
                updated: 0,
            },
        )
        .unwrap();
        assert!(bill.billing.settings.credits_enabled && bill.defaults.credits_enabled);
        let audit = audit_page(&hub, "invite", "invite", None, 50).unwrap();
        assert!(!audit.entries.is_empty());
        std::fs::remove_dir_all(dir).unwrap();
    }

    fn refresh_provider_for_test(hub: &Arc<Hub>) -> SettingsView {
        do_refresh_providers(hub, "d").unwrap()
    }

    #[tokio::test]
    async fn roles_and_agent_limit_are_enforced() {
        let (hub, dir) = temp_hub();
        let mut d = agent_defaults(&hub).unwrap();
        d.max_agents = 1;
        save_agent_defaults(&hub, "dev", d).unwrap();
        let a = hub
            .save_agent(Agent {
                name: "One".into(),
                brain: "plain".into(),
                ..Default::default()
            })
            .await
            .unwrap();
        let err = hub
            .save_agent(Agent {
                name: "Two".into(),
                brain: "plain".into(),
                ..Default::default()
            })
            .await
            .unwrap_err();
        assert!(format!("{err:?}").contains("limit of 1"));
        assert_eq!(agent_access(&hub, &a.id).unwrap(), RoleAccess::Manage);
        let everyone = roles(&hub)
            .unwrap()
            .into_iter()
            .find(|r| r.id == ROLE_EVERYONE)
            .unwrap();
        let mut custom = Role {
            id: String::new(),
            name: "Chatters".into(),
            description: "only chat".into(),
            ..Default::default()
        };
        custom.agents.push(AgentAccess {
            agent: a.id.clone(),
            access: RoleAccess::Chat,
        });
        let saved = save_role(&hub, custom).unwrap();
        assert_eq!(agent_access(&hub, &a.id).unwrap(), RoleAccess::Manage);
        let mut none = saved.clone();
        none.agents[0].access = RoleAccess::None;
        let saved = save_role(&hub, none).unwrap();
        let _ = everyone;
        // Everyone still grants Manage; remove it there too to test None.
        let mut ev = roles(&hub)
            .unwrap()
            .into_iter()
            .find(|r| r.id == ROLE_EVERYONE)
            .unwrap();
        ev.agents.retain(|x| x.agent != a.id);
        save_role(&hub, ev).unwrap();
        assert_eq!(agent_access(&hub, &a.id).unwrap(), RoleAccess::None);
        assert!(delete_role(&hub, ROLE_EVERYONE, true).is_err());
        assert!(delete_role(&hub, &saved.id, false).is_err());
        delete_role(&hub, &saved.id, true).unwrap();
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn notification_filters_check_away_and_category() {
        let (hub, dir) = temp_hub();
        let mut prefs = preferences(&hub, "phone").unwrap();
        prefs.notifications.away_only = true;
        prefs.notifications.away_after_seconds = 0;
        prefs.notifications.proactivity = false;
        db(hub
            .store
            .set("prefs:phone", Some(&serde_json::to_string(&prefs).unwrap())))
        .unwrap();
        assert!(notice_allowed(&hub, "phone", "answer", "chat1", None));
        let app = hub.test_open_app("phone");
        hub.test_viewing(app, Some("chat1"));
        assert!(!notice_allowed(&hub, "phone", "answer", "chat1", None));
        hub.test_viewing(app, None);
        assert!(notice_allowed(&hub, "phone", "answer", "chat1", None));
        assert!(!notice_allowed(&hub, "phone", "proactive", "chat1", None));
        prefs.notifications.proactivity = true;
        prefs.notifications.exceptions = vec![smidvi_shared::NotificationException {
            target: "agent:a1".into(),
            mute: true,
        }];
        db(hub
            .store
            .set("prefs:phone", Some(&serde_json::to_string(&prefs).unwrap())))
        .unwrap();
        assert!(!notice_allowed(
            &hub,
            "phone",
            "answer",
            "chat1",
            Some("a1")
        ));
        assert!(notice_allowed(&hub, "phone", "answer", "chat1", Some("a2")));
        hub.test_close_app(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn usage_uses_recorded_fallback_model_for_same_brain() {
        let dir = std::env::temp_dir().join(format!("smidvi-settings-fb2-{}", random(6)));
        std::fs::create_dir_all(dir.join("files")).unwrap();
        let text = format!(
            "listen='127.0.0.1:1'\ndata='{}'\nweb='/w'\nzone='Europe/Amsterdam'\ntrusted_proxy='127.0.0.1'\n[[brain]]\nid='plain'\nname='Plain'\ncommand='true'\n",
            dir.display()
        );
        let config = Config::parse(&text).unwrap();
        let store = Store::open(&dir.join("smidvi.db")).unwrap();
        store.claim("Sam", "$argon2id$x").unwrap();
        store.set("rights_mode", Some("full")).unwrap();
        let hub = Arc::new(Hub::new(config, store).unwrap());
        let mut opts = Options::new();
        opts.insert("model".into(), serde_json::json!("large"));
        let mut large = Options::new();
        large.insert("model".into(), serde_json::json!("large"));
        let mut small = Options::new();
        small.insert("model".into(), serde_json::json!("small"));
        let a = hub
            .save_agent(Agent {
                name: "Lead".into(),
                brain: "plain".into(),
                options: opts,
                fallbacks: vec![
                    AgentModel {
                        brain: "plain".into(),
                        options: large,
                        account: None,
                        local_login: false,
                    },
                    AgentModel {
                        brain: "plain".into(),
                        options: small,
                        account: None,
                        local_login: false,
                    },
                ],
                ..Default::default()
            })
            .await
            .unwrap();
        let chat = hub
            .store
            .all::<Chat>()
            .unwrap()
            .into_iter()
            .find(|c| c.kind == ChatKind::Direct && c.members.first() == Some(&a.id))
            .unwrap();
        hub.store
            .add(&Message {
                id: "fb2".into(),
                chat: chat.id.clone(),
                author: Author::Agent(a.id.clone()),
                at: clock::now(),
                parts: vec![
                    Part::Text("Fallback answer content".into()),
                    Part::Notice {
                        level: Level::Info,
                        text: "#failover plain\tsmall\t-\t2".into(),
                    },
                ],
                state: MessageState::Done,
                ..Default::default()
            })
            .unwrap();
        let view = stats(&hub).unwrap();
        assert!(view.models.iter().any(|m| m.name == "small" && m.value > 0));
        assert!(!view.models.iter().any(|m| m.name == "large" && m.value > 0));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn usage_attributes_failover_messages_to_backup_provider_and_model() {
        let dir = std::env::temp_dir().join(format!("smidvi-settings-fb-{}", random(6)));
        std::fs::create_dir_all(dir.join("files")).unwrap();
        let text = format!(
            "listen='127.0.0.1:1'\ndata='{}'\nweb='/w'\nzone='Europe/Amsterdam'\ntrusted_proxy='127.0.0.1'\n[[brain]]\nid='plain'\nname='Plain'\ncommand='true'\n[[brain]]\nid='backup'\nname='Backup'\ncommand='true'\n",
            dir.display()
        );
        let config = Config::parse(&text).unwrap();
        let store = Store::open(&dir.join("smidvi.db")).unwrap();
        store.claim("Sam", "$argon2id$x").unwrap();
        store.set("rights_mode", Some("full")).unwrap();
        let hub = Arc::new(Hub::new(config, store).unwrap());
        let mut opts = Options::new();
        opts.insert("model".into(), serde_json::json!("large"));
        let mut fb_opts = Options::new();
        fb_opts.insert("model".into(), serde_json::json!("mini"));
        let a = hub
            .save_agent(Agent {
                name: "Lead".into(),
                brain: "plain".into(),
                options: opts,
                fallbacks: vec![AgentModel {
                    brain: "backup".into(),
                    options: fb_opts,
                    account: None,
                    local_login: false,
                }],
                ..Default::default()
            })
            .await
            .unwrap();
        let chat = hub
            .store
            .all::<Chat>()
            .unwrap()
            .into_iter()
            .find(|c| c.kind == ChatKind::Direct && c.members.first() == Some(&a.id))
            .unwrap();
        let now = clock::now();
        hub.store
            .add(&Message {
                id: "m1".into(),
                chat: chat.id.clone(),
                author: Author::Agent(a.id.clone()),
                at: now,
                parts: vec![Part::Text("Primary answer text here".into())],
                state: MessageState::Done,
                ..Default::default()
            })
            .unwrap();
        hub.store
            .add(&Message {
                id: "m2".into(),
                chat: chat.id.clone(),
                author: Author::Agent(a.id.clone()),
                at: now,
                parts: vec![
                    Part::Text("Fallback answer text here".into()),
                    Part::Notice {
                        level: Level::Info,
                        text: "#failover backup".into(),
                    },
                ],
                state: MessageState::Done,
                ..Default::default()
            })
            .unwrap();
        let view = stats(&hub).unwrap();
        assert!(
            view.providers
                .iter()
                .any(|p| p.name == "plain" && p.value > 0)
        );
        assert!(
            view.providers
                .iter()
                .any(|p| p.name == "backup" && p.value > 0)
        );
        assert!(view.models.iter().any(|m| m.name == "large" && m.value > 0));
        assert!(view.models.iter().any(|m| m.name == "mini" && m.value > 0));
        let _ = std::fs::remove_dir_all(dir);
    }
}
