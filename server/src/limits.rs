//! Enforceable parallel work limits: a global number of running brains and a limit per agent.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use smidvi_shared::Fault;
use tokio::sync::Notify;

use crate::hub::Hub;

#[derive(Default)]
struct State {
    total: u32,
    per_agent: HashMap<String, u32>,
}

pub struct Limiter {
    state: Mutex<State>,
    wake: Notify,
}

/// Holds one global and one per-agent place while a brain is running.
pub struct Pass {
    limiter: Arc<Limiter>,
    agent: String,
}

impl Drop for Pass {
    fn drop(&mut self) {
        let mut s = self.limiter.state.lock().unwrap_or_else(|e| e.into_inner());
        s.total = s.total.saturating_sub(1);
        if let Some(n) = s.per_agent.get_mut(&self.agent) {
            *n = n.saturating_sub(1);
            if *n == 0 {
                s.per_agent.remove(&self.agent);
            }
        }
        drop(s);
        self.limiter.wake.notify_waiters();
    }
}

impl Limiter {
    pub fn new() -> Limiter {
        Limiter {
            state: Mutex::new(State::default()),
            wake: Notify::new(),
        }
    }

    fn limits(hub: &Hub) -> (u32, u32) {
        let d = crate::settings::agent_defaults(hub).unwrap_or_default();
        let total = if d.threads_total == 0 {
            hub.config.work.most.max(1) as u32
        } else {
            d.threads_total
        };
        let per = d.parallel_per_agent.max(1);
        (total.max(1), per.max(1))
    }

    pub fn try_take(self: &Arc<Self>, hub: &Hub, agent: &str) -> Option<Pass> {
        let (max_total, max_agent) = Self::limits(hub);
        let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let mine = s.per_agent.get(agent).copied().unwrap_or(0);
        if s.total >= max_total || mine >= max_agent {
            return None;
        }
        s.total += 1;
        *s.per_agent.entry(agent.to_string()).or_default() += 1;
        drop(s);
        Some(Pass {
            limiter: self.clone(),
            agent: agent.to_string(),
        })
    }

    pub async fn wait(&self) {
        self.wake.notified().await;
    }

    /// Wakes waiters after a settings change.
    pub fn notify(&self) {
        self.wake.notify_waiters();
    }
}

/// For tests: push a settings save through the same check.
pub fn _unused(_: Result<(), Fault>) {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use crate::store::Store;

    fn hub(max: u32, per: u32) -> Arc<Hub> {
        let dir = std::env::temp_dir().join(format!("smidvi-limits-{}", crate::reply::random(6)));
        std::fs::create_dir_all(dir.join("files")).unwrap();
        let text = format!(
            "listen='127.0.0.1:1'\ndata='{}'\nweb='/w'\nzone='Europe/Amsterdam'\ntrusted_proxy='127.0.0.1'\n[work]\nmost=3\n[[brain]]\nid='plain'\nname='Plain'\ncommand='true'\n",
            dir.display()
        );
        let config = Config::parse(&text).unwrap();
        let store = Store::open(&dir.join("smidvi.db")).unwrap();
        store.claim("Sam", "$argon2id$x").unwrap();
        store.set("rights_mode", Some("full")).unwrap();
        let hub = Arc::new(Hub::new(config, store).unwrap());
        let mut d = crate::settings::agent_defaults(&hub).unwrap();
        d.threads_total = max;
        d.parallel_per_agent = per;
        let text = serde_json::to_string(&d).unwrap();
        hub.store.set("agent_defaults", Some(&text)).unwrap();
        hub
    }

    #[test]
    fn global_and_per_agent_limits_are_real() {
        let hub = hub(2, 1);
        let lim = Arc::new(Limiter::new());
        let a = lim.try_take(&hub, "a").unwrap();
        assert!(lim.try_take(&hub, "a").is_none());
        let b = lim.try_take(&hub, "b").unwrap();
        assert!(lim.try_take(&hub, "b").is_none());
        assert!(lim.try_take(&hub, "c").is_none());
        drop(a);
        let c = lim.try_take(&hub, "c").unwrap();
        assert!(lim.try_take(&hub, "c").is_none());
        drop(c);
        drop(b);
        assert!(lim.try_take(&hub, "c").is_some());
    }

    #[test]
    fn zero_total_uses_config_work_most() {
        let hub = hub(0, 4);
        let lim = Arc::new(Limiter::new());
        let mut held = Vec::new();
        for i in 0..3 {
            held.push(lim.try_take(&hub, &format!("a{i}")).unwrap());
        }
        assert!(lim.try_take(&hub, "extra").is_none());
        drop(held);
    }
}
