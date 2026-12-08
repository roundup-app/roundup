//! G2d: keep the refs a new Worktree starts from current, off the spawn path. The network fetch runs
//! when the Project opens, when its `worktrees` setting turns on, and on a timer; a spawn only reads
//! what the last fetch left.

use super::*;

/// How long the refs may go unfetched while the Daemon runs.
const EVERY: Duration = Duration::from_secs(120);

impl Shared {
    /// Fetch the remote into `refs/remotes/`, then bring the Spare Worktrees to the new tip. A
    /// remote that does not answer leaves the refs as they were.
    async fn refresh_refs(&self) {
        if !self.worktrees_on() {
            return;
        }
        let (git, project) = (self.git.clone(), self.project_dir.clone());
        let fetched = tokio::task::spawn_blocking(move || {
            let base = git.base(&project)?;
            git.refresh(&project, &base)
        })
        .await;
        match fetched {
            Ok(Ok(())) => {}
            Ok(Err(err)) => log::warn!(
                "agents: the remote did not answer, new Worktrees start from the refs last fetched: {err}"
            ),
            Err(err) => log::warn!("agents: the fetch task ended: {err}"),
        }
        self.keep_spares().await;
    }

    /// `refresh_refs` on a task of its own.
    pub(crate) fn refresh_refs_later(&self) {
        if let Some(shared) = self.me.upgrade() {
            tokio::spawn(async move { shared.refresh_refs().await });
        }
    }
}

impl Agents {
    /// G2d: fetch now and every two minutes until the Daemon ends, and probe Claude Code once so no
    /// spawn waits for it. Call once after `Agents::open`; it returns at once.
    pub fn keep_fresh(&self) {
        let (launcher, data) = (self.launcher.clone(), self.dir.clone());
        tokio::spawn(async move {
            if let Err(err) = launcher.warm(&data).await {
                log::warn!("agents: the first launch will probe Claude Code itself: {err}");
            }
        });
        let shared = self.shared.me.clone();
        tokio::spawn(async move {
            let mut every = tokio::time::interval(EVERY);
            every.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
            loop {
                every.tick().await;
                let Some(open) = shared.upgrade() else {
                    return;
                };
                open.refresh_refs().await;
            }
        });
    }
}
