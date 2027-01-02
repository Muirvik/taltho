//! What the owner chose for each AI, and its accounts as a pool: which one an agent gets,
//! and which one rests after it reached a limit.

use std::collections::HashMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use smidvi_shared::*;

use crate::clock;
use crate::hub::{Hub, db};
use crate::store::Store;

const OPTIONS: &str = "provider_options";
const USES: &str = "account_use";
/// A limit whose end the service did not tell. Long enough to matter, short enough to notice.
const LIMIT_REST: Time = 30 * 60_000;
const SIGN_IN_REST: Time = 6 * 3_600_000;
const PROBLEM_REST: Time = 60_000;
/// No service has a window longer than this, so a later time is a mistake.
const REST_MOST: Time = 35 * 86_400_000;
/// The smallest window Claude Code takes.
pub const COMPACT_LEAST: u64 = 100_000;

/// What Smidvi knows about one account besides its login.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Use {
    pub id: String,
    pub meters: Vec<Meter>,
    pub metered: Option<Time>,
    pub resting: Option<Time>,
    pub why: String,
    /// The service told when it ends. Without that the time is a guess of Smidvi.
    pub known: bool,
    pub last: Time,
    #[serde(skip)]
    pub paused: bool,
    /// When a turn chose it that may still have to start.
    #[serde(skip)]
    pub picked: Time,
}

/// All of it at the start, so that an account can be shown without reading the disk.
pub fn load(store: &Store) -> HashMap<String, Use> {
    let mut uses: HashMap<String, Use> = store
        .item_all(USES)
        .unwrap_or_default()
        .iter()
        .filter_map(|t| serde_json::from_str::<Use>(t).ok())
        .map(|u| (u.id.clone(), u))
        .collect();
    for text in store.item_all(OPTIONS).unwrap_or_default() {
        let options: ProviderOptions = serde_json::from_str(&text).unwrap_or_default();
        for id in options.pool.paused {
            uses.entry(id.clone())
                .or_insert_with(|| Use {
                    id,
                    ..Default::default()
                })
                .paused = true;
        }
    }
    uses
}

/// Adds what the pool knows to an account on its way to the app.
pub fn dress(uses: &HashMap<String, Use>, a: &mut Account) {
    let Some(u) = uses.get(&a.id) else {
        return;
    };
    let now = clock::now();
    a.meters = u.meters.clone();
    a.metered = u.metered;
    a.resting = u.resting.filter(|t| *t > now);
    a.rest_why = if a.resting.is_some() {
        u.why.clone()
    } else {
        String::new()
    };
    a.paused = u.paused;
}

fn update(hub: &Hub, id: &str, change: impl FnOnce(&mut Use)) {
    let Ok(Some(account)) = hub.store.get::<Account>(id) else {
        return;
    };
    let mut live = hub.live();
    let one = live.uses.entry(id.to_string()).or_default();
    let before = one.clone();
    one.id = id.to_string();
    change(one);
    if *one == before {
        return;
    }
    let text = serde_json::to_string(one).expect("plain data");
    if let Err(e) = hub.store.item_put(USES, id, &text) {
        eprintln!("smidvi: store: {e}");
    }
    live.publish(Event::Account(account));
}

/// An account that is gone leaves nothing behind, also not in the order of its pool.
pub fn forget(hub: &Hub, id: &str) {
    hub.live().uses.remove(id);
    let _ = hub.store.item_drop(USES, id);
    for text in hub.store.item_all(OPTIONS).unwrap_or_default() {
        let Ok(mut o) = serde_json::from_str::<ProviderOptions>(&text) else {
            continue;
        };
        let before = o.pool.clone();
        o.pool.accounts.retain(|a| a != id);
        o.pool.paused.retain(|a| a != id);
        if o.pool != before {
            let _ = hub.store.item_put(
                OPTIONS,
                &o.id,
                &serde_json::to_string(&o).expect("plain data"),
            );
        }
    }
}

pub fn options(hub: &Hub, brain: &str) -> ProviderOptions {
    let kept = hub.store.item_get(OPTIONS, brain).ok().flatten();
    let mut o: ProviderOptions = kept
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    o.id = brain.into();
    o
}

/// What works for which AI. An option that would do nothing is never offered.
pub fn can(brain: &str) -> ProviderCan {
    let service = Service::of_brain(brain).map(Service::canonical);
    ProviderCan {
        cache: service == Some(Service::Claude),
        compact_at: true,
        compact: true,
        pool: service.is_some(),
    }
}

