//! HU34: the `/` commands and skills of an Agent's own Claude Code session.

use std::path::Path;

use contracts::Actor;

use crate::{Agents, Observation};

impl Agents {
    /// HU34: learn the session's `/` commands, without a Model turn, when a reader first finds the
    /// list empty. A failed or empty ask marks the session asked (HU37), so `agent.commands` answers no commands without asking again.
    pub(crate) async fn ask_commands(&self, id: &str, attempt: &str, cwd: &Path) {
        let list = match self.launcher.commands(&self.dir, id, cwd).await {
            Ok(list) => list,
            Err(err) => {
                log::warn!("agents: {id}: no session commands: {err}");
                Vec::new()
            }
        };
        let _ = self
            .shared
            .observe(Actor::daemon(), id, attempt, Observation::Commands(list));
    }
}
