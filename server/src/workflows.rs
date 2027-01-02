//! Workflows: steps that agents do one after the other in one thread. Each step is a
//! message from Smidvi, and the answer of the agent starts the next one.

use std::sync::Arc;

use smidvi_shared::*;

use crate::clock;
use crate::hub::{Hub, db, trimmed};
use crate::reply::random;

const FLOW: &str = "workflow";
const RUN: &str = "workflow_run";
/// What a run that waits at its first step was started with.
const INPUT: &str = "workflow_input";
/// Old runs go away by themselves. Their threads stay.
const RUNS_KEPT: usize = 50;

fn all<T: serde::de::DeserializeOwned>(hub: &Hub, kind: &str) -> Result<Vec<T>, Fault> {
    Ok(db(hub.store.item_all(kind))?
        .iter()
        .filter_map(|t| serde_json::from_str(t).ok())
        .collect())
}

fn one<T: serde::de::DeserializeOwned>(hub: &Hub, kind: &str, id: &str) -> Result<T, Fault> {
    db(hub.store.item_get(kind, id))?
        .and_then(|t| serde_json::from_str(&t).ok())
        .ok_or(Fault::Gone)
}

fn keep<T: serde::Serialize>(hub: &Hub, kind: &str, id: &str, what: &T) -> Result<(), Fault> {
    let text = serde_json::to_string(what).expect("plain data");
    db(hub.store.item_put(kind, id, &text))
}

pub fn view(hub: &Hub) -> Result<WorkflowsView, Fault> {
    let mut list: Vec<Workflow> = all(hub, FLOW)?;
    list.sort_by_key(|w| (w.name.to_lowercase(), w.at));
    Ok(WorkflowsView {
        list,
        runs: runs(hub)?,
    })
}

/// The newest first.
fn runs(hub: &Hub) -> Result<Vec<WorkflowRun>, Fault> {
    let mut runs: Vec<WorkflowRun> = all(hub, RUN)?;
    runs.sort_by_key(|r| std::cmp::Reverse(r.at));
    Ok(runs)
}

pub fn save(hub: &Hub, mut w: Workflow) -> Result<Workflow, Fault> {
    let now = clock::now();
    w.name = trimmed(&w.name, 80)?;
    w.description = w.description.trim().chars().take(400).collect();
    if w.steps.is_empty() {
        return Err(Fault::Empty);
    }
    if w.steps.len() > 20 {
        return Err(Fault::TooMany);
    }
    for s in &mut w.steps {
        s.prompt = trimmed(&s.prompt, 20_000)?;
        db(hub.store.get::<Agent>(&s.agent))?.ok_or(Fault::Gone)?;
    }
    if w.id.is_empty() {
        if all::<Workflow>(hub, FLOW)?.len() >= 200 {
            return Err(Fault::TooMany);
        }
        (w.id, w.at, w.last) = (random(8), now, None);
    } else {
        let old: Workflow = one(hub, FLOW, &w.id)?;
        (w.at, w.last) = (old.at, old.last);
    }
    w.updated = now;
    keep(hub, FLOW, &w.id, &w)?;
    crate::settings::audit(hub, "workflow.save", &w.name, "", "saved")?;
    Ok(w)
}

pub fn delete(hub: &Hub, id: &str) -> Result<(), Fault> {
    let w: Workflow = one(hub, FLOW, id)?;
    for r in runs(hub)? {
        if r.workflow == id && matches!(r.state, RunState::Working | RunState::Waiting) {
            return Err(Fault::Other("this workflow is still running".into()));
        }
    }
    db(hub.store.item_drop(FLOW, id))?;
    crate::settings::audit(hub, "workflow.delete", &w.name, &w.name, "deleted")
}