/// The smallest size of a chat to make smaller. Other AIs also have small models.
fn least(brain: &str) -> u64 {
    match Service::of_brain(brain).map(Service::canonical) {
        Some(Service::Claude) => COMPACT_LEAST,
        _ => 16_000,
    }
}

/// Names that would take an AI out of its own folder or change how programs start.
fn forbidden(name: &str) -> bool {
    let n = name.to_ascii_uppercase();
    matches!(
        n.as_str(),
        "PATH"
            | "HOME"
            | "USERPROFILE"
            | "APPDATA"
            | "LOCALAPPDATA"
            | "SHELL"
            | "NODE_OPTIONS"
            | "CLAUDE_CONFIG_DIR"
            | "CODEX_HOME"
            | "QWEN_CODE_SYSTEM_DEFAULTS_PATH"
    ) || ["SMIDVI_", "LD_", "DYLD_", "XDG_"]
        .iter()
        .any(|p| n.starts_with(p))
}

pub fn save_options(hub: &Arc<Hub>, mut o: ProviderOptions) -> Result<(), Fault> {
    let brain = hub
        .all_brains()
        .into_iter()
        .find(|b| b.id == o.id)
        .ok_or(Fault::NoBrain)?;
    let can = can(&o.id);
    if o.env.len() > 40 || o.models.len() > 200 {
        return Err(Fault::TooMany);
    }
    o.env.retain(|e| !e.name.trim().is_empty());
    for e in &mut o.env {
        e.name = e.name.trim().into();
        if !crate::vault_items::valid_env(&e.name) || forbidden(&e.name) {
            return Err(Fault::Other(format!(
                "the variable {} cannot be set here",
                e.name.chars().take(60).collect::<String>()
            )));
        }
        if e.value.len() > 4000 || e.value.contains(['\0', '\n', '\r']) {
            return Err(Fault::TooLong);
        }
    }
    o.env.sort_by(|a, b| a.name.cmp(&b.name));
    o.env.dedup_by(|a, b| a.name == b.name);
    o.models
        .retain(|m| !m.trim().is_empty() && m.len() <= 200 && !m.chars().any(char::is_control));
    if !can.cache {
        o.cache = PromptCache::Default;
    }
    if o.compact_at > 0 {
        o.compact_at = o.compact_at.clamp(least(&o.id), 2_000_000);
    }
    let accounts = of_service(hub, &o.id)?;
    for list in [&mut o.pool.accounts, &mut o.pool.paused] {
        list.retain(|id| accounts.iter().any(|a| &a.id == id));
        let mut seen = std::collections::HashSet::new();
        list.retain(|id| seen.insert(id.clone()));
    }
    o.updated = clock::now();
    db(hub.store.item_put(
        OPTIONS,
        &o.id,
        &serde_json::to_string(&o).expect("plain data"),
    ))?;
    {
        let mut live = hub.live();
        for a in accounts {
            let paused = o.pool.paused.contains(&a.id);
            let one = live.uses.entry(a.id.clone()).or_default();
            if one.paused != paused {
                (one.id, one.paused) = (a.id.clone(), paused);
                live.publish(Event::Account(a));
            }
        }
    }
    crate::settings::audit(
        hub,
        "provider.options",
        &brain.name,
        "old",
        if o.off { "off" } else { "updated" },
    )?;
    Ok(())
}

/// Puts the options in the way each AI program reads them.
pub fn apply(o: &ProviderOptions, brain: &mut crate::config::Brain) {
    let service = Service::of_brain(&brain.id).map(Service::canonical);
    brain.suggest = o.suggest;
    for e in &o.env {
        brain.env.insert(e.name.clone(), e.value.clone());
    }
    match service {
        Some(Service::Claude) => {
            let life = match o.cache {
                PromptCache::Default => None,
                PromptCache::Short => Some("5m"),
                PromptCache::Long => Some("1h"),
            };
            if let Some(life) = life {
                brain
                    .env
                    .insert("CLAUDE_CODE_PROMPT_CACHE_TTL".into(), life.into());
            }
            if o.compact_at > 0 {
                brain.env.insert(
                    "CLAUDE_CODE_AUTO_COMPACT_WINDOW".into(),
                    o.compact_at.to_string(),
                );
            }
        }
        Some(Service::Codex) if o.compact_at > 0 => {
            let mut config: Value = brain
                .env
                .get("CODEX_CONFIG")
                .and_then(|t| serde_json::from_str(t).ok())
                .filter(Value::is_object)
                .unwrap_or_else(|| json!({}));
            config["model_auto_compact_token_limit"] = json!(o.compact_at);
            brain.env.insert("CODEX_CONFIG".into(), config.to_string());
        }
        _ => {}
    }
}

