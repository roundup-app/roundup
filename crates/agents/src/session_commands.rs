//! HU34: the `/` commands and skills of an Agent's own Claude Code session.

use std::path::Path;

use contracts::Actor;

use crate::{Agents, Observation};

impl Agents {
    /// HU34: learn the session's `/` commands, without a Model turn, when a reader first finds the
    /// list empty. A failed ask leaves the list empty, which `agent.commands` answers as no commands.
    pub(crate) async fn ask_commands(&self, id: &str, attempt: &str, cwd: &Path) {
        match self.launcher.commands(&self.dir, id, cwd).await {
            Ok(list) if !list.is_empty() => {
                let _ =
                    self.shared
                        .observe(Actor::daemon(), id, attempt, Observation::Commands(list));
            }
            Ok(_) => {}
            Err(err) => eprintln!("agents: {id}: no session commands: {err}"),
        }
    }
}
