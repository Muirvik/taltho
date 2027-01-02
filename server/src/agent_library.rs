//! Ready agents for the marketplace, each with instructions, skills and paused routines.
//! `packaging/agent-library.py` writes the list from the agent catalog of Hermes Agent.

use std::path::Path;
use std::sync::Arc;

use serde::Deserialize;
use smidvi_shared::*;

use crate::hub::{Hub, db};

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Agents {
    pub agents: Vec<Entry>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Entry {
    pub id: String,
    pub name: String,
    pub category: String,
    pub author: String,
    pub color: String,
    pub accessory: Accessory,
    pub summary: String,
    pub job: String,
    pub not_job: String,
    pub limit: String,
    pub starters: Vec<String>,
    pub needs: Vec<String>,
    pub instructions: String,
    pub skills: Vec<EntrySkill>,
    pub routines: Vec<EntryRoutine>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct EntrySkill {
    pub name: String,
    pub description: String,
    pub body: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct EntryRoutine {
    pub name: String,
    pub description: String,
    pub prompt: String,
    pub hour: u8,
    pub minute: u8,
    pub days: Vec<u8>,
}

pub fn load(web: &Path) -> Result<Agents, String> {
    let path = web.join("agent-library.json");
    let raw = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    serde_json::from_str(&raw).map_err(|e| format!("{}: {e}", path.display()))
}

fn library(hub: &Hub) -> Result<&Agents, Fault> {
    hub.agent_library
        .get_or_init(|| load(&hub.config.web))
        .as_ref()
        .map_err(|e| Fault::Other(e.clone()))
}

/// What there is to add, without the text of the skills.
pub fn offers(hub: &Hub) -> Result<Vec<AgentOffer>, Fault> {
    let part = |name: &str, description: &str| OfferPart {
        name: name.into(),
        description: description.into(),
    };
    Ok(library(hub)?
        .agents
        .iter()
        .map(|e| AgentOffer {
            id: e.id.clone(),
            name: e.name.clone(),
            category: e.category.clone(),
            author: e.author.clone(),
            color: e.color.clone(),
            accessory: e.accessory,
            summary: e.summary.clone(),
            job: e.job.clone(),
            not_job: e.not_job.clone(),
            limit: e.limit.clone(),
            starters: e.starters.clone(),
            needs: e.needs.clone(),
            instructions: e.instructions.clone(),
            skills: e
                .skills
                .iter()
                .map(|s| part(&s.name, &s.description))
                .collect(),
            routines: e
                .routines
                .iter()
                .map(|r| part(&r.name, &r.description))
                .collect(),
        })
        .collect())
}

/// Adds the agent with its skills, and its routines switched off. All of it or nothing.
pub async fn add(hub: &Arc<Hub>, id: &str, brain: &str) -> Result<Agent, Fault> {
    let entry = library(hub)?
        .agents
        .iter()
        .find(|e| e.id == id)
        .ok_or(Fault::Gone)?
        .clone();
    let agent = hub
        .save_agent(Agent {
            name: entry.name.chars().take(40).collect(),
            role: entry.summary.clone(),
            color: entry.color.clone(),
            accessory: entry.accessory,
            instructions: entry.instructions.clone(),
            brain: brain.into(),
            trust: Trust::Ask,
            ..Default::default()
        })
        .await?;
    let mut made = Vec::new();
    match fill(hub, agent.clone(), &entry, &mut made).await {
        Ok(agent) => Ok(agent),
        Err(why) => {
            for skill in made {
                let _ = crate::skills::delete(hub, &skill);
            }
            let _ = hub.delete_agent(&agent.id).await;
            Err(why)
        }
    }
}

async fn fill(
    hub: &Arc<Hub>,
    mut agent: Agent,
    entry: &Entry,
    made: &mut Vec<String>,
) -> Result<Agent, Fault> {
    let mut renamed = Vec::new();
    for s in &entry.skills {
        let all = db(hub.store.all::<Skill>())?;
        // The same skill from an earlier time is shared instead of added twice.
        if let Some(have) = all.iter().find(|h| h.body == s.body) {
            let mut have = have.clone();
            if have.name != s.name {
                renamed.push((s.name.clone(), have.name.clone()));
            }
            if !have.all_agents {
                have.agents.push(agent.id.clone());
                crate::skills::save(hub, have)?;
            }
            continue;
        }
        let free = |name: &str| !all.iter().any(|h| h.name == name);
        let long = format!("{}-{}", entry.id, s.name);
        let name = std::iter::once(s.name.clone())
            .chain(std::iter::once(long.clone()))
            .chain((2..100).map(|n| format!("{long}-{n}")))
            .map(|n| n.chars().take(crate::skills::MAX_NAME).collect::<String>())
            .find(|n| free(n))
            .ok_or_else(|| Fault::Other(format!("a skill named {:?} already exists", s.name)))?;
        if name != s.name {
            renamed.push((s.name.clone(), name.clone()));
        }
        let saved = crate::skills::save(
            hub,
            Skill {
                name,
                description: s.description.clone(),
                body: s.body.clone(),
                on: true,
                agents: vec![agent.id.clone()],
                ..Default::default()
            },
        )?;
        made.push(saved.id);
    }
    if !renamed.is_empty() {
        for (was, is) in renamed {
            agent
                .instructions
                .push_str(&format!("\n- Your skill `{was}` is called `{is}` here."));
        }
        agent = hub.save_agent(agent).await?;
    }
    for r in &entry.routines {
        hub.save_routine(Routine {
            name: r.name.clone(),
            agent: agent.id.clone(),
            prompt: r.prompt.clone(),
            when: When::Daily {
                hour: r.hour,
                minute: r.minute,
                days: r.days.clone(),
            },
            on: false,
            ..Default::default()
        })?;
    }
    Ok(agent)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use crate::store::Store;

    #[tokio::test]
    async fn every_ready_agent_can_be_added_with_its_skills_and_paused_routines() {
        let dir = std::env::temp_dir().join(format!("smidvi-library-{}", crate::reply::random(8)));
        let web = concat!(env!("CARGO_MANIFEST_DIR"), "/../web/static");
        let config = Config::parse(&format!(
            "listen='127.0.0.1:1'\ndata='{}'\nweb='{web}'\nzone='Europe/Amsterdam'\ntrusted_proxy='127.0.0.1'\n[[brain]]\nid='plain'\nname='Plain'\ncommand='true'\n",
            dir.display()
        ))
        .unwrap();
        std::fs::create_dir_all(&config.data).unwrap();
        let store = Store::open(&config.data.join("smidvi.db")).unwrap();
        let hub = Arc::new(Hub::new(config, store).unwrap());

        let list = offers(&hub).unwrap();
        assert_eq!(list.len(), 13);
        // An own skill with a taken name stays as it was.
        crate::skills::save(
            &hub,
            Skill {
                name: "triage".into(),
                description: "Mine".into(),
                body: "Mine".into(),
                on: true,
                ..Default::default()
            },
        )
        .unwrap();
        for offer in &list {
            let agent = add(&hub, &offer.id, "plain").await.expect(&offer.id);
            let skills = hub.store.all::<Skill>().unwrap();
            let own = skills
                .iter()
                .filter(|s| s.agents.contains(&agent.id))
                .count();
            assert_eq!(own, offer.skills.len(), "{}", offer.id);
            let routines = hub.store.all::<Routine>().unwrap();
            let mine: Vec<_> = routines.iter().filter(|r| r.agent == agent.id).collect();
            assert_eq!(mine.len(), offer.routines.len(), "{}", offer.id);
            assert!(mine.iter().all(|r| !r.on), "{}", offer.id);
            if offer.id == "inbox-manager" {
                assert!(agent.instructions.contains("`inbox-manager-triage`"));
            }
        }
        let count = hub.store.all::<Skill>().unwrap().len();
        // A second time the same skills are shared, not copied.
        let again = add(&hub, "research-desk", "plain").await.unwrap();
        assert_eq!(hub.store.all::<Skill>().unwrap().len(), count);
        assert!(
            hub.store
                .all::<Skill>()
                .unwrap()
                .iter()
                .any(|s| s.agents.contains(&again.id))
        );
        // What cannot be finished leaves nothing behind.
        let agents = hub.store.all::<Agent>().unwrap().len();
        assert!(add(&hub, "no-such-agent", "plain").await.is_err());
        assert!(add(&hub, "research-desk", "no-such-brain").await.is_err());
        assert_eq!(hub.store.all::<Agent>().unwrap().len(), agents);
        drop(hub);
        let _ = std::fs::remove_dir_all(dir);
    }
}
