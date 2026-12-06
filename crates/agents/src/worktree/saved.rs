//! AF8717b: the work of an Agent's folder, kept as a ref outside `refs/heads/` before the folder goes.

use std::path::Path;
use std::process::{Command, Stdio};

use rpc::RpcError;

use super::{Git, Worktree, failed};

/// The ref holding an Agent's saved work.
pub fn saved_ref(id: &str) -> String {
    format!("refs/roundup/saved/{id}")
}

/// The ref holding what the Agent had staged, so a restore stages the same files.
fn staged_ref(id: &str) -> String {
    format!("refs/roundup/saved-index/{id}")
}

impl Git {
    /// Save every commit the Base lacks and the staged, unstaged and new files git does not
    /// ignore, as one commit on top of them. Ignored files are not saved. The folder's own index
    /// and files stay as they are. An Agent whose work is all on its Base saves no ref.
    pub fn save_work(&self, project: &Path, worktree: &Worktree) -> Result<bool, RpcError> {
        if worktree.adopted {
            return Ok(false);
        }
        let (dirty, ahead) = self.unlanded(project, worktree)?;
        let id = worktree
            .branch
            .strip_prefix("roundup/agent-")
            .unwrap_or(&worktree.branch);
        if dirty == 0 && ahead == 0 {
            // With the folder gone, `unlanded` cannot see its work: only a folder that is there
            // and clean makes an earlier save stale.
            if self.exists(&worktree.path) {
                self.delete_saved_refs(project, id)?;
            }
            return Ok(false);
        }
        if !self.exists(&worktree.path) {
            let branch = format!("refs/heads/{}", worktree.branch);
            // A save made while the folder was there holds the branch and its files: keep it.
            let kept = self.reference(project, &saved_ref(id))?.is_some()
                && self
                    .run(
                        project,
                        &["merge-base", "--is-ancestor", &branch, &saved_ref(id)],
                    )
                    .is_ok();
            if !kept {
                self.run(project, &["update-ref", &saved_ref(id), &branch])
                    .map_err(failed)?;
            }
            return Ok(true);
        }
        let index = tempfile::NamedTempFile::new().map_err(failed)?;
        let scratch = |args: &[&str]| -> Result<String, RpcError> {
            let output = Command::new("git")
                .current_dir(&worktree.path)
                .env("PATH", &self.path)
                .env("GIT_INDEX_FILE", index.path())
                .env("GIT_AUTHOR_NAME", "roundup")
                .env("GIT_AUTHOR_EMAIL", "roundup@localhost")
                .env("GIT_COMMITTER_NAME", "roundup")
                .env("GIT_COMMITTER_EMAIL", "roundup@localhost")
                .args(args)
                .stdin(Stdio::null())
                .output()
                .map_err(failed)?;
            if !output.status.success() {
                return Err(failed(String::from_utf8_lossy(&output.stderr).trim()));
            }
            Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
        };
        let head = scratch(&["rev-parse", "HEAD"])?;
        let staged = self
            .run(&worktree.path, &["write-tree"])
            .map_err(failed)?
            .trim()
            .to_owned();
        let staged = scratch(&[
            "commit-tree",
            &staged,
            "-p",
            &head,
            "-m",
            "roundup saved index",
        ])?;
        scratch(&["read-tree", &head])?;
        scratch(&["add", "-A"])?;
        let tree = scratch(&["write-tree"])?;
        let commit = scratch(&[
            "commit-tree",
            &tree,
            "-p",
            &head,
            "-m",
            "roundup saved work",
        ])?;
        self.run(project, &["update-ref", &staged_ref(id), &staged])
            .map_err(failed)?;
        self.run(project, &["update-ref", &saved_ref(id), &commit])
            .map_err(failed)?;
        Ok(true)
    }

    /// AF8798: a save the folder was made from, or one the Base has caught up with, holds nothing.
    fn delete_saved_refs(&self, project: &Path, id: &str) -> Result<(), RpcError> {
        for reference in [saved_ref(id), staged_ref(id)] {
            if self.reference(project, &reference)?.is_none() {
                continue;
            }
            self.run(project, &["update-ref", "-d", &reference])
                .map_err(failed)?;
        }
        Ok(())
    }

    /// AF8717e: an ended Agent's folder and branch go, its work saved first when the Base lacks
    /// any of it. The deleting of the set-aside directory is the caller's, after the reply.
    /// `None` when there was no folder to release (adopted, prepared or already gone).
    pub fn release_ended(
        &self,
        project: &Path,
        worktree: &Worktree,
    ) -> Result<Option<std::path::PathBuf>, RpcError> {
        if worktree.adopted
            || self.is_enrolled(&worktree.path)
            || !worktree.path.try_exists().map_err(failed)?
        {
            return Ok(None);
        }
        self.remove_aside(project, worktree, false)
    }

