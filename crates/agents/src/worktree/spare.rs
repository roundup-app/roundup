//! HU83: the git side of a Spare Worktree, a detached checkout kept apart from every Agent's branch.

use std::path::Path;

use rpc::RpcError;

use super::{Git, Provision, exclude_worktrees, failed};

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
        let exclude = self.git_path(project, "info/exclude")?;
        exclude_worktrees(self, &project.join(exclude)).map_err(failed)?;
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

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use std::path::Path;
    use std::process::Command;

    use super::*;

    fn git(dir: &Path, args: &[&str]) -> String {
        let out = Command::new("git")
            .args(["-c", "user.name=t", "-c", "user.email=t@t"])
            .args(args)
            .current_dir(dir)
            .output()
            .unwrap();
        assert!(out.status.success(), "{args:?}");
        String::from_utf8(out.stdout).unwrap()
    }

    fn project() -> (tempfile::TempDir, std::path::PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let project = dir.path().canonicalize().unwrap();
        git(&project, &["init", "-q", "-b", "main"]);
        std::fs::write(project.join("a.txt"), "a\n").unwrap();
        git(&project, &["add", "."]);
        git(&project, &["commit", "-q", "-m", "one"]);
        (dir, project)
    }

    #[test]
    fn hu84_a_spare_leaves_roundup_excluded_before_any_spawn() {
        let (_dir, project) = project();
        let git_env = Git::from_env();
        let spare = project.join(".roundup/spares/one");
        git_env.add_spare(&project, &spare).unwrap();
        std::fs::write(project.join(".roundup/spare.json"), "{\"count\":2}").unwrap();
        assert_eq!(git(&project, &["status", "--porcelain"]), "");
    }

    #[test]
    fn hu84_the_exclude_holds_one_roundup_line() {
        let (_dir, project) = project();
        let git_env = Git::from_env();
        git_env
            .add_spare(&project, &project.join(".roundup/spares/one"))
            .unwrap();
        git_env
            .add_spare(&project, &project.join(".roundup/spares/two"))
            .unwrap();
        let plan = git_env.plan(&project, "x").unwrap();
        git_env.provision(&project, &plan).unwrap();
        let text = std::fs::read_to_string(project.join(".git/info/exclude")).unwrap();
        assert_eq!(text.matches(".roundup/").count(), 1);
    }
}
