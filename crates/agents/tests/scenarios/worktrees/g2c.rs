//! G2c a new Worktree starts from the newest code (`scenarios/worktrees.md`).

use std::time::{Duration, Instant};

use crate::common::init_repo;

use super::*;

struct Remote {
    _dir: tempfile::TempDir,
    root: PathBuf,
    project: PathBuf,
}

impl Remote {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        let seed = root.join("seed");
        std::fs::create_dir(&seed).unwrap();
        init_repo(&seed);
        git_output(&root, &["clone", "-q", "--bare", "seed", "origin.git"]);
        git_output(&root, &["clone", "-q", "origin.git", "project"]);
        let project = root.join("project");
        git_output(&project, &["config", "user.email", "roundup@example.com"]);
        git_output(&project, &["config", "user.name", "roundup"]);
        Self {
            _dir: dir,
            root,
            project,
        }
    }

    /// A commit on `branch` in the remote, pushed from another clone.
    fn push_commit(&self, branch: &str) -> String {
        let other = self.root.join("other");
        if !other.exists() {
            git_output(&self.root, &["clone", "-q", "origin.git", "other"]);
            git_output(&other, &["config", "user.email", "roundup@example.com"]);
            git_output(&other, &["config", "user.name", "roundup"]);
        }
        git_output(&other, &["fetch", "-q", "origin"]);
        let exists = git_output(
            &other,
            &["branch", "-r", "--list", &format!("origin/{branch}")],
        );
        if exists.trim().is_empty() {
            git_output(&other, &["checkout", "-q", "-b", branch, "origin/main"]);
        } else {
            git_output(
                &other,
                &["checkout", "-q", "-B", branch, &format!("origin/{branch}")],
            );
        }
        git_output(
            &other,
            &["commit", "-q", "--allow-empty", "-m", "remote work"],
        );
        git_output(&other, &["push", "-q", "origin", branch]);
        git_output(&other, &["rev-parse", "HEAD"]).trim().to_owned()
    }

    fn head(&self) -> String {
        git_output(&self.project, &["rev-parse", "HEAD"])
            .trim()
            .to_owned()
    }

    /// The fetch that runs off the spawn path (G2d).
    fn refresh(&self) {
        Git::with_path(std::env::var("PATH").unwrap())
            .refresh(&self.project, "main")
            .unwrap();
    }

    fn plan(&self, branch: Option<&str>) -> String {
        Git::with_path(std::env::var("PATH").unwrap())
            .plan_on(&self.project, "1", branch)
            .unwrap()
            .commit
    }
}

#[test]
fn g2c_an_existing_branch_starts_at_its_own_tip() {
    let r = Remote::new();
    git_output(&r.project, &["branch", "topic"]);
    git_output(
        &r.project,
        &["commit", "-q", "--allow-empty", "-m", "local"],
    );
    git_output(&r.project, &["branch", "-f", "topic", "HEAD~1"]);
    let tip = git_output(&r.project, &["rev-parse", "topic"])
        .trim()
        .to_owned();
    r.push_commit("main");
    r.push_commit("topic");
    assert_eq!(r.plan(Some("topic")), tip);
}

#[test]
fn g2c_a_named_branch_on_origin_starts_at_origin_tip() {
    let r = Remote::new();
    let tip = r.push_commit("feature");
    assert_ne!(tip, r.head());
    r.refresh();
    assert_eq!(r.plan(Some("feature")), tip);
}

#[test]
fn g2c_a_checkout_behind_its_upstream_starts_at_the_upstream_tip() {
    let r = Remote::new();
    let tip = r.push_commit("main");
    r.refresh();
    assert_eq!(r.plan(None), tip);
    assert_eq!(r.plan(Some("fresh-name")), tip);
}

#[test]
fn g2c_a_checkout_ahead_of_its_upstream_starts_at_head() {
    let r = Remote::new();
    r.push_commit("main");
    git_output(&r.project, &["pull", "-q", "--ff-only"]);
    git_output(
        &r.project,
        &["commit", "-q", "--allow-empty", "-m", "local"],
    );
    assert_eq!(r.plan(None), r.head());
    git_output(&r.project, &["remote", "remove", "origin"]);
    assert_eq!(r.plan(None), r.head());
}