/// Shows only the chosen models. The one in use always stays.
pub fn trim_models(o: &ProviderOptions, brain: &mut Brain) {
    if o.models.is_empty() {
        return;
    }
    if let Some(s) = brain.settings.iter_mut().find(|s| s.category == "model") {
        let now = s.value.as_str().unwrap_or("").to_string();
        s.choices
            .retain(|c| c.value == now || o.models.contains(&c.value));
    }
}

/// The accounts of one AI, in the order of its pool.
pub fn of_service(hub: &Hub, brain: &str) -> Result<Vec<Account>, Fault> {
    let Some(service) = Service::of_brain(brain).map(Service::canonical) else {
        return Ok(vec![]);
    };
    let order = options(hub, brain).pool.accounts;
    let mut list: Vec<Account> = db(hub.store.all::<Account>())?
        .into_iter()
        .filter(|a| a.service.canonical() == service)
        .collect();
    list.sort_by_key(|a| {
        (
            order
                .iter()
                .position(|id| *id == a.id)
                .unwrap_or(usize::MAX),
            a.at,
        )
    });
    Ok(list)
}

/// When an account is free again. `None` when it is free now.
fn closed_until(u: Option<&Use>, now: Time) -> Option<Time> {
    let u = u?;
    let full = u
        .meters
        .iter()
        // Limits of one model or of paid extras say nothing about the plan itself.
        .filter(|m| m.full && matches!(m.window.as_str(), "PT5H" | "P7D") && !m.id.contains('/'))
        .filter_map(|m| m.resets)
        .max();
    u.resting.max(full).filter(|t| *t > now)
}

/// When an account is free again, as far as its service told that itself. Asking the AI
/// before then is of no use.
fn told_until(u: Option<&Use>, now: Time) -> Option<Time> {
    let u = u?;
    let rest = u.resting.filter(|t| *t > now);
    if rest.is_some() && !u.known {
        return None;
    }
    closed_until(Some(u), now)
}

pub fn closed_for_sure(hub: &Hub, id: &str) -> Option<Time> {
    told_until(hub.live().uses.get(id), clock::now())
}

/// Whether an account can have this model. Keys of OpenCode belong to one provider, and
/// keys of Qwen can name their models. Logins and the rest have all of them.
fn fits(a: &Account, model: Option<&str>) -> bool {
    let Some(model) = model.filter(|m| !m.is_empty()) else {
        return true;
    };
    match a.service.canonical() {
        Service::Opencode if !a.provider.is_empty() => model
            .split_once('/')
            .is_none_or(|(p, _)| p.eq_ignore_ascii_case(a.provider.trim())),
        Service::Qwen if !a.models.is_empty() => {
            // Qwen adds the kind of login between brackets.
            let plain = model.split('(').next().unwrap_or(model);
            a.models.iter().any(|m| m == model || m == plain)
        }
        _ => true,
    }
}

fn load_of(u: Option<&Use>, now: Time) -> u8 {
    u.into_iter()
        .flat_map(|u| &u.meters)
        .filter(|m| !m.id.contains('/') && m.resets.is_none_or(|r| r > now))
        .filter_map(|m| m.used)
        .fold(0.0_f64, f64::max)
        .clamp(0.0, 100.0) as u8
        / 10
}

fn seat_key(chat: &str, agent: &str) -> String {
    format!("pool_seat:{chat}:{agent}")
}

/// The account that has the session of this agent in this chat.
pub fn seat(hub: &Hub, chat: &str, agent: &str) -> Option<String> {
    hub.store.setting(&seat_key(chat, agent)).ok().flatten()
}

pub fn take_seat(hub: &Hub, chat: &str, agent: &str, account: Option<&str>) {
    if seat(hub, chat, agent).as_deref() != account {
        let _ = hub.store.set(&seat_key(chat, agent), account);
    }
}

