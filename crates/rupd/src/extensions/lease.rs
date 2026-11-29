//! HU3, HU4: an Extension granted `todos.own` holds the Todos it owns on a lease that roundup's own
//! clock counts, and hears when one lapses.

use std::sync::Arc;
use std::time::{Duration, Instant};

use contracts::Actor;
use contracts::extension::{Capability, ToExtension, TodoEvent};

use super::Host;
use super::node::node_id;
use crate::Daemon;

/// How often the lease clock ticks.
const TICK: Duration = Duration::from_secs(5);

/// The most one tick counts: a Mac that slept through a tick adds no more than a missed beat.
const MAX_TICK: Duration = Duration::from_secs(10);

struct Judge<'a> {
    host: &'a Host,
}

impl todos::Judge for Judge<'_> {
    fn connected(&self, holder: &Actor) -> bool {
        self.host.is_live(&holder.id)
    }

    /// HU12b wires the GitHub channel here; until then no CI hold exists.
    fn report_waits(&self, _lease: &todos::Lease) -> bool {
        false
    }
}

impl Host {
    /// The Extension whose Actor is `actor_id` is granted `todos.own`.
    pub(crate) fn may_own_todos(&self, actor_id: &str) -> bool {
        self.state.lock().loaded.iter().any(|(dir, loaded)| {
            node_id(dir) == actor_id && loaded.granted.contains(&Capability::TodosOwn)
        })
    }

    fn is_live(&self, actor_id: &str) -> bool {
        self.state
            .lock()
            .loaded
            .iter()
            .any(|(dir, loaded)| node_id(dir) == actor_id && loaded.live.is_some())
    }

    /// Counts `elapsed` of roundup's running time against the leases and tells each Extension
    /// whose lease lapsed.
    pub(crate) async fn tick_leases(&self, daemon: &Daemon, elapsed: Duration) {
        let ctx = daemon.ctx(Actor::daemon());
        let millis = u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX);
        let lapsed = match daemon.todos.advance(&ctx, millis, &Judge { host: self }) {
            Ok(lapsed) => lapsed,
            Err(err) => {
                eprintln!("todo leases not advanced: {err}");
                return;
            }
        };
        for each in lapsed {
            self.tell_todo(
                &each.holder.id,
                each.todo.id,
                each.hold,
                TodoEvent::Lapsed,
                None,
            )
            .await;
        }
    }

    /// HU4, HU5: tells the live Extension `actor_id` what happened on a Todo it holds or lost.
    async fn tell_todo(
        &self,
        actor_id: &str,
        id: u32,
        hold: u64,
        event: TodoEvent,
        answer: Option<String>,
    ) {
        let child = self.state.lock().loaded.iter().find_map(|(dir, loaded)| {
            (node_id(dir) == actor_id)
                .then(|| loaded.live.clone())
                .flatten()
        });
        if let Some(child) = child {
            let _ = child
                .send(&ToExtension::Todo {
                    id,
                    hold,
                    event,
                    answer,
                })
                .await;
        }
    }

    /// Sends what the Todo calls since the last drain owe Extensions (HU5: `taken`, `answered`).
    pub(crate) async fn tell_notices(&self, daemon: &Daemon) {
        for notice in daemon.todos.take_notices() {
            self.tell_todo(
                &notice.holder.id,
                notice.todo,
                notice.hold,
                notice.event,
                notice.answer,
            )
            .await;
        }
    }

    /// Ticks the lease clock for as long as the Daemon runs.
    pub(super) fn run_leases(daemon: Arc<Daemon>) {
        tokio::spawn(async move {
            let mut last = Instant::now();
            let mut tick = tokio::time::interval(TICK);
            tick.tick().await;
            loop {
                tick.tick().await;
                let now = Instant::now();
                let elapsed = now.duration_since(last).min(MAX_TICK);
                last = now;
                daemon.extensions.tick_leases(&daemon, elapsed).await;
            }
        });
    }
}