    /// AF8717e: an Agent resumed without a folder gets one at its recorded path: from its saved
    /// work, or fresh from the Base when none was saved.
    pub fn make_again(&self, project: &Path, worktree: &Worktree) -> Result<(), RpcError> {
        if worktree.adopted || worktree.path.try_exists().map_err(failed)? {
            return Ok(());
        }
        if self.restore_saved(project, worktree)? {
            return Ok(());
        }
        let branch = format!("refs/heads/{}", worktree.branch);
        let start = if self.reference(project, &branch)?.is_some() {
            None
        } else {
            Some(worktree.base.as_str())
        };
        let path = worktree.path.to_string_lossy();
        let args: Vec<&str> = match start {
            Some(base) => vec!["worktree", "add", "-b", &worktree.branch, &path, base],
            None => vec!["worktree", "add", &path, &worktree.branch],
        };
        self.run(project, &args).map_err(failed)?;
        Ok(())
    }

    /// AF8717c: make the folder again at the recorded path and branch from the saved work: the
    /// commits, then every saved file as an unstaged change. `false` when no work was saved.
    pub fn restore_saved(&self, project: &Path, worktree: &Worktree) -> Result<bool, RpcError> {
        let id = worktree
            .branch
            .strip_prefix("roundup/agent-")
            .unwrap_or(&worktree.branch);
        let saved = saved_ref(id);
        if self.reference(project, &saved)?.is_none() {
            return Ok(false);
        }
        if worktree.path.try_exists().map_err(failed)? {
            return Ok(true);
        }
        let wrapped = self
            .run(project, &["log", "-1", "--format=%s", &saved])
            .map_err(failed)?
            == "roundup saved work";
        let (head, staged) = if wrapped {
            (format!("{saved}^"), Some(staged_ref(id)))
        } else {
            (saved.clone(), None)
        };
        self.run(
            project,
            &[
                "worktree",
                "add",
                "-b",
                &worktree.branch,
                &worktree.path.to_string_lossy(),
                &head,
            ],
        )
        .map_err(failed)?;
        self.run(
            &worktree.path,
            &[
                "restore",
                &format!("--source={saved}"),
                "--worktree",
                "--staged",
                "--",
                ".",
            ],
        )
        .map_err(failed)?;
        match staged {
            Some(staged) => self
                .run(
                    &worktree.path,
                    &[
                        "restore",
                        &format!("--source={staged}"),
                        "--staged",
                        "--",
                        ".",
                    ],
                )
                .map_err(failed)?,
            None => self.run(&worktree.path, &["reset", "-q"]).map_err(failed)?,
        };
        self.delete_saved_refs(project, id)?;
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn git(dir: &Path, args: &[&str]) -> String {
        let out = Command::new("git")
            .current_dir(dir)
            .args(args)
            .output()
            .unwrap();
        assert!(out.status.success(), "{args:?}");
        String::from_utf8_lossy(&out.stdout).trim().to_owned()
    }

    fn fixture() -> (tempfile::TempDir, Git, Worktree) {
        let dir = tempfile::tempdir().unwrap();
        let git_ = Git::from_env();
        for args in [
            &["init", "-q", "-b", "main"][..],
            &["config", "user.email", "t@example.com"],
            &["config", "user.name", "T"],
        ] {
            git(dir.path(), args);
        }
        std::fs::write(dir.path().join(".gitignore"), "target\n").unwrap();
        std::fs::write(dir.path().join("a"), "base\n").unwrap();
        std::fs::write(dir.path().join("b"), "base\n").unwrap();
        git(dir.path(), &["add", "."]);
        git(dir.path(), &["commit", "-qm", "base"]);
        std::fs::write(dir.path().join(".heads"), heads(dir.path())).unwrap();
        let plan = git_.plan(dir.path(), "af8717").unwrap();
        let worktree = git_.provision(dir.path(), &plan).unwrap();
        (dir, git_, worktree)
    }

    fn heads(dir: &Path) -> String {
        git(dir, &["for-each-ref", "refs/heads"])
    }

    #[test]
    fn af8717b_removal_saves_commits_edits_and_new_files_not_ignored_ones() {
        let (dir, git_, w) = fixture();
        let before = git(dir.path(), &["rev-parse", "HEAD"]);
        for n in ["one", "two"] {
            std::fs::write(w.path.join(n), n).unwrap();
            git(&w.path, &["add", n]);
            git(&w.path, &["commit", "-qm", n]);
        }
        std::fs::write(w.path.join("a"), "staged\n").unwrap();
        git(&w.path, &["add", "a"]);
        std::fs::write(w.path.join("b"), "unstaged\n").unwrap();
        std::fs::write(w.path.join("new"), "new\n").unwrap();
        std::fs::create_dir(w.path.join("target")).unwrap();
        std::fs::write(w.path.join("target/big"), "x").unwrap();
        assert!(git_.save_work(dir.path(), &w).unwrap());
        let saved = saved_ref("af8717");
        assert_eq!(
            git(
                dir.path(),
                &["rev-list", "--count", &format!("{before}..{saved}")]
            ),
            "3"
        );
        let files = git(dir.path(), &["ls-tree", "-r", "--name-only", &saved]);
        assert!(
            files.lines().any(|f| f == "new") && !files.contains("target/"),
            "{files}"
        );
        assert_eq!(git(dir.path(), &["show", &format!("{saved}:a")]), "staged");
        assert_eq!(
            git(dir.path(), &["show", &format!("{saved}:b")]),
            "unstaged"
        );
        assert_eq!(git(&w.path, &["status", "--porcelain"]).lines().count(), 3);
    }

    #[test]
    fn af8717c_restore_returns_the_same_files_after_the_delete() {
        let (dir, git_, w) = fixture();
        std::fs::write(w.path.join("one"), "one").unwrap();
        git(&w.path, &["add", "one"]);
        git(&w.path, &["commit", "-qm", "one"]);
        std::fs::write(w.path.join("a"), "edit\n").unwrap();
        std::fs::write(w.path.join("new"), "new\n").unwrap();
        std::fs::remove_file(w.path.join("b")).unwrap();
        std::fs::create_dir(w.path.join("target")).unwrap();
        std::fs::write(w.path.join("target/big"), "x").unwrap();
        let log = git(&w.path, &["log", "--format=%H", "main..HEAD"]);
        let status = git(&w.path, &["status", "--porcelain"]);
        let main = git(dir.path(), &["rev-parse", "main"]);
        let aside = git_.remove_aside(dir.path(), &w, false).unwrap().unwrap();
        super::super::delete_aside(&aside).unwrap();
        assert!(git_.restore_saved(dir.path(), &w).unwrap());
        assert_eq!(git(&w.path, &["log", "--format=%H", "main..HEAD"]), log);
        assert_eq!(git(&w.path, &["status", "--porcelain"]), status);
        assert_eq!(std::fs::read_to_string(w.path.join("a")).unwrap(), "edit\n");
        assert_eq!(
            std::fs::read_to_string(w.path.join("new")).unwrap(),
            "new\n"
        );
        assert!(!w.path.join("target").exists());
        assert_eq!(git(dir.path(), &["rev-parse", "main"]), main);
    }

    #[test]
    fn af8717b_a_failed_save_deletes_nothing() {
        let (dir, git_, w) = fixture();
        std::fs::write(w.path.join("new"), "new\n").unwrap();
        let git_dir = git(&w.path, &["rev-parse", "--git-path", "objects"]);
        let objects = w.path.join(git_dir);
        let objects = if objects.exists() {
            objects
        } else {
            dir.path().join(".git/objects")
        };
        let mut perms = std::fs::metadata(&objects).unwrap().permissions();
        std::os::unix::fs::PermissionsExt::set_mode(&mut perms, 0o500);
        std::fs::set_permissions(&objects, perms.clone()).unwrap();
        let result = git_.remove_aside(dir.path(), &w, false);
        std::os::unix::fs::PermissionsExt::set_mode(&mut perms, 0o700);
        std::fs::set_permissions(&objects, perms).unwrap();
        if result.is_ok() {
            // Running as a user the mode does not bind (root): nothing to prove.
            return;
        }
        assert!(w.path.join("new").exists());
        assert!(heads(dir.path()).contains("roundup/agent-af8717"));
    }

    #[test]
    fn af8717b_the_branch_list_is_clean_after_removal() {
        let (dir, git_, w) = fixture();
        let heads_before = std::fs::read_to_string(dir.path().join(".heads")).unwrap();
        std::fs::write(w.path.join("new"), "new\n").unwrap();
        let aside = git_.remove_aside(dir.path(), &w, false).unwrap().unwrap();
        assert!(!w.path.exists());
        assert!(git(dir.path(), &["rev-parse", &saved_ref("af8717")]).len() >= 40);
        assert_eq!(git(dir.path(), &["branch", "--list", "roundup/*"]), "");
        assert_eq!(heads(dir.path()), heads_before);
        super::super::delete_aside(&aside).unwrap();
    }

    #[test]
    fn af8717e_an_ended_agent_on_its_base_loses_its_folder() {
        let (dir, git_, w) = fixture();
        let aside = git_.release_ended(dir.path(), &w).unwrap().unwrap();
        super::super::delete_aside(&aside).unwrap();
        assert!(!w.path.exists());
        assert_eq!(git(dir.path(), &["branch", "--list", "roundup/*"]), "");
        assert_eq!(
            git(dir.path(), &["for-each-ref", "refs/roundup/saved"]),
            "",
            "nothing is saved"
        );
    }

    #[test]
    fn af8717e_resume_makes_the_folder_again_from_saved_work() {
        let (dir, git_, w) = fixture();
        std::fs::write(w.path.join("new"), "new\n").unwrap();
        let aside = git_.release_ended(dir.path(), &w).unwrap().unwrap();
        super::super::delete_aside(&aside).unwrap();
        git_.make_again(dir.path(), &w).unwrap();
        assert_eq!(
            std::fs::read_to_string(w.path.join("new")).unwrap(),
            "new\n"
        );
        git_.verify_resumable(dir.path(), &w).unwrap();
    }

    #[test]
    fn af8717e_resume_without_saved_work_makes_a_fresh_folder() {
        let (dir, git_, w) = fixture();
        let aside = git_.release_ended(dir.path(), &w).unwrap().unwrap();
        super::super::delete_aside(&aside).unwrap();
        git_.make_again(dir.path(), &w).unwrap();
        assert_eq!(git(&w.path, &["status", "--porcelain"]), "");
        git_.verify_resumable(dir.path(), &w).unwrap();
    }

    fn ref_exists(dir: &Path, reference: &str) -> bool {
        !git(dir, &["for-each-ref", reference]).is_empty()
    }

    #[test]
    fn af8798_resume_deletes_the_saved_refs() {
        let (dir, git_, w) = fixture();
        std::fs::write(w.path.join("a"), "staged\n").unwrap();
        git(&w.path, &["add", "a"]);
        let aside = git_.release_ended(dir.path(), &w).unwrap().unwrap();
        super::super::delete_aside(&aside).unwrap();
        assert!(ref_exists(dir.path(), &saved_ref("af8717")));
        assert!(ref_exists(dir.path(), &staged_ref("af8717")));
        git_.make_again(dir.path(), &w).unwrap();
        assert_eq!(git(&w.path, &["status", "--porcelain"]), "M  a");
        assert!(!ref_exists(dir.path(), &saved_ref("af8717")));
        assert!(!ref_exists(dir.path(), &staged_ref("af8717")));
    }

    #[test]
    fn af8798_a_second_resume_makes_a_fresh_folder() {
        let (dir, git_, w) = fixture();
        std::fs::write(w.path.join("new"), "new\n").unwrap();
        let aside = git_.release_ended(dir.path(), &w).unwrap().unwrap();
        super::super::delete_aside(&aside).unwrap();
        git_.make_again(dir.path(), &w).unwrap();
        git(&w.path, &["add", "new"]);
        git(&w.path, &["commit", "-qm", "new"]);
        git(dir.path(), &["merge", "-q", "--ff-only", &w.branch]);
        let aside = git_.release_ended(dir.path(), &w).unwrap().unwrap();
        super::super::delete_aside(&aside).unwrap();
        git_.make_again(dir.path(), &w).unwrap();
        assert_eq!(git(&w.path, &["status", "--porcelain"]), "");
        assert_eq!(
            git(&w.path, &["rev-parse", "HEAD"]),
            git(dir.path(), &["rev-parse", "main"])
        );
    }

    #[test]
    fn af8798_an_empty_save_deletes_stale_refs() {
        let (dir, git_, w) = fixture();
        let head = git(dir.path(), &["rev-parse", "HEAD"]);
        for reference in [saved_ref("af8717"), staged_ref("af8717")] {
            git(dir.path(), &["update-ref", &reference, &head]);
        }
        assert!(!git_.save_work(dir.path(), &w).unwrap());
        assert!(!ref_exists(dir.path(), &saved_ref("af8717")));
        assert!(!ref_exists(dir.path(), &staged_ref("af8717")));
    }
}