/// The accounts to try for one turn, the best first. A chat keeps its account as long as
/// that one is free: a switch costs the cache and a fresh session. With nothing free it
/// gives the one that is free first, so that the person hears the real reason.
pub fn candidates(
    hub: &Hub,
    brain: &str,
    model: Option<&str>,
    chat: &str,
    agent: &str,
) -> Result<Vec<Account>, Fault> {
    let order = options(hub, brain).pool.order;
    let mut all: Vec<Account> = of_service(hub, brain)?
        .into_iter()
        .filter(|a| a.status == AccountStatus::Connected)
        .collect();
    // With no match the AI itself has the last word.
    if all.iter().any(|a| fits(a, model)) {
        all.retain(|a| fits(a, model));
    }
    let held = seat(hub, chat, agent);
    let mut live = hub.live();
    let now = clock::now();
    let (mut free, mut closed) = (Vec::new(), Vec::new());
    for (place, a) in all.into_iter().enumerate() {
        let u = live.uses.get(&a.id);
        if u.is_some_and(|u| u.paused) {
            continue;
        }
        if let Some(until) = closed_until(u, now) {
            // One that may be free already goes before one that is surely not, and a login
            // that failed comes last.
            let rank = match u {
                Some(u) if u.why == "sign_in" && told_until(Some(u), now).is_none() => 2,
                u => u8::from(told_until(u, now).is_some()),
            };
            closed.push(((rank, until), a));
            continue;
        }
        let spread = (
            live.seated.get(&a.id).map_or(0, |s| s.len() as u32)
                + u32::from(u.is_some_and(|u| now - u.picked < 2000)),
            load_of(u, now),
            u.map_or(0, |u| u.last),
        );
        let rank = match order {
            PoolOrder::Spread => (spread.0, spread.1, spread.2, place),
            PoolOrder::InOrder => (0, 0, 0, place),
        };
        free.push((held.as_deref() != Some(a.id.as_str()), rank, a));
    }
    free.sort_by_key(|(other, rank, _)| (*other, *rank));
    if free.is_empty() {
        closed.sort_by_key(|(until, _)| *until);
        return Ok(closed.into_iter().take(1).map(|(_, a)| a).collect());
    }
    // Another chat that looks at the same moment takes the next one.
    let first = &free[0].2.id;
    live.uses.entry(first.clone()).or_default().picked = now;
    Ok(free.into_iter().map(|(_, _, a)| a).collect())
}

pub fn resting(hub: &Hub, id: &str) -> bool {
    closed_until(hub.live().uses.get(id), clock::now()).is_some()
}

/// Counts an account as busy for as long as this lives.
pub struct Seated(Arc<Hub>, String, (String, String));

pub fn sit(hub: &Arc<Hub>, account: Option<&str>, chat: &str, agent: &str) -> Option<Seated> {
    let id = account?.to_string();
    let who = (chat.to_string(), agent.to_string());
    let mut live = hub.live();
    live.seated.entry(id.clone()).or_default().push(who.clone());
    drop(live);
    update(hub, &id, |u| (u.last, u.picked) = (clock::now(), 0));
    Some(Seated(hub.clone(), id, who))
}

/// Every chat and agent that has its session with this account or uses it right now.
pub fn seats_of(hub: &Hub, account: &str) -> Vec<(String, String)> {
    let mut list = hub.live().seated.get(account).cloned().unwrap_or_default();
    for key in hub
        .store
        .settings_with("pool_seat:", account)
        .unwrap_or_default()
    {
        if let Some((chat, agent)) = key["pool_seat:".len()..].split_once(':') {
            list.push((chat.into(), agent.into()));
        }
    }
    list.sort();
    list.dedup();
    list
}

impl Drop for Seated {
    fn drop(&mut self) {
        let mut live = self.0.live();
        if let Some(list) = live.seated.get_mut(&self.1) {
            if let Some(at) = list.iter().position(|w| *w == self.2) {
                list.swap_remove(at);
            }
            if list.is_empty() {
                live.seated.remove(&self.1);
            }
        }
    }
}

/// Learns from how a turn ended. `why` is the text of `End::Failed`.
pub fn note_end(hub: &Hub, account: &str, why: Option<&str>) {
    let now = clock::now();
    let (until, word, known) = match why {
        None => return update(hub, account, free),
        Some(w) if w.starts_with("#quota") => {
            let told = w
                .split_ascii_whitespace()
                .nth(1)
                .and_then(|t| t.parse::<Time>().ok())
                .filter(|t| *t > now && *t < now + REST_MOST);
            (told.unwrap_or(now + LIMIT_REST), "limit", told.is_some())
        }
        Some(w) if w.starts_with("#sign_in") => (now + SIGN_IN_REST, "sign_in", false),
        Some(w) if w.starts_with("#brain") || w.starts_with("#silent") => {
            (now + PROBLEM_REST, "problem", false)
        }
        // A problem of this computer says nothing about the account.
        Some(_) => return,
    };
    update(hub, account, |u| {
        (u.resting, u.why, u.known) = (Some(until), word.into(), known);
    });
}

fn free(u: &mut Use) {
    (u.resting, u.why, u.known) = (None, String::new(), false);
}

/// The login works. That says nothing about a limit, so that one stays.
pub fn signed_in(hub: &Hub, id: &str) {
    update(hub, id, |u| {
        if u.why != "limit" {
            free(u);
        }
    });
}