pub fn start(hub: &Arc<Hub>, id: &str, input: &str) -> Result<WorkflowRun, Fault> {
    let mut w: Workflow = one(hub, FLOW, id)?;
    if input.len() > 100_000 {
        return Err(Fault::TooLong);
    }
    let now = clock::now();
    let mut members: Vec<String> = Vec::new();
    for s in &w.steps {
        db(hub.store.get::<Agent>(&s.agent))?.ok_or(Fault::Gone)?;
        if !members.contains(&s.agent) {
            members.push(s.agent.clone());
        }
    }
    let chat = Chat {
        id: random(8),
        kind: ChatKind::Thread,
        title: w.name.clone(),
        members,
        at: now,
        ..Default::default()
    };
    db(hub.store.put(&chat))?;
    hub.chat_cache_put(&chat);
    hub.tell_chat(&chat.id)?;
    w.last = Some(now);
    keep(hub, FLOW, &w.id, &w)?;
    let mut run = WorkflowRun {
        id: random(8),
        workflow: w.id,
        name: w.name.clone(),
        chat: chat.id,
        steps: w.steps,
        at: now,
        ..Default::default()
    };
    for old in runs(hub)?.into_iter().skip(RUNS_KEPT - 1) {
        if !matches!(old.state, RunState::Working | RunState::Waiting) {
            let _ = hub.store.item_drop(RUN, &old.id);
            let _ = hub.store.item_drop(INPUT, &old.id);
        }
    }
    step(hub, &mut run, Some(input), false)?;
    // It runs. An error now would make the person start it twice.
    if let Err(e) = crate::settings::audit(hub, "workflow.run", &w.name, "", "started") {
        eprintln!("smidvi: workflow {}: {e:?}", w.name);
    }
    Ok(run)
}

/// Starts the step that the run is at, or waits for the owner first.
fn step(
    hub: &Arc<Hub>,
    run: &mut WorkflowRun,
    input: Option<&str>,
    agreed: bool,
) -> Result<(), Fault> {
    let at = run.step as usize;
    let Some(s) = run.steps.get(at).cloned() else {
        (run.state, run.ended) = (RunState::Done, Some(clock::now()));
        hub.live().flows.remove(&run.chat);
        return keep(hub, RUN, &run.id, run);
    };
    let text = input.map(str::trim).filter(|t| !t.is_empty());
    if s.ask_first && !agreed {
        run.state = RunState::Waiting;
        hub.live().flows.remove(&run.chat);
        if let Some(text) = text {
            // It waits at the first step. The input has to be there when it goes on.
            db(hub.store.item_put(INPUT, &run.id, text))?;
        }
        keep(hub, RUN, &run.id, run)?;
        return note(hub, &run.chat, &format!("#workflow_wait {}", at + 1));
    }
    if db(hub.store.get::<Agent>(&s.agent))?.is_none() {
        return fail(hub, run, "#workflow_agent");
    }
    let kept = db(hub.store.item_get(INPUT, &run.id))?;
    let mut parts = vec![Part::Text(s.prompt.clone())];
    if let Some(data) = text.or(kept.as_deref()) {
        parts.push(Part::Text(format!(
            "```\n{}\n```",
            data.replace("```", "'''")
        )));
        db(hub.store.item_drop(INPUT, &run.id))?;
    }
    run.state = RunState::Working;
    run.problem.clear();
    run.ended = None;
    keep(hub, RUN, &run.id, run)?;
    let m = Message {
        id: random(8),
        chat: run.chat.clone(),
        author: Author::Smidvi,
        at: clock::now(),
        parts,
        ..Default::default()
    };
    // Before the message, since the agent may look at any moment after it.
    hub.live()
        .flows
        .insert(run.chat.clone(), (run.id.clone(), clock::now()));
    hub.post(m)?;
    crate::run::wake(hub, &run.chat, &s.agent);
    Ok(())
}

fn note(hub: &Arc<Hub>, chat: &str, text: &str) -> Result<(), Fault> {
    hub.post(Message {
        id: random(8),
        chat: chat.into(),
        author: Author::Smidvi,
        at: clock::now(),
        parts: vec![Part::Notice {
            level: Level::Info,
            text: text.into(),
        }],
        ..Default::default()
    })
    .map(drop)
}

