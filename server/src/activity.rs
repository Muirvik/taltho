//! Proactive local checks and real memory review turns for agents.

use std::sync::Arc;

use smidvi_shared::*;

use crate::clock;
use crate::hub::{Hub, db};
use crate::reply::random;

fn now() -> Time {
    clock::now()
}

fn turns_key(agent: &str) -> String {
    format!("memory_turns:{agent}")
}

fn due_key(agent: &str) -> String {
    format!("memory_due:{agent}")
}

fn turns(hub: &Hub, agent: &str) -> u32 {
    db(hub.store.setting(&turns_key(agent)))
        .ok()
        .flatten()
        .and_then(|s| s.parse().ok())
        .unwrap_or(0)
}

fn visible_memories(hub: &Hub, agent: &str) -> Result<u32, Fault> {
    Ok(db(hub.store.all::<Memory>())?
        .iter()
        .filter(|m| m.agent.as_ref().is_none_or(|a| a == agent))
        .count() as u32)
}

pub fn memory_review_state(hub: &Hub, agent: &str) -> Result<MemoryReview, Fault> {
    db(hub.store.get::<Agent>(agent))?.ok_or(Fault::Gone)?;
    let settings = crate::settings::memory_settings(hub)?;
    let turns = turns(hub, agent);
    let due = db(hub.store.setting(&due_key(agent)))?.is_some()
        || (settings.review_every_turns > 0 && turns >= settings.review_every_turns);
    Ok(MemoryReview {
        agent: agent.to_string(),
        turns,
        memories: visible_memories(hub, agent)?,
        due,
        note: if settings.review_every_turns == 0 {
            "Automatic memory review is off.".into()
        } else if due {
            "Memory review will run on the next turn of this agent.".into()
        } else {
            format!(
                "Review runs after {} completed turns.",
                settings.review_every_turns
            )
        },
    })
}

pub fn request_memory_review(hub: &Arc<Hub>, agent: &str) -> Result<MemoryReview, Fault> {
    db(hub.store.get::<Agent>(agent))?.ok_or(Fault::Gone)?;
    let old = turns(hub, agent);
    db(hub.store.set(&due_key(agent), Some("1")))?;
    let state = memory_review_state(hub, agent)?;
    crate::settings::audit(
        hub,
        "memory.review_request",
        agent,
        &format!("{old} turns"),
        "due on next turn",
    )?;
    Ok(state)
}

/// Counts a completed turn and marks a review due when the interval is reached.
pub fn note_turn_finished(hub: &Hub, agent: &str) {
    let Ok(m) = crate::settings::memory_settings(hub) else {
        return;
    };
    if m.review_every_turns == 0 {
        return;
    }
    let n = turns(hub, agent).saturating_add(1);
    let _ = hub.store.set(&turns_key(agent), Some(&n.to_string()));
    if n >= m.review_every_turns {
        let _ = hub.store.set(&due_key(agent), Some("1"));
    }
}

/// Takes the review instruction for this turn and resets the counter once it is given.
pub fn take_memory_review_note(hub: &Hub, agent: &str) -> Option<String> {
    let m = crate::settings::memory_settings(hub).ok()?;
    let marked = db(hub.store.setting(&due_key(agent)))
        .ok()
        .flatten()
        .is_some();
    let count = turns(hub, agent);
    let due = marked || (m.review_every_turns > 0 && count >= m.review_every_turns);
    if !due {
        return None;
    }
    let _ = hub.store.set(&due_key(agent), None);
    let _ = hub.store.set(&turns_key(agent), Some("0"));
    let memories = visible_memories(hub, agent).unwrap_or(0);
    Some(format!(
        "Memory review is due now. You have {memories} visible memories and a limit of {} per agent. Use the memories tool to read them, then keep what is still useful and forget duplicates or outdated facts. Do not delete anything you are not sure about.",
        m.memories_per_agent
    ))
}