pub fn wake(hub: &Hub, id: &str) -> Result<(), Fault> {
    db(hub.store.get::<Account>(id))?.ok_or(Fault::Gone)?;
    update(hub, id, |u| {
        free(u);
        for m in &mut u.meters {
            m.full = false;
        }
    });
    Ok(())
}

/// Keeps the answer of `quota/status`. An answer without pools changes nothing.
pub fn note_meters(hub: &Hub, account: &str, status: &Value) {
    let list = meters(status);
    if !list.is_empty() {
        update(hub, account, |u| {
            (u.meters, u.metered) = (list, Some(clock::now()));
        });
    }
}

pub fn meters(status: &Value) -> Vec<Meter> {
    let word = |v: &Value| -> String { v.as_str().unwrap_or("").chars().take(60).collect() };
    let mut list = Vec::new();
    for pool in status["pools"].as_array().into_iter().flatten() {
        let (pool_id, label) = (word(&pool["poolId"]), word(&pool["label"]));
        // The plan itself is `plan` at Claude and `codex` at ChatGPT.
        let main = matches!(pool_id.as_str(), "plan" | "codex");
        for m in pool["meters"].as_array().into_iter().flatten() {
            let used = m["usedPercent"].as_f64().filter(|n| n.is_finite());
            let id = word(&m["meterId"]);
            if id.is_empty() || (used.is_none() && m["status"].is_null()) {
                continue;
            }
            list.push(Meter {
                id: if main { id } else { format!("{pool_id}/{id}") },
                label: if main || label.is_empty() {
                    word(&m["label"])
                } else {
                    label.clone()
                },
                used,
                window: word(&m["window"]),
                resets: m["resetsAt"].as_str().and_then(clock::parse),
                full: m["status"] == "exceeded" || used.is_some_and(|n| n >= 100.0),
            });
            if list.len() >= 12 {
                return list;
            }
        }
    }
    list
}

/// Whether an answer or error of an AI says that a limit is reached.
pub fn is_limit(text: &str) -> bool {
    let t = text.to_lowercase();
    [
        "usage limit",
        "rate limit",
        "rate_limit",
        "ratelimit",
        "hit your limit",
        "hit your weekly limit",
        "hit your session limit",
        "quota reached",
        "limit reached",
        "limit exceeded",
        "quota exceeded",
        "insufficient_quota",
        "exceeded your current quota",
        "resource_exhausted",
        "too many requests",
        "error 429",
        "status 429",
        "(429)",
        "http 429",
    ]
    .iter()
    .any(|w| t.contains(w))
}

/// Reads "try again in 2 hours 5 minutes" or "resets in 45s". Clock times without a zone
/// are left alone, since a wrong guess would rest an account for too long.
pub fn limit_end(text: &str, now: Time) -> Option<Time> {
    let t = text.to_lowercase();
    let from = ["try again in ", "resets in ", "retry after ", "retry in "]
        .iter()
        .find_map(|w| t.find(w).map(|at| at + w.len()))?;
    let (mut total, mut number, mut some) = (0.0_f64, String::new(), false);
    let mut rest = t[from..].chars().peekable();
    while let Some(c) = rest.peek().copied() {
        if c.is_ascii_digit() || (c == '.' && !number.is_empty()) {
            number.push(c);
            rest.next();
        } else if c == ' ' || c == ',' {
            rest.next();
        } else if c.is_alphabetic() {
            let mut unit = String::new();
            while let Some(c) = rest.peek().copied().filter(|c| c.is_alphabetic()) {
                unit.push(c);
                rest.next();
            }
            if unit == "and" {
                continue;
            }
            let size = match unit.as_str() {
                "d" | "day" | "days" => 86_400_000.0,
                "h" | "hr" | "hrs" | "hour" | "hours" => 3_600_000.0,
                "m" | "min" | "mins" | "minute" | "minutes" => 60_000.0,
                "s" | "sec" | "secs" | "second" | "seconds" => 1000.0,
                "ms" => 1.0,
                _ => break,
            };
            let Ok(n) = number.trim_end_matches('.').parse::<f64>() else {
                break;
            };
            total += n * size;
            some = true;
            number.clear();
        } else {
            break;
        }
    }
    (some && total < REST_MOST as f64).then(|| now + total as Time)
}