fn fail(hub: &Arc<Hub>, run: &mut WorkflowRun, why: &str) -> Result<(), Fault> {
    (run.state, run.ended) = (RunState::Failed, Some(clock::now()));
    run.problem = why.chars().take(500).collect();
    hub.live().flows.remove(&run.chat);
    keep(hub, RUN, &run.id, run)
}

/// The owner lets a run go on, tries a failed step again, or ends it.
pub fn proceed(hub: &Arc<Hub>, id: &str, go: bool) -> Result<WorkflowRun, Fault> {
    let mut run: WorkflowRun = one(hub, RUN, id)?;
    match (run.state, go) {
        (RunState::Waiting | RunState::Failed, true) => {
            db(hub.store.get::<Chat>(&run.chat))?.ok_or(Fault::Gone)?;
            step(hub, &mut run, None, true)?;
        }
        (RunState::Waiting | RunState::Failed | RunState::Working, false) => {
            let working = run.state == RunState::Working;
            (run.state, run.ended) = (RunState::Stopped, Some(clock::now()));
            hub.live().flows.remove(&run.chat);
            keep(hub, RUN, &run.id, &run)?;
            if working {
                hub.stop(&run.chat, None);
            }
        }
        _ => return Err(Fault::Other("this run is not waiting".into())),
    }
    Ok(run)
}

/// Called after every turn in every chat.
pub fn turn_ended(hub: &Arc<Hub>, chat: &Chat, agent: &Agent, m: &Message) {
    let Some((id, since)) = hub.live().flows.get(&chat.id).cloned() else {
        return;
    };
    let Ok(mut run) = one::<WorkflowRun>(hub, RUN, &id) else {
        return;
    };
    let mine = run.steps.get(run.step as usize).map(|s| s.agent.as_str());
    // An answer that began before this step is about something else.
    if run.state != RunState::Working || mine != Some(agent.id.as_str()) || m.at < since {
        return;
    }
    let why = m.parts.iter().rev().find_map(|p| match p {
        Part::Notice { level, text } => Some((*level, text.as_str())),
        _ => None,
    });
    let done = match m.state {
        // It answered, but refused, was cut off or said nothing. The next step would
        // build on that.
        MessageState::Done if matches!(why, Some((Level::Warning, _))) => {
            fail(hub, &mut run, why.map_or("#empty", |w| w.1))
        }
        MessageState::Done => {
            run.step += 1;
            step(hub, &mut run, None, false)
        }
        // Nobody stopped the run: the agent got another AI or new rights in the meantime.
        MessageState::Stopped if crate::run::leaving(hub, &chat.id, &agent.id) => {
            fail(hub, &mut run, "#changed")
        }
        MessageState::Stopped => {
            (run.state, run.ended) = (RunState::Stopped, Some(clock::now()));
            hub.live().flows.remove(&chat.id);
            keep(hub, RUN, &run.id, &run)
        }
        _ => fail(hub, &mut run, why.map_or("#silent", |w| w.1)),
    };
    if let Err(e) = done {
        eprintln!("smidvi: workflow {}: {e:?}", run.name);
    }
}

