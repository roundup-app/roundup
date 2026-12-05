//! HU83 Spare Worktrees a spawn takes (`scenarios/hum.md`), over a fake setup runner.

use std::sync::{Arc, Mutex};

use super::provisioning::spawn_on;
use agents::RunsSetup;

use super::*;

type Log = Arc<Mutex<Vec<(PathBuf, String)>>>;

/// Records each command with the folder it ran in; `install` leaves a file there, and the command
/// named in `fails` exits with its code.
struct Setup {
    log: Log,
    fails: Option<(&'static str, i32)>,
}

#[async_trait::async_trait]
impl RunsSetup for Setup {
    async fn run(&self, dir: &Path, command: &str) -> i32 {
        self.log
            .lock()
            .unwrap()
            .push((dir.to_owned(), command.to_owned()));
        if command == "install" {
            std::fs::write(dir.join("installed"), "").unwrap();
        }
        match self.fails {
            Some((failing, code)) if failing == command => code,
            _ => 0,
        }
    }
}

fn kept(spare_json: Option<&str>, fails: Option<(&'static str, i32)>) -> (Fixture, Log) {
    let f = Fixture::in_git_project("sleep 30", Git::from_env());
    if let Some(json) = spare_json {
        std::fs::write(f.dir.path().join(".roundup/spare.json"), json).unwrap();
    }
    let log = Log::default();
    let setup = Setup {
        log: log.clone(),
        fails,
    };
    let Fixture {
        dir,
        bus,
        events,
        agents,
        terminals,
    } = f;
    let agents = agents.with_spare_runner(setup);
    (
        Fixture {
            dir,
            bus,
            events,
            agents,
            terminals,
        },
        log,
    )
}

const TWO: &str = r#"{"count": 2, "prepare": ["install", "build"],
    "refresh": [{"run": "reinstall", "when": "lock.txt-changed"},
                {"run": "rebuild", "when": "other.txt-changed"}]}"#;

fn ready(f: &Fixture) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = std::fs::read_dir(f.dir.path().join(".roundup/spares"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "ready"))
        .collect();
    found.sort();
    found
}

async fn until_ready(f: &Fixture, count: usize) {
    for _ in 0..250 {
        if ready(f).len() == count {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    panic!("never {count} ready spares: {:?}", ready(f));
}

fn commit_file(f: &Fixture, name: &str, text: &str) {
    std::fs::write(f.dir.path().join(name), text).unwrap();
    git_output(f.dir.path(), &["add", name]);
    git_output(f.dir.path(), &["commit", "-qm", name]);
}

fn ran(log: &Log, command: &str) -> usize {
    log.lock()
        .unwrap()
        .iter()
        .filter(|(_, ran)| ran == command)
        .count()
}

#[tokio::test]
async fn hu83_no_spare_setting_keeps_none() {
    let (f, log) = kept(None, None);

    f.agents.keep_spares().await;
    let node = spawn_on(&f, "step-1").await;

    assert!(!f.dir.path().join(".roundup/spares").exists());
    assert!(log.lock().unwrap().is_empty());
    assert_eq!(node.worktree().unwrap().branch, "step-1");
}

#[tokio::test]
async fn hu83_opening_prepares_count_spares() {
    let (f, log) = kept(Some(TWO), None);

    f.agents.keep_spares().await;

    assert_eq!(ready(&f).len(), 2);
    let log = log.lock().unwrap();
    let commands: Vec<_> = log.iter().map(|(_, command)| command.as_str()).collect();
    assert_eq!(commands, ["install", "build", "install", "build"]);
    assert_ne!(log[0].0, log[2].0);
}

#[tokio::test]
async fn hu83_a_failed_prepare_is_not_ready_and_is_named() {
    let (f, _) = kept(Some(TWO), Some(("build", 3)));
    let before = git_output(f.dir.path(), &["worktree", "list"]);

    f.agents.keep_spares().await;

    assert!(ready(&f).is_empty());
    let line = f.agents.spare_failure().expect("a failure line");
    assert!(line.contains("build") && line.contains('3'), "{line}");
    assert_eq!(git_output(f.dir.path(), &["worktree", "list"]), before);
}

#[tokio::test]
async fn hu83_spawn_takes_a_ready_spare_and_checks_out_the_branch() {
    let (f, log) = kept(Some(TWO), None);
    f.agents.keep_spares().await;
    let before = log.lock().unwrap().len();

    let node = spawn_on(&f, "step-1").await;

    let worktree = node.worktree().expect("a Worktree");
    let path = PathBuf::from(&worktree.path);
    assert!(path.join("installed").is_file(), "the prepared one");
    assert_eq!(
        git_output(&path, &["symbolic-ref", "--short", "HEAD"]).trim(),
        "step-1"
    );
    assert!(
        log.lock().unwrap()[before..]
            .iter()
            .all(|(dir, _)| !dir.starts_with(&path)),
        "no prepare runs for the spawn"
    );
}

#[tokio::test]
async fn hu83_taking_a_spare_prepares_the_next() {
    let (f, log) = kept(Some(TWO), None);
    f.agents.keep_spares().await;

    spawn_on(&f, "step-1").await;

    until_ready(&f, 2).await;
    assert_eq!(ran(&log, "install"), 3);
}

#[tokio::test]
async fn hu83_spawn_with_no_ready_spare_falls_back_to_hu8() {
    let (f, log) = kept(Some(TWO), None);

    let node = spawn_on(&f, "step-1").await;

    let path = PathBuf::from(node.worktree().unwrap().path);
    assert!(path.is_dir());
    assert!(!path.join("installed").exists());
    assert_eq!(ran(&log, "install"), 0);
}

#[tokio::test]
async fn hu83_a_refused_branch_leaves_the_spare_idle() {
    let (f, _) = kept(Some(TWO), None);
    f.agents.keep_spares().await;
    let held = git_output(f.dir.path(), &["symbolic-ref", "--short", "HEAD"])
        .trim()
        .to_owned();
    let before = git_output(f.dir.path(), &["worktree", "list"]);
    let cwd = f.dir.path().to_string_lossy().into_owned();

    let err = f
        .call(
            "agent.spawn",
            json!({"cwd": cwd, "worktree": {"branch": held}}),
        )
        .await
        .unwrap_err();

    assert!(format!("{err:?}").contains(&held));
    assert_eq!(ready(&f).len(), 2);
    assert_eq!(git_output(f.dir.path(), &["worktree", "list"]), before);
}

#[tokio::test]
async fn hu83_a_changed_named_file_refreshes_idle_spares() {
    let (f, log) = kept(Some(TWO), None);
    f.agents.keep_spares().await;

    commit_file(&f, "lock.txt", "2");
    f.agents.keep_spares().await;
    f.agents.keep_spares().await;

    assert_eq!(ran(&log, "reinstall"), 2, "once per idle spare");
    assert_eq!(ran(&log, "rebuild"), 0);
}

#[tokio::test]
async fn hu83_a_taken_worktree_is_not_refreshed() {
    let (f, log) = kept(Some(TWO), None);
    f.agents.keep_spares().await;
    let node = spawn_on(&f, "step-1").await;
    let path = PathBuf::from(node.worktree().unwrap().path);
    until_ready(&f, 2).await;

    commit_file(&f, "lock.txt", "2");
    f.agents.keep_spares().await;

    let log = log.lock().unwrap();
    assert!(log.iter().any(|(_, command)| command == "reinstall"));
    assert!(
        log.iter()
            .filter(|(_, command)| command == "reinstall")
            .all(|(dir, _)| !dir.starts_with(&path))
    );
}