/// Lets every agent of one AI use its pool.
pub async fn use_everywhere(hub: &Arc<Hub>, brain: &str) -> Result<(), Fault> {
    if !can(brain).pool {
        return Err(Fault::NoBrain);
    }
    if !of_service(hub, brain)?
        .iter()
        .any(|a| a.status == AccountStatus::Connected)
    {
        return Err(Fault::Other("connect an account for this AI first".into()));
    }
    for mut a in db(hub.store.all::<Agent>())? {
        if a.brain == brain && a.account.as_deref() != Some(POOL) {
            (a.account, a.local_login) = (Some(POOL.into()), false);
            hub.save_agent(a).await?;
        }
    }
    Ok(())
}

// What an AI reports as cost.

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Cost {
    provider: String,
    currency: String,
    /// `2027-01` to an amount.
    months: std::collections::BTreeMap<String, f64>,
}

pub fn add_cost(hub: &Hub, brain: &str, currency: &str, amount: f64) {
    if !(amount.is_finite() && amount > 0.0 && amount < 10_000.0)
        || currency.len() != 3
        || !currency.bytes().all(|b| b.is_ascii_uppercase())
    {
        return;
    }
    let key = format!("{brain}:{currency}");
    // One lock for read and write, since chats end at the same time.
    let _live = hub.live();
    let mut cost: Cost = hub
        .store
        .item_get("cost", &key)
        .ok()
        .flatten()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    (cost.provider, cost.currency) = (brain.into(), currency.into());
    *cost.months.entry(month(hub)).or_default() += amount;
    let _ = hub.store.item_put(
        "cost",
        &key,
        &serde_json::to_string(&cost).expect("plain data"),
    );
}

fn cost_key(chat: &str, agent: &str) -> String {
    format!("cost_at:{chat}:{agent}")
}

/// What a session had cost when it was last counted, for when its program starts again.
pub fn keep_cost(hub: &Hub, chat: &str, agent: &str, session: &str, amount: f64) {
    let text = json!([session, amount]).to_string();
    let _ = hub.store.set(&cost_key(chat, agent), Some(&text));
}

pub fn kept_cost(hub: &Hub, chat: &str, agent: &str, session: &str) -> Option<f64> {
    let text = hub.store.setting(&cost_key(chat, agent)).ok().flatten()?;
    let (of, amount): (String, f64) = serde_json::from_str(&text).ok()?;
    (of == session).then_some(amount)
}

fn month(hub: &Hub) -> String {
    clock::local(clock::now(), &crate::settings::zone(hub))
        .map(|t| t.strftime("%Y-%m").to_string())
        .unwrap_or_default()
}