/// A run that was busy when Smidvi stopped. The owner decides whether it tries again,
/// since the step may have done half of its work.
pub fn recover(hub: &Arc<Hub>) -> Result<(), Fault> {
    for mut run in runs(hub)? {
        if run.state == RunState::Working {
            fail(hub, &mut run, "#restarted")?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use crate::store::Store;

    fn hub() -> Arc<Hub> {
        let hub = Hub::new(
            Config::parse(include_str!("../../smidvi.toml")).unwrap(),
            Store::empty(),
        )
        .unwrap();
        for id in ["a", "b"] {
            hub.store
                .put(&Agent {
                    id: id.into(),
                    name: id.into(),
                    ..Default::default()
                })
                .unwrap();
        }
        Arc::new(hub)
    }

    fn flow(hub: &Hub) -> Workflow {
        let step = |agent: &str, ask_first| WorkflowStep {
            agent: agent.into(),
            prompt: format!("step of {agent}"),
            ask_first,
        };
        save(
            hub,
            Workflow {
                name: "Report".into(),
                steps: vec![step("a", false), step("b", true)],
                ..Default::default()
            },
        )
        .unwrap()
    }

    fn end(hub: &Arc<Hub>, run: &WorkflowRun, agent: &str, state: MessageState) -> WorkflowRun {
        let chat = hub.store.chat(&run.chat).unwrap().unwrap();
        let agent = Agent {
            id: agent.into(),
            ..Default::default()
        };
        let m = Message {
            at: clock::now() + 1,
            state,
            ..Default::default()
        };
        turn_ended(hub, &chat, &agent, &m);
        one(hub, RUN, &run.id).unwrap()
    }

    #[tokio::test]
    async fn steps_follow_each_other_and_wait_for_the_owner() {
        let hub = hub();
        let w = flow(&hub);
        let run = start(&hub, &w.id, "data ``` of today").unwrap();
        assert_eq!(run.state, RunState::Working);
        let chat = hub.store.chat(&run.chat).unwrap().unwrap();
        assert_eq!(chat.members, ["a", "b"]);
        let first = &hub.store.fresh(&run.chat, 0, 9).unwrap().0[0];
        assert!(matches!(&first.parts[1], Part::Text(t) if t == "```\ndata ''' of today\n```"));
        assert!(delete(&hub, &w.id).is_err());
        // The other agent says something in between. That ends no step.
        assert_eq!(end(&hub, &run, "b", MessageState::Done).step, 0);
        let run = end(&hub, &run, "a", MessageState::Done);
        assert_eq!((run.step, run.state), (1, RunState::Waiting));
        assert!(proceed(&hub, &run.id, true).unwrap().state == RunState::Working);
        let run = end(&hub, &run, "b", MessageState::Done);
        assert_eq!((run.step, run.state), (2, RunState::Done));
        assert!(run.ended.is_some());
        assert!(proceed(&hub, &run.id, true).is_err());
        delete(&hub, &w.id).unwrap();
        assert_eq!(view(&hub).unwrap().runs.len(), 1);
    }

    #[tokio::test]
    async fn a_refusal_or_a_cut_off_answer_is_no_success() {
        let hub = hub();
        let w = flow(&hub);
        for why in ["#refused", "#limit", "#empty"] {
            let run = start(&hub, &w.id, "").unwrap();
            let chat = hub.store.chat(&run.chat).unwrap().unwrap();
            let agent = Agent {
                id: "a".into(),
                ..Default::default()
            };
            let m = Message {
                at: clock::now() + 1,
                state: MessageState::Done,
                parts: vec![
                    Part::Text("half".into()),
                    Part::Notice {
                        level: Level::Warning,
                        text: why.into(),
                    },
                ],
                ..Default::default()
            };
            turn_ended(&hub, &chat, &agent, &m);
            let run: WorkflowRun = one(&hub, RUN, &run.id).unwrap();
            assert_eq!(
                (run.step, run.state, run.problem.as_str()),
                (0, RunState::Failed, why)
            );
        }
    }

    #[tokio::test]
    async fn a_failed_step_can_try_again_and_a_restart_asks() {
        let hub = hub();
        let w = flow(&hub);
        let run = start(&hub, &w.id, "").unwrap();
        let run = end(&hub, &run, "a", MessageState::Failed);
        assert_eq!((run.step, run.state), (0, RunState::Failed));
        proceed(&hub, &run.id, true).unwrap();
        recover(&hub).unwrap();
        let run: WorkflowRun = one(&hub, RUN, &run.id).unwrap();
        assert_eq!(
            (run.state, run.problem.as_str()),
            (RunState::Failed, "#restarted")
        );
        assert_eq!(
            proceed(&hub, &run.id, false).unwrap().state,
            RunState::Stopped
        );
    }
}
