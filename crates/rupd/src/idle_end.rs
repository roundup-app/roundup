//! ISE8838a: the Daemon's clock for ending a reported idle Job's session.

use std::sync::Arc;
use std::time::Duration;

use agents::IdleWatch;

use crate::Daemon;

/// How often the Daemon looks for a Job whose ten idle minutes have passed.
const PASS_EVERY: Duration = Duration::from_secs(15);

const RESOURCES_EVERY: Duration = Duration::from_secs(5);

impl Daemon {
    /// One pass at the tokio clock's `now`; answers the Jobs it ended.
    pub async fn end_idle_jobs(&self, watch: &mut IdleWatch) -> Vec<String> {
        let Some(messages) = self.sender.get() else {
            return Vec::new();
        };
        let reported = |id: &str| {
            Ok(messages
                .result_reports(id)?
                .into_iter()
                .map(|report| report.attempt)
                .collect())
        };
        match self
            .agents
            .end_idle_jobs(watch, tokio::time::Instant::now(), reported)
            .await
        {
            Ok(ended) => ended,
            Err(err) => {
                log::warn!("idle end pass failed: {err}");
                Vec::new()
            }
        }
    }

    /// RE9023: look for moved Resource numbers every `RESOURCES_EVERY` while an Agent runs.
    pub fn start_resource_pushes(self: &Arc<Self>) {
        let daemon = Arc::downgrade(self);
        tokio::spawn(async move {
            let mut every = tokio::time::interval(RESOURCES_EVERY);
            every.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
            loop {
                every.tick().await;
                let Some(daemon) = daemon.upgrade() else {
                    break;
                };
                daemon.push_resource_changes().await;
            }
        });
    }

    /// Run a pass every `PASS_EVERY` until the Daemon ends.
    pub fn start_idle_end(self: &Arc<Self>) {
        let daemon = Arc::downgrade(self);
        tokio::spawn(async move {
            let mut watch = IdleWatch::default();
            let mut every = tokio::time::interval(PASS_EVERY);
            every.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
            loop {
                every.tick().await;
                let Some(daemon) = daemon.upgrade() else {
                    break;
                };
                daemon.end_idle_jobs(&mut watch).await;
            }
        });
    }
}