/// One real proactive check. It only reads local state and never calls the network.
pub async fn run_proactivity(hub: &Arc<Hub>, manual: bool) -> Result<ProactiveRun, Fault> {
    let mut settings = crate::settings::proactivity(hub)?;
    let at = now();
    if !settings.enabled {
        return Ok(ProactiveRun {
            ran: false,
            agent: String::new(),
            chat: String::new(),
            reason: "proactivity is off".into(),
            at,
        });
    }
    if !manual {
        if settings.interval_minutes == 0 {
            return Ok(ProactiveRun {
                ran: false,
                agent: String::new(),
                chat: String::new(),
                reason: "manual only".into(),
                at,
            });
        }
        let last = settings.last_run.unwrap_or(settings.updated);
        if at.saturating_sub(last) < i64::from(settings.interval_minutes) * 60_000 {
            return Ok(ProactiveRun {
                ran: false,
                agent: String::new(),
                chat: String::new(),
                reason: "not due yet".into(),
                at,
            });
        }
    }
    let mut categories = Vec::new();
    for (on, name) in [
        (settings.deadlines, "deadlines"),
        (settings.answers, "answers"),
        (settings.next_steps, "next steps"),
        (settings.ideas, "ideas"),
        (settings.ongoing, "ongoing work"),
    ] {
        if on {
            categories.push(name);
        }
    }
    if categories.is_empty() {
        return Ok(ProactiveRun {
            ran: false,
            agent: String::new(),
            chat: String::new(),
            reason: "no categories selected".into(),
            at,
        });
    }
    let agents = db(hub.store.all::<Agent>())?;
    let agent = if !settings.primary_agent.is_empty() {
        agents
            .iter()
            .find(|a| a.id == settings.primary_agent)
            .cloned()
            .ok_or(Fault::Gone)?
    } else {
        let Some(a) = agents.first().cloned() else {
            return Ok(ProactiveRun {
                ran: false,
                agent: String::new(),
                chat: String::new(),
                reason: "no agents".into(),
                at,
            });
        };
        a
    };
    let chat = match db(hub.store.chats())?.into_iter().find(|c| {
        c.kind == ChatKind::Direct
            && c.people.is_empty()
            && c.members.len() == 1
            && c.members[0] == agent.id
    }) {
        Some(c) => c,
        None => {
            let c = Chat {
                id: random(8),
                kind: ChatKind::Direct,
                members: vec![agent.id.clone()],
                at,
                ..Default::default()
            };
            db(hub.store.put(&c))?;
            hub.chat_cache_put(&c);
            hub.live().publish(Event::Chat(c.clone()));
            c
        }
    };
    let routines: Vec<Routine> = db(hub.store.all::<Routine>())?
        .into_iter()
        .filter(|r| r.on && r.agent == agent.id && r.next.is_some_and(|n| n <= at + 72 * 3_600_000))
        .collect();
    let questions = hub.live().questions.len();
    let memories = visible_memories(hub, &agent.id)?;
    let recent = db(hub.store.all_messages())?
        .iter()
        .filter(|m| at.saturating_sub(m.at) <= 24 * 3_600_000)
        .count();
    let chats = db(hub.store.chats())?
        .iter()
        .filter(|c| c.people.is_empty())
        .count();
    let mut text = format!(
        "Proactive check for {}. Only these categories are enabled: {}. Use only local information already in Smidvi. Do not fetch web pages, start network requests, spend credits or take irreversible actions. Give at most three short, concrete suggestions, or say that there is nothing worth interrupting for.\n\nLocal facts: {} upcoming routine(s), {} pending question(s), {} recent message(s) in 24 hours, {} active chat(s), {} visible memories.",
        agent.name,
        categories.join(", "),
        routines.len(),
        questions,
        recent,
        chats,
        memories
    );
    for r in routines.iter().take(10) {
        text.push_str(&format!("\n- Routine: {}", r.name));
    }
    if !settings.sources.is_empty() {
        text.push_str(&format!(
            "\nConfigured source names (context only, no network access): {}",
            settings.sources.join(", ")
        ));
    }
    if !settings.servers.is_empty() {
        text.push_str(&format!(
            "\nConfigured server names (context only, no network access): {}",
            settings.servers.join(", ")
        ));
    }
    let message = Message {
        id: random(8),
        chat: chat.id.clone(),
        author: Author::Smidvi,
        at,
        parts: vec![Part::Text(hub.redact(&text))],
        ..Default::default()
    };
    hub.post(message)?;
    crate::run::wake(hub, &chat.id, &agent.id);
    settings.last_run = Some(at);
    db(hub.store.set(
        "proactivity",
        Some(&serde_json::to_string(&settings).map_err(|e| Fault::Other(e.to_string()))?),
    ))?;
    crate::settings::audit(
        hub,
        "proactivity.run",
        &agent.name,
        if manual { "manual" } else { "background" },
        &format!("{} categories", categories.len()),
    )?;
    Ok(ProactiveRun {
        ran: true,
        agent: agent.id,
        chat: chat.id,
        reason: format!("checked {} categories", categories.len()),
        at,
    })
}

pub async fn maybe_background(hub: &Arc<Hub>) {
    if let Ok(p) = crate::settings::proactivity(hub)
        && p.enabled
        && p.interval_minutes > 0
    {
        let _ = run_proactivity(hub, false).await;
    }
    if let Err(e) = crate::storage_cleanup::auto_cleanup(hub) {
        eprintln!("smidvi: storage auto cleanup: {e:?}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use crate::store::Store;

    fn test_hub() -> (Arc<Hub>, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("smidvi-activity-{}", random(6)));
        std::fs::create_dir_all(dir.join("files")).unwrap();
        let text = format!(
            "listen='127.0.0.1:1'\ndata='{}'\nweb='/w'\nzone='Europe/Amsterdam'\ntrusted_proxy='127.0.0.1'\n[[brain]]\nid='plain'\nname='Plain'\ncommand='true'\n",
            dir.display()
        );
        let config = Config::parse(&text).unwrap();
        let store = Store::open(&dir.join("smidvi.db")).unwrap();
        store.claim("Sam", "$argon2id$x").unwrap();
        store.set("rights_mode", Some("full")).unwrap();
        (Arc::new(Hub::new(config, store).unwrap()), dir)
    }

    #[test]
    fn turns_mark_a_review_due_and_take_it_once() {
        let (hub, dir) = test_hub();
        let mut m = crate::settings::memory_settings(&hub).unwrap();
        m.review_every_turns = 2;
        crate::settings::save_memory_settings(&hub, "d", m).unwrap();
        let a = Agent {
            id: "a1".into(),
            name: "A".into(),
            brain: "plain".into(),
            ..Default::default()
        };
        hub.store.put(&a).unwrap();
        note_turn_finished(&hub, "a1");
        assert!(!memory_review_state(&hub, "a1").unwrap().due);
        note_turn_finished(&hub, "a1");
        assert!(memory_review_state(&hub, "a1").unwrap().due);
        let note = take_memory_review_note(&hub, "a1").unwrap();
        assert!(note.contains("Memory review is due"));
        assert!(!memory_review_state(&hub, "a1").unwrap().due);
        assert!(take_memory_review_note(&hub, "a1").is_none());
        let _ = std::fs::remove_dir_all(dir);
    }
}