#[test]
fn g2c_an_unreachable_remote_leaves_the_last_fetched_refs_to_start_from() {
    let r = Remote::new();
    r.push_commit("main");
    git_output(&r.project, &["fetch", "-q"]);
    let fetched = git_output(&r.project, &["rev-parse", "origin/main"])
        .trim()
        .to_owned();
    r.push_commit("main");
    let tools = tempfile::tempdir().unwrap();
    let git = wrapped_git(
        tools.path(),
        "for arg in \"$@\"; do if [ \"$arg\" = fetch ]; then sleep 30; fi; done\nexec \"$REAL\" \"$@\"",
    )
    .with_network_limit(Duration::from_millis(300));
    let started = Instant::now();
    assert!(git.refresh(&r.project, "main").is_err());
    assert!(started.elapsed() < Duration::from_secs(5));
    assert_eq!(git.plan_on(&r.project, "1", None).unwrap().commit, fetched);
}

#[test]
fn g2d_planning_runs_no_network_git() {
    let r = Remote::new();
    r.push_commit("main");
    r.refresh();
    let tools = tempfile::tempdir().unwrap();
    let seen = tools.path().join("network-call");
    let git = wrapped_git(
        tools.path(),
        &format!(
            "for arg in \"$@\"; do case \"$arg\" in fetch|ls-remote|pull|push|clone) touch '{}';; esac; done\nexec \"$REAL\" \"$@\"",
            seen.display()
        ),
    );
    git.plan_on(&r.project, "1", Some("fresh-name")).unwrap();
    git.plan_on(&r.project, "2", None).unwrap();
    assert!(!seen.exists());
}

#[test]
fn g2c_the_project_checkout_is_left_untouched() {
    let r = Remote::new();
    r.push_commit("main");
    std::fs::write(r.project.join("scratch"), "x").unwrap();
    let before = (
        r.head(),
        git_output(&r.project, &["symbolic-ref", "HEAD"]),
        git_output(&r.project, &["status", "--porcelain=v2"]),
        git_output(&r.project, &["ls-files", "-s"]),
    );
    r.plan(None);
    let after = (
        r.head(),
        git_output(&r.project, &["symbolic-ref", "HEAD"]),
        git_output(&r.project, &["status", "--porcelain=v2"]),
        git_output(&r.project, &["ls-files", "-s"]),
    );
    assert_eq!(before, after);
}

#[tokio::test]
async fn g2d_turning_worktrees_on_fetches_the_remote_in_the_background() {
    let tools = tempfile::tempdir().unwrap();
    // The wrapper blocks writing to a pipe until the test reads it: a fetch is a read that returns.
    let seen = tools.path().join("fetches");
    assert!(
        std::process::Command::new("mkfifo")
            .arg(&seen)
            .status()
            .unwrap()
            .success()
    );
    let git = wrapped_git(
        tools.path(),
        &format!(
            "for arg in \"$@\"; do if [ \"$arg\" = fetch ]; then echo x > '{}'; fi; done\nexec \"$REAL\" \"$@\"",
            seen.display()
        ),
    );
    let f = Fixture::in_git_project("sleep 30", git);
    let bare = tools.path().join("origin.git");
    git_output(
        f.dir.path(),
        &["clone", "-q", "--bare", ".", &bare.to_string_lossy()],
    );
    git_output(
        f.dir.path(),
        &["remote", "add", "origin", &bare.to_string_lossy()],
    );
    git_output(f.dir.path(), &["fetch", "-q", "origin"]);

    set_worktrees(&f, true, None).await;

    let read = tokio::task::spawn_blocking(move || std::fs::read(seen));
    tokio::time::timeout(Duration::from_secs(10), read)
        .await
        .expect("turning worktrees on fetched nothing")
        .unwrap()
        .unwrap();
}
