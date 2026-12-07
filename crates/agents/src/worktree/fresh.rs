//! G2c, G2d: where a new branch starts, and the fetch that keeps that place current. A spawn reads
//! refs the repository already holds and runs no network git; `refresh` fetches them into
//! `refs/remotes/` alone on its own schedule, so the Project's `HEAD`, branch, index and files stay
//! as they were.

use std::path::Path;

use rpc::RpcError;

use super::Git;
use super::remote_main::FETCH_LIMIT;

impl Git {
    /// The commit a new branch starts at: `existing`, the branch's own tip, else the tip last
    /// fetched of `branch` on `origin` when the spawn names one there, else the Base's upstream tip
    /// last fetched when `head` is behind it, else `head`. Local reads only.
    pub(super) fn start_commit(
        &self,
        project: &Path,
        base: &str,
        branch: Option<&str>,
        existing: Option<String>,
        head: String,
    ) -> String {
        existing
            .or_else(|| self.last_fetched_tip(project, base, branch, &head))
            .unwrap_or(head)
    }

    /// Fetch what `start_commit` reads: every branch of `origin`, and the Base's upstream when that
    /// is another remote. Each remote is tried on its own; the first failure is returned after the
    /// rest ran.
    pub fn refresh(&self, project: &Path, base: &str) -> Result<(), RpcError> {
        let mut remotes = Vec::new();
        if self.has_remote(project, "origin") {
            remotes.push("origin".to_owned());
        }
        if let Some(remote) = self.upstream_remote(project, base)
            && !remotes.contains(&remote)
        {
            remotes.push(remote);
        }
        let mut failed = Ok(());
        for remote in remotes {
            let fetched = self.network(
                project,
                &[
                    "-c",
                    "gc.auto=0",
                    "-c",
                    "maintenance.auto=false",
                    "fetch",
                    "--no-tags",
                    "--no-write-fetch-head",
                    "--no-recurse-submodules",
                    &remote,
                ],
                FETCH_LIMIT,
            );
            if failed.is_ok() {
                failed = fetched.map(drop);
            }
        }
        failed
    }

    fn last_fetched_tip(
        &self,
        project: &Path,
        base: &str,
        branch: Option<&str>,
        head: &str,
    ) -> Option<String> {
        if let Some(tip) =
            branch.and_then(|b| self.read(project, &format!("refs/remotes/origin/{b}")))
        {
            return Some(tip);
        }
        let tracking = self.tracking_of(project, base)?;
        self.behind_tip(project, &tracking, head)
    }

    fn behind_tip(&self, project: &Path, tracking: &str, head: &str) -> Option<String> {
        let tip = self.read(project, tracking)?;
        let behind = self
            .output(project, &["merge-base", "--is-ancestor", head, &tip], None)
            .is_ok_and(|out| out.status.success());
        (behind && tip != head).then_some(tip)
    }

    fn read(&self, project: &Path, name: &str) -> Option<String> {
        self.run(
            project,
            &[
                "rev-parse",
                "--verify",
                "--quiet",
                &format!("{name}^{{commit}}"),
            ],
        )
        .ok()
    }

    fn has_remote(&self, project: &Path, remote: &str) -> bool {
        self.run(
            project,
            &["config", "--get", &format!("remote.{remote}.url")],
        )
        .is_ok()
    }

    /// The remote `base` tracks; `None` when it tracks no remote or a local branch.
    fn upstream_remote(&self, project: &Path, base: &str) -> Option<String> {
        self.run(
            project,
            &["config", "--get", &format!("branch.{base}.remote")],
        )
        .ok()
        .filter(|remote| remote != ".")
    }

    /// The local ref that tracks `base`'s upstream, when that is a remote branch.
    fn tracking_of(&self, project: &Path, base: &str) -> Option<String> {
        self.run(
            project,
            &[
                "rev-parse",
                "--symbolic-full-name",
                &format!("{base}@{{upstream}}"),
            ],
        )
        .ok()
        .filter(|name| name.starts_with("refs/remotes/"))
    }
}
