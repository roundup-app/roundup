//! HU83: the git side of a Spare Worktree, a detached checkout kept apart from every Agent's branch.

use std::path::Path;

use rpc::RpcError;

use super::{Git, Provision, failed};

impl Git {
    /// Whether the Project's folder is on this machine, the only place a Spare Worktree is kept.
    pub(crate) fn keeps_spares(&self) -> bool {
        !self.is_forked() && matches!(self.remote(), Ok(None))
    }

    /// The commit a new Spare Worktree at `path` starts on: the Project's `HEAD`, detached.
    pub(crate) fn add_spare(&self, project: &Path, path: &Path) -> Result<String, RpcError> {
        let commit = self.head(project)?;
        self.run(
            project,
            &[
                "worktree",
                "add",
                "--detach",
                &path.to_string_lossy(),
                &commit,
            ],
        )
        .map_err(failed)?;
        Ok(commit)
    }

    pub(crate) fn git_path(&self, project: &Path, name: &str) -> Result<String, RpcError> {
        self.run(project, &["rev-parse", "--git-path", name])
            .map_err(failed)
    }

    pub(crate) fn head(&self, project: &Path) -> Result<String, RpcError> {
        self.run(project, &["rev-parse", "HEAD"]).map_err(failed)
    }

    pub(crate) fn remove_spare(&self, project: &Path, path: &Path) -> Result<(), RpcError> {
        self.run(
            project,
            &["worktree", "remove", "--force", &path.to_string_lossy()],
        )
        .map(drop)
        .map_err(failed)
    }

    /// Check the Spare Worktree out at `commit`, still detached.
    pub(crate) fn sync_spare(&self, path: &Path, commit: &str) -> Result<(), RpcError> {
        self.run(path, &["checkout", "--detach", commit])
            .map(drop)
            .map_err(failed)
    }

    /// The files that differ between two commits; `None` when git cannot compare them.
    pub(crate) fn spare_changes(
        &self,
        project: &Path,
        from: &str,
        to: &str,
    ) -> Option<Vec<String>> {
        let range = format!("{from}..{to}");
        let names = self
            .run(project, &["diff", "--name-only", "-z", &range])
            .ok()?;
        Some(
            names
                .split('\0')
                .filter(|name| !name.is_empty())
                .map(str::to_owned)
                .collect(),
        )
    }

    /// Move the Spare Worktree to the plan's path and put the plan's branch on it.
    pub(super) fn take_spare(
        &self,
        project: &Path,
        plan: &Provision,
        spare: &Path,
    ) -> Result<(), String> {
        if let Some(parent) = plan.worktree.path.parent() {
            std::fs::create_dir_all(parent).map_err(|err| err.to_string())?;
        }
        self.run(
            project,
            &[
                "worktree",
                "move",
                &spare.to_string_lossy(),
                &plan.worktree.path.to_string_lossy(),
            ],
        )?;
        self.run(&plan.worktree.path, &["checkout", &plan.worktree.branch])
            .map(drop)
    }
}
