//! AF8717b: the work of an Agent's folder, kept as a ref outside `refs/heads/` before the folder goes.

use std::path::Path;
use std::process::{Command, Stdio};

use rpc::RpcError;

use super::{Git, Worktree, failed};

/// The ref holding an Agent's saved work.
pub fn saved_ref(id: &str) -> String {
    format!("refs/roundup/saved/{id}")
}

impl Git {
    /// Save every commit the Base lacks and the staged, unstaged and new files git does not
    /// ignore, as one commit on top of them. Ignored files are not saved. The folder's own index
    /// and files stay as they are. An Agent whose work is all on its Base saves no ref.
    pub fn save_work(&self, project: &Path, worktree: &Worktree) -> Result<bool, RpcError> {
        if worktree.adopted || !self.exists(&worktree.path) {
            return Ok(false);
        }
        let (dirty, ahead) = self.unlanded(project, worktree)?;
        if dirty == 0 && ahead == 0 {
            return Ok(false);
        }
        let id = worktree
            .branch
            .strip_prefix("roundup/agent-")
            .unwrap_or(&worktree.branch);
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
        self.run(project, &["update-ref", &saved_ref(id), &commit])
            .map_err(failed)?;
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
}
