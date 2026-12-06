//! LR8672a, LR8672b: what the Base's remote already holds. Reads only: nothing here writes a ref,
//! the index or a file of the checkout.

use std::collections::BTreeSet;
use std::path::Path;

use contracts::agent::{ChangedFile, ChangedStatus};
use rpc::RpcError;

use super::{Git, Worktree, failed};

/// More files than this are not judged: each costs a few git reads.
const JUDGED: usize = 200;

impl Git {
    /// The remote-tracking ref the local branch `base` tracks, none for a Base without one.
    pub(super) fn upstream(&self, project: &Path, base: &str) -> Option<String> {
        let name = format!("{base}@{{upstream}}");
        let found = self
            .run(
                project,
                &["rev-parse", "--abbrev-ref", "--symbolic-full-name", &name],
            )
            .ok()?;
        self.commit_at(project, &found).map(|_| found)
    }

    /// LR8672e: restores every changed file `upstream` already holds to its committed state, or
    /// deletes it when untracked, so that nothing but work that has landed is left to remove.
    pub(super) fn drop_landed(&self, project: &Path, worktree: &Worktree) -> Result<(), RpcError> {
        if !self.exists(&worktree.path) {
            return Ok(());
        }
        let (_, landed) = self.leftovers(project, worktree, false)?;
        for path in landed {
            let tracked = self
                .run(
                    &worktree.path,
                    &["ls-files", "--error-unmatch", "--", &path],
                )
                .is_ok();
            if tracked {
                self.run(&worktree.path, &["checkout", "HEAD", "--", &path])
                    .map_err(failed)?;
            } else {
                std::fs::remove_file(worktree.path.join(&path)).map_err(failed)?;
            }
        }
        Ok(())
    }

    /// LR8672a: the commits of `tip` whose patch `upstream` lacks.
    pub(super) fn unlanded_commits(
        &self,
        project: &Path,
        upstream: &str,
        tip: &str,
    ) -> Result<Vec<String>, RpcError> {
        let range = format!("{upstream}...{tip}");
        Ok(self
            .run(
                project,
                &["rev-list", "--right-only", "--cherry-pick", &range],
            )
            .map_err(failed)?
            .lines()
            .map(str::to_owned)
            .collect())
    }

    /// LR8672d: marks each file whose change `upstream` holds, in `dir`'s working tree (or its
    /// `end` commit), measured from `base`.
    pub(super) fn mark_landed(
        &self,
        dir: &Path,
        base: &str,
        end: Option<&str>,
        upstream: &str,
        files: &mut [ChangedFile],
    ) {
        if files.len() > JUDGED {
            return;
        }
        for file in files.iter_mut() {
            file.landed = self.file_landed(dir, base, end, upstream, &file.path, file.status);
        }
    }

    /// LR8672b: the paths among `entries` (path, status) whose change `upstream` holds.
    pub(super) fn landed_paths(
        &self,
        dir: &Path,
        base: &str,
        upstream: &str,
        entries: &[(String, ChangedStatus)],
    ) -> BTreeSet<String> {
        if entries.len() > JUDGED {
            return BTreeSet::new();
        }
        entries
            .iter()
            .filter(|(path, status)| self.file_landed(dir, base, None, upstream, path, *status))
            .map(|(path, _)| path.clone())
            .collect()
    }

    fn file_landed(
        &self,
        dir: &Path,
        base: &str,
        end: Option<&str>,
        upstream: &str,
        path: &str,
        status: ChangedStatus,
    ) -> bool {
        let spec = format!("{upstream}:{path}");
        let theirs = self
            .run(dir, &["rev-parse", "--verify", "--quiet", &spec])
            .ok();
        if status == ChangedStatus::Deleted {
            return theirs.is_none();
        }
        let Some(theirs) = theirs else { return false };
        let ours = match end {
            Some(end) => self.run(
                dir,
                &["rev-parse", "--verify", "--quiet", &format!("{end}:{path}")],
            ),
            None => self.run(dir, &["hash-object", "--", path]),
        };
        if ours.is_ok_and(|ours| ours == theirs) {
            return true;
        }
        let started = self.run(
            dir,
            &[
                "rev-parse",
                "--verify",
                "--quiet",
                &format!("{base}:{path}"),
            ],
        );
        if started.is_ok_and(|started| started == theirs) {
            return false;
        }
        status == ChangedStatus::Modified && self.reverse_applies(dir, base, end, &spec, path)
    }

    /// Whether the diff of `path` from `base` reverse-applies on the file as `spec` holds it,
    /// checked in a scratch folder so no checkout is touched.
    fn reverse_applies(
        &self,
        dir: &Path,
        base: &str,
        end: Option<&str>,
        spec: &str,
        path: &str,
    ) -> bool {
        let mut diff = vec![
            "--no-optional-locks",
            "diff",
            "--no-color",
            "--no-ext-diff",
            base,
        ];
        diff.extend(end);
        diff.extend(["--", path]);
        let Ok(patch) = self.output(dir, &diff, None) else {
            return false;
        };
        let text = String::from_utf8_lossy(&patch.stdout);
        if !patch.status.success() || text.is_empty() || text.contains("GIT binary patch") {
            return false;
        }
        let Ok(content) = self.output(dir, &["cat-file", "blob", spec], None) else {
            return false;
        };
        let Ok(scratch) = tempfile::tempdir() else {
            return false;
        };
        let target = scratch.path().join(path);
        let written = target
            .parent()
            .is_some_and(|parent| std::fs::create_dir_all(parent).is_ok())
            && std::fs::write(&target, &content.stdout).is_ok();
        written
            && self
                .output(
                    scratch.path(),
                    &["apply", "-R", "--check", "-"],
                    Some(&text),
                )
                .is_ok_and(|checked| checked.status.success())
    }
}

#[cfg(test)]
#[path = "landed_tests.rs"]
mod tests;
