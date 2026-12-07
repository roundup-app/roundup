//! G2c: a new Worktree never starts on code older than the remote's (`scenarios/worktrees.md`),
//! against a bare origin that a second clone pushes to.

use std::path::{Path, PathBuf};

use agents::worktree::Git;

use crate::u7853a_group_read::git;

fn commit(dir: &Path, name: &str) -> String {
    std::fs::write(dir.join(name), format!("{name}\n")).unwrap();
    git(dir, &["add", "-A"]);
    git(
        dir,
        &[
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@t",
            "-c",
            "commit.gpgsign=false",
            "commit",
            "-q",
            "-m",
            name,
        ],
    );
    git(dir, &["rev-parse", "HEAD"])
}

/// A Project on `main` tracking `origin/main`, and another clone that pushes to the origin.
struct Remote {
    _root: tempfile::TempDir,
    project: PathBuf,
    other: PathBuf,
}

impl Remote {
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        let origin = root.path().join("origin");
        let project = root.path().join("project");
        let other = root.path().join("other");
        std::fs::create_dir_all(&origin).unwrap();
        git(&origin, &["init", "-q", "--bare", "-b", "main"]);
        std::fs::create_dir_all(&project).unwrap();
        git(&project, &["init", "-q", "-b", "main"]);
        commit(&project, "seed.txt");
        let url = origin.display().to_string();
        git(&project, &["remote", "add", "origin", &url]);
        git(&project, &["push", "-q", "-u", "origin", "main"]);
        git(root.path(), &["clone", "-q", &url, "other"]);
        Self {
            _root: root,
            project,
            other,
        }
    }

    /// A commit on `branch` pushed by the other clone; the Project has not fetched it.
    fn push_elsewhere(&self, branch: &str, name: &str) -> String {
        git(
            &self.other,
            &["checkout", "-q", "-B", branch, "origin/main"],
        );
        let id = commit(&self.other, name);
        git(&self.other, &["push", "-q", "origin", branch]);
        id
    }

    /// The Project's branches, `HEAD` and files, which a plan never changes.
    fn checkout(&self) -> String {
        [
            git(&self.project, &["for-each-ref", "refs/heads"]),
            git(&self.project, &["rev-parse", "HEAD"]),
            git(&self.project, &["status", "--porcelain"]),
        ]
        .join("\n--\n")
    }
}

#[test]
fn g2c_a_checkout_behind_its_upstream_starts_the_worktree_at_the_upstream() {
    let remote = Remote::new();
    let pushed = remote.push_elsewhere("main", "late.txt");
    let before = remote.checkout();
    let plan = Git::from_env().plan(&remote.project, "g2c").unwrap();
    assert_eq!(plan.commit, pushed, "the upstream's tip, fetched");
    assert_eq!(plan.worktree.base, "main");
    assert_eq!(
        remote.checkout(),
        before,
        "the Project's checkout is untouched"
    );
}

#[test]
fn g2c_a_named_branch_origin_holds_starts_at_origins_tip() {
    let remote = Remote::new();
    let pushed = remote.push_elsewhere("hand/work", "claim.txt");
    let plan = Git::from_env()
        .plan_on(&remote.project, "g2c", Some("hand/work"))
        .unwrap();
    assert_eq!(plan.commit, pushed);
}

#[test]
fn g2c_local_commits_the_remote_lacks_keep_head() {
    let remote = Remote::new();
    remote.push_elsewhere("main", "late.txt");
    let local = commit(&remote.project, "local.txt");
    let plan = Git::from_env().plan(&remote.project, "g2c").unwrap();
    assert_eq!(
        plan.commit, local,
        "a diverged checkout keeps its own commits"
    );
}