pub fn costs(hub: &Hub) -> Vec<CostSlice> {
    let now = month(hub);
    hub.store
        .item_all("cost")
        .unwrap_or_default()
        .iter()
        .filter_map(|t| serde_json::from_str::<Cost>(t).ok())
        .map(|c| CostSlice {
            month: c.months.get(&now).copied().unwrap_or(0.0),
            total: c.months.values().sum(),
            provider: c.provider,
            currency: c.currency,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;

    fn hub() -> Arc<Hub> {
        Arc::new(
            Hub::new(
                Config::parse(include_str!("../../smidvi.toml")).unwrap(),
                Store::empty(),
            )
            .unwrap(),
        )
    }

    fn account(hub: &Hub, id: &str, service: Service, at: Time) {
        hub.store
            .put(&Account {
                id: id.into(),
                name: id.into(),
                service,
                at,
                ..Default::default()
            })
            .unwrap();
    }

    fn ids(list: Vec<Account>) -> Vec<String> {
        list.into_iter().map(|a| a.id).collect()
    }

    #[test]
    fn every_service_has_a_pool_and_a_limit_moves_on() {
        for (brain, service) in [
            ("claude", Service::Claude),
            ("codex", Service::Codex),
            ("antigravity", Service::Antigravity),
            ("opencode", Service::Opencode),
            ("qwen", Service::Qwen),
        ] {
            let hub = hub();
            assert!(can(brain).pool);
            account(&hub, "a", service, 1);
            account(&hub, "b", service, 2);
            account(
                &hub,
                "other",
                if service == Service::Claude {
                    Service::Codex
                } else {
                    Service::Claude
                },
                0,
            );
            assert_eq!(
                ids(candidates(&hub, brain, None, "c", "x").unwrap()),
                ["a", "b"]
            );
            note_end(&hub, "a", Some("#quota 0\tfull"));
            assert_eq!(ids(candidates(&hub, brain, None, "c", "x").unwrap()), ["b"]);
            let later = clock::now() + 3_600_000;
            note_end(&hub, "b", Some(&format!("#quota {later}\tfull")));
            // Nothing is free: the first that returns, which is a after half an hour.
            assert_eq!(ids(candidates(&hub, brain, None, "c", "x").unwrap()), ["a"]);
            wake(&hub, "b").unwrap();
            assert_eq!(ids(candidates(&hub, brain, None, "c", "x").unwrap()), ["b"]);
        }
    }

    #[test]
    fn a_chat_keeps_its_account_and_new_chats_spread() {
        let hub = hub();
        account(&hub, "a", Service::Codex, 1);
        account(&hub, "b", Service::Codex, 2);
        take_seat(&hub, "one", "x", Some("b"));
        assert_eq!(
            ids(candidates(&hub, "codex", None, "one", "x").unwrap()),
            ["b", "a"]
        );
        let busy = sit(&hub, Some("a"), "one", "x");
        assert_eq!(
            ids(candidates(&hub, "codex", None, "two", "x").unwrap()),
            ["b", "a"]
        );
        drop(busy);
        assert!(hub.live().seated.is_empty());
        // The one that was used last now comes second.
        assert_eq!(
            ids(candidates(&hub, "codex", None, "two", "x").unwrap()),
            ["a", "b"]
        );
        let mut o = options(&hub, "codex");
        o.pool.order = PoolOrder::InOrder;
        o.pool.accounts = vec!["a".into(), "gone".into(), "b".into()];
        save_options(&hub, o.clone()).unwrap();
        assert_eq!(
            ids(candidates(&hub, "codex", None, "two", "x").unwrap()),
            ["a", "b"]
        );
        o.pool.paused = vec!["a".into()];
        save_options(&hub, o).unwrap();
        assert_eq!(
            ids(candidates(&hub, "codex", None, "two", "x").unwrap()),
            ["b"]
        );
        assert!(load(&hub.store)["a"].paused);
        forget(&hub, "a");
        assert_eq!(options(&hub, "codex").pool.accounts, ["b"]);
    }

    #[test]
    fn a_told_limit_is_not_tried_and_a_guess_is() {
        let hub = hub();
        for (at, id) in ["a", "b", "c"].into_iter().enumerate() {
            account(&hub, id, Service::Codex, at as Time);
        }
        let later = clock::now() + 600_000;
        note_end(&hub, "a", Some(&format!("#quota {later}\tfull")));
        note_end(&hub, "b", Some("#sign_in"));
        note_end(&hub, "c", Some("#quota 0\tfull"));
        let first = || ids(candidates(&hub, "codex", None, "c", "x").unwrap());
        assert_eq!(closed_for_sure(&hub, "a"), Some(later));
        assert_eq!(closed_for_sure(&hub, "b"), None);
        assert_eq!(first(), ["c"]);
        signed_in(&hub, "a");
        signed_in(&hub, "b");
        assert!(resting(&hub, "a") && resting(&hub, "c") && !resting(&hub, "b"));
        assert_eq!(first(), ["b"]);
        // It comes back after a restart.
        assert!(load(&hub.store)["a"].known);
        wake(&hub, "a").unwrap();
        assert_eq!(closed_for_sure(&hub, "a"), None);
    }

    #[test]
    fn a_key_of_another_provider_is_passed_over() {
        let hub = hub();
        for (id, provider) in [("a", "openai"), ("b", "deepseek"), ("c", "deepseek")] {
            account(&hub, id, Service::Opencode, 1);
            let mut a: Account = hub.store.get(id).unwrap().unwrap();
            a.provider = provider.into();
            hub.store.put(&a).unwrap();
        }
        let of = |model| {
            let mut list = ids(candidates(&hub, "opencode", model, "c", "x").unwrap());
            list.sort();
            list
        };
        assert_eq!(of(Some("deepseek/deepseek-chat")), ["b", "c"]);
        assert_eq!(of(Some("openai/gpt-5")), ["a"]);
        assert_eq!(of(None).len(), 3);
        assert_eq!(of(Some("own/model")).len(), 3);
    }

    #[test]
    fn meters_of_claude_and_codex_are_read() {
        let soon = "2099-01-01T00:00:00.000Z";
        let list = meters(&json!({ "pools": [
            { "poolId": "plan", "label": "Plan usage", "meters": [
                { "meterId": "five_hour", "label": "5-hour limit", "usedPercent": 41.5, "window": "PT5H", "resetsAt": soon },
                { "meterId": "seven_day", "label": "Weekly limit", "usedPercent": 100, "window": "P7D", "status": "exceeded", "resetsAt": soon },
                { "meterId": "empty", "label": "x" } ] },
            { "poolId": "seven_day_opus", "label": "Opus weekly", "meters": [
                { "meterId": "seven_day", "label": "Weekly limit", "usedPercent": 100, "window": "P7D", "resetsAt": soon } ] }
        ] }));
        assert_eq!(list.len(), 3);
        assert_eq!((list[0].used, list[0].full), (Some(41.5), false));
        assert!(list[1].full && list[1].resets.is_some());
        assert_eq!(list[2].id, "seven_day_opus/seven_day");
        assert_eq!(list[2].label, "Opus weekly");
        let now = clock::now();
        let one = |m: &Meter| Use {
            meters: vec![m.clone()],
            ..Default::default()
        };
        assert!(closed_until(Some(&one(&list[0])), now).is_none());
        assert!(closed_until(Some(&one(&list[1])), now).is_some());
        // One full model does not close the whole account.
        assert!(closed_until(Some(&one(&list[2])), now).is_none());
    }

    #[test]
    fn limits_in_words() {
        assert!(is_limit("You've hit your usage limit. Try again later."));
        assert!(is_limit("HTTP 429 Too Many Requests"));
        assert!(!is_limit("the model does not exist"));
        assert!(!is_limit("port 4290 is closed"));
        assert!(is_limit("You've hit your weekly limit · resets 7am (UTC)"));
        assert!(is_limit("⚠ Individual quota reached. Resets in 44h21m28s."));
        let end = |t: &str| limit_end(t, 0);
        assert_eq!(
            end("Individual quota reached. Resets in 44h21m28s."),
            Some((44 * 3600 + 21 * 60 + 28) * 1000)
        );
        assert_eq!(end("Try again in 2 hours 5 minutes."), Some(7_500_000));
        assert_eq!(end("resets in 1h30m"), Some(5_400_000));
        assert_eq!(end("retry after 45s"), Some(45_000));
        assert_eq!(end("try again in 1 day and 2 hours"), Some(93_600_000));
        assert_eq!(end("try again at 8:00 PM"), None);
        assert_eq!(end("try again in a while"), None);
        assert_eq!(end("try again in 9999999 days"), None);
    }

    #[test]
    fn options_reach_the_programs() {
        let hub = hub();
        let mut o = options(&hub, "claude");
        o.cache = PromptCache::Long;
        o.compact_at = 5;
        o.env = vec![EnvVar {
            name: "MAX_THINKING_TOKENS".into(),
            value: "4000".into(),
        }];
        save_options(&hub, o.clone()).unwrap();
        let b = hub.find_brain("claude").unwrap();
        assert_eq!(b.env["CLAUDE_CODE_PROMPT_CACHE_TTL"], "1h");
        assert_eq!(b.env["CLAUDE_CODE_AUTO_COMPACT_WINDOW"], "100000");
        assert_eq!(b.env["MAX_THINKING_TOKENS"], "4000");
        for bad in ["PATH", "LD_PRELOAD", "CODEX_HOME", "SMIDVI_TOKEN", "a b"] {
            o.env[0].name = bad.into();
            assert!(save_options(&hub, o.clone()).is_err(), "{bad}");
        }
        let mut c = options(&hub, "codex");
        c.compact_at = 150_000;
        c.cache = PromptCache::Long;
        c.env = vec![EnvVar {
            name: "CODEX_CONFIG".into(),
            value: r#"{"model_verbosity":"low"}"#.into(),
        }];
        save_options(&hub, c).unwrap();
        assert_eq!(options(&hub, "codex").cache, PromptCache::Default);
        let config: Value =
            serde_json::from_str(&hub.find_brain("codex").unwrap().env["CODEX_CONFIG"]).unwrap();
        assert_eq!(
            config,
            json!({ "model_verbosity": "low", "model_auto_compact_token_limit": 150_000 })
        );
        let mut off = options(&hub, "qwen");
        off.off = true;
        save_options(&hub, off).unwrap();
        assert!(hub.find_brain("qwen").is_none());
        assert!(hub.all_brains().iter().any(|b| b.id == "qwen"));
    }

    #[test]
    fn costs_add_up_by_month() {
        let hub = hub();
        keep_cost(&hub, "c", "x", "s1", 1.25);
        assert_eq!(kept_cost(&hub, "c", "x", "s1"), Some(1.25));
        assert_eq!(kept_cost(&hub, "c", "x", "s2"), None);
        add_cost(&hub, "claude", "USD", 0.25);
        add_cost(&hub, "claude", "USD", 0.5);
        add_cost(&hub, "claude", "usd", 9.0);
        add_cost(&hub, "claude", "USD", f64::NAN);
        let list = costs(&hub);
        assert_eq!(list.len(), 1);
        assert_eq!((list[0].month, list[0].total), (0.75, 0.75));
    }
}
