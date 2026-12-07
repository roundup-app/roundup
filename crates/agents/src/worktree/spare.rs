//! HU83: the git side of a Spare Worktree, a detached checkout kept apart from every Agent's branch.

use std::path::Path;

use rpc::RpcError;

use super::{Git, Provision, failed};

impl Git {
    /// Whether the Project's folder is on this machine, the only place a Spare Worktree is kept.
    pub(crate) fn keeps_spares(&self) -> bool {
        !self.is_forked() && matches!(self.remote(), Ok(None))
    }

    /// The commit a new Spare Worktree starts on, and the commit a spawn's new branch would start
    /// on (G2c, G2d): the Project's `HEAD`, or the Base's upstream tip last fetched when `HEAD` is
    /// behind it. A Spare Worktree made there takes a branch at the same commit with no file written.
    pub(crate) fn spare_target(&self, project: &Path) -> Result<String, RpcError> {
        let head = self.head(project)?;
        let base = self.base(project)?;
        Ok(self.start_commit(project, &base, None, None, head))
    }

    /// A new detached Spare Worktree at `path`, on `spare_target`. Registering it takes the
    /// repository's lock for an instant; writing its files, which takes seconds, does not, so a
    /// spawn's own git commands never queue behind it.
    pub(crate) fn add_spare(&self, project: &Path, path: &Path) -> Result<String, RpcError> {
        let commit = self.spare_target(project)?;
        self.run(
            project,
            &[
                "worktree",
                "add",
                "--detach",
                "--no-checkout",
                &path.to_string_lossy(),
                &commit,
            ],
        )
        .map_err(failed)?;
        self.reader()
            .run(path, &["checkout", "--force", "--detach", &commit])
            .map_err(failed)?;
        Ok(commit)
    }

    pub(crate) fn git_path(&self, project: &Path, name: &str) -> Result<String, RpcError> {
        self.run(project, &["rev-parse", "--git-path", name])
            .map_err(failed)
    }

    /// The branch checked out in the Project: the Base (G2).
    pub(crate) fn base(&self, project: &Path) -> Result<String, RpcError> {
        self.run(project, &["symbolic-ref", "--short", "HEAD"])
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
        self.reader()
            .run(path, &["checkout", "--detach", commit])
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

    /// Put the plan's branch on the Spare Worktree, which the plan names as its path (WL8847a).
    /// A branch at the commit the Spare Worktree holds is entered by pointing `HEAD` at it: no
    /// file is read or written. Any other commit takes a `checkout`.
    pub(super) fn take_spare(&self, plan: &Provision) -> Result<(), String> {
        let spare = &plan.worktree.path;
        let branch = format!("refs/heads/{}", plan.worktree.branch);
        if self.run(spare, &["rev-parse", "HEAD"]).as_deref() == Ok(plan.commit.as_str()) {
            return self
                .run(spare, &["symbolic-ref", "HEAD", &branch])
                .map(drop);
        }
        self.run(spare, &["checkout", &plan.worktree.branch])
            .map(drop)
    }

    /// WL8847d: remove each clean Spare Worktree a build before WL8847a left in
    /// `<project>/.roundup/spares`, and keep every other one; then the emptied folders.
    pub(crate) fn retire_old_spares(&self, project: &Path) {
        let roundup = project.join(".roundup");
        let folder = roundup.join("spares");
        let Ok(entries) = std::fs::read_dir(&folder) else {
            return;
        };
        let Ok(head) = self.head(project) else {
            return;
        };
        for path in entries.flatten().map(|entry| entry.path()) {
            if !path.is_dir() || !self.old_spare_is_clean(&path, &head) {
                continue;
            }
            let removed = self
                .run(project, &["worktree", "remove", &path.to_string_lossy()])
                .is_ok();
            if removed {
                let _ = std::fs::remove_file(path.with_extension("ready"));
            }
        }
        let _ = std::fs::remove_dir(&folder);
        let _ = std::fs::remove_dir(&roundup);
    }

    fn old_spare_is_clean(&self, path: &Path, base: &str) -> bool {
        let status = self.run(path, &["status", "--porcelain"]);
        let ahead = self.run(path, &["rev-list", "HEAD", "--not", base]);
        matches!((status, ahead), (Ok(status), Ok(ahead)) if status.is_empty() && ahead.is_empty())
    }

    /// Whether the folder is a detached checkout: a Spare Worktree, not an Agent's.
    pub(crate) fn is_detached(&self, path: &Path) -> bool {
        self.run(path, &["symbolic-ref", "-q", "HEAD"]).is_err()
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
    fn wl8847c_a_spare_never_writes_the_exclude() {
        let (_dir, project) = project();
        let before = std::fs::read(project.join(".git/info/exclude")).ok();
        let outside = tempfile::tempdir().unwrap();
        Git::from_env()
            .add_spare(&project, &outside.path().join("spare-1"))
            .unwrap();
        assert_eq!(
            std::fs::read(project.join(".git/info/exclude")).ok(),
            before
        );
        assert_eq!(git(&project, &["status", "--porcelain"]), "");
    }
}
