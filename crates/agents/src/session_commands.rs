//! HU34: the `/` commands and skills of an Agent's own Claude Code session.

use std::path::Path;
use std::sync::Arc;

use contracts::Actor;

use crate::{Agents, Observation};

impl Agents {
    /// HU34: learn the session's `/` commands once it starts, without a Model turn. A failed ask
    /// leaves the list empty, which `agent.commands` answers as no commands.
    pub(crate) fn ask_commands(&self, id: &str, attempt: &str, cwd: &Path) {
        let (launcher, dir, shared) = (
            self.launcher.clone(),
            self.dir.clone(),
            Arc::clone(&self.shared),
        );
        let (id, attempt, cwd) = (id.to_owned(), attempt.to_owned(), cwd.to_owned());
        tokio::spawn(async move {
            match launcher.commands(&dir, &id, &cwd).await {
                Ok(list) => {
                    let _ =
                        shared.observe(Actor::daemon(), &id, &attempt, Observation::Commands(list));
                }
                Err(err) => eprintln!("agents: {id}: no session commands: {err}"),
            }
        });
    }
}
