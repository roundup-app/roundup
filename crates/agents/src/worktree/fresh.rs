//! G2c: where a new branch starts. Refs are fetched into `refs/remotes/` alone, so the Project's
//! `HEAD`, branch, index and files stay as they were.

use std::path::Path;
use std::time::{Duration, Instant};

use super::Git;

const FETCH_BUDGET: Duration = Duration::from_secs(5);

impl Git {
    /// The commit a new branch starts at: `existing`, the branch's own tip, else `branch`'s tip on `origin` when the spawn names one
    /// there, else the Base's upstream tip when `head` is behind it, else `head`.
    pub(super) fn start_commit(
        &self,
        project: &Path,
        base: &str,
        branch: Option<&str>,
        existing: Option<String>,
        head: String,
    ) -> String {
        if let Some(tip) = existing {
            return tip;
        }
        let head = head.as_str();
        let end = Instant::now() + FETCH_BUDGET;
        match self.fresh_tip(project, base, branch, head, end) {
            Ok(Some(tip)) => tip,
            Ok(None) => head.to_owned(),
            Err(err) => {
                eprintln!(
                    "agents: the remote did not answer, starting from the last fetched refs: {err}"
                );
                self.last_fetched_tip(project, base, branch, head)
                    .unwrap_or_else(|| head.to_owned())
            }
        }
    }

    fn fresh_tip(
        &self,
        project: &Path,
        base: &str,
        branch: Option<&str>,
        head: &str,
        end: Instant,
    ) -> Result<Option<String>, String> {
        if let Some(branch) = branch {
            if self.has_remote(project, "origin") {
                let name = format!("refs/heads/{branch}");
                let listed =
                    self.fetch_within(project, &["ls-remote", "--heads", "origin", &name], end)?;
                if !listed.trim().is_empty() {
                    let tracking = format!("refs/remotes/origin/{branch}");
                    self.fetch_within(
                        project,
                        &[
                            "fetch",
                            "--no-tags",
                            "--no-write-fetch-head",
                            "origin",
                            &format!("+{name}:{tracking}"),
                        ],
                        end,
                    )?;
                    return Ok(self.read(project, &tracking));
                }
            }
        }
        let Some((remote, merge, tracking)) = self.upstream_of(project, base) else {
            return Ok(None);
        };
        self.fetch_within(
            project,
            &[
                "fetch",
                "--no-tags",
                "--no-write-fetch-head",
                &remote,
                &format!("+{merge}:{tracking}"),
            ],
            end,
        )?;
        Ok(self.behind_tip(project, &tracking, head))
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
        let (_, _, tracking) = self.upstream_of(project, base)?;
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

    /// The remote, the branch ref on it and the local ref that tracks it, for `base`.
    fn upstream_of(&self, project: &Path, base: &str) -> Option<(String, String, String)> {
        let remote = self
            .run(
                project,
                &["config", "--get", &format!("branch.{base}.remote")],
            )
            .ok()?;
        let merge = self
            .run(
                project,
                &["config", "--get", &format!("branch.{base}.merge")],
            )
            .ok()?;
        if remote == "." {
            return None;
        }
        let tracking = self
            .run(
                project,
                &[
                    "rev-parse",
                    "--symbolic-full-name",
                    &format!("{base}@{{upstream}}"),
                ],
            )
            .ok()?;
        Some((remote, merge, tracking))
    }

    fn fetch_within(&self, project: &Path, args: &[&str], end: Instant) -> Result<String, String> {
        let left = end.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err("the 5 s budget is spent".to_owned());
        }
        self.network(project, args, left).map_err(|err| err.message)
    }
}
