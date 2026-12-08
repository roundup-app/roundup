//! G2d: a new Agent's Claude Code starts within 300 ms of `agent.spawn` (`scenarios/worktrees.md`).
//! The real Daemon, the fake `claude` and a Project that is a clone with a remote `origin`.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]
#![allow(dead_code)]

#[path = "e2e/daemon.rs"]
mod daemon;

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use daemon::start_in;
use serde_json::json;

/// What G2d allows between the call and Claude Code's start.
const BUDGET: Duration = Duration::from_millis(300);
/// How many files the Project holds: enough that a checkout is not instant.
const FILES: usize = 3000;

fn git(dir: &Path, args: &[&str]) -> String {
    let output = Command::new("git")
        .current_dir(dir)
        .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
        .args(args)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}

/// A clone of a bare `origin` that holds `FILES` files, and the folder that owns both.
fn project_with_remote() -> (tempfile::TempDir, tempfile::TempDir, PathBuf) {
    let origin = tempfile::tempdir().unwrap();
    let seed = origin.path().join("seed");
    std::fs::create_dir(&seed).unwrap();
    git(&seed, &["init", "-q", "-b", "main"]);
    for n in 0..FILES {
        let dir = seed.join(format!("d{}", n % 50));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(format!("f{n}.txt")), format!("{n}\n")).unwrap();
    }
    git(&seed, &["add", "-A"]);
    git(&seed, &["commit", "-q", "-m", "first"]);
    git(
        origin.path(),
        &["clone", "-q", "--bare", "seed", "origin.git"],
    );
    let project = tempfile::tempdir().unwrap();
    git(
        project.path(),
        &[
            "clone",
            "-q",
            &origin.path().join("origin.git").to_string_lossy(),
            ".",
        ],
    );
    let bare = origin.path().join("origin.git");
    (origin, project, bare)
}

fn since(began: u128, at: u128) -> Duration {
    Duration::from_micros(u64::try_from(at.saturating_sub(began)).unwrap())
}

fn now_us() -> u128 {
    u128::try_from(time::OffsetDateTime::now_utc().unix_timestamp_nanos() / 1000).unwrap()
}

/// The fake `claude`'s start times, one per launch, in microseconds since the epoch.
fn exec_times(log: &Path) -> Vec<u128> {
    std::fs::read_to_string(log)
        .unwrap_or_default()
        .lines()
        .map(|line| {
            let record: serde_json::Value = serde_json::from_str(line).unwrap();
            u128::from(record["at_us"].as_u64().unwrap())
        })
        .collect()
}

/// The Daemon's spawn trace, from its log: for each Agent, each stage's time after `received`.
fn stage_report(data: &Path) -> String {
    let log = daemon::daemon_log(data);
    let mut agents: Vec<(String, Vec<(String, u128)>)> = Vec::new();
    for line in log.lines().filter(|line| line.contains("spawn_trace")) {
        let field = |name: &str| {
            line.split_whitespace()
                .find_map(|word| word.strip_prefix(name))
        };
        let (Some(agent), Some(stage), Some(stamp)) = (
            field("agent="),
            field("stage="),
            line.split_whitespace().next(),
        ) else {
            continue;
        };
        let stamp =
            time::OffsetDateTime::parse(stamp, &time::format_description::well_known::Rfc3339)
                .unwrap();
        let at = u128::try_from(stamp.unix_timestamp_nanos() / 1000).unwrap();
        match agents.iter_mut().find(|(id, _)| id == agent) {
            Some((_, stages)) => stages.push((stage.to_owned(), at)),
            None => agents.push((agent.to_owned(), vec![(stage.to_owned(), at)])),
        }
    }
    let mut out = String::new();
    for (agent, stages) in agents {
        let start = stages[0].1;
        out += &format!("g2d trace agent {agent}:");
        for (stage, at) in stages {
            out += &format!(" {stage}=+{}ms", (at - start) / 1000);
        }
        out.push('\n');
    }
    out
}

async fn wait_for<T>(what: &str, mut ready: impl FnMut() -> Option<T>) -> T {
    daemon::poll_until(what, async || ready()).await
}

fn ready_spares(data: &Path) -> usize {
    let Ok(projects) = std::fs::read_dir(data.join("worktrees")) else {
        return 0;
    };
    projects
        .flatten()
        .flat_map(|dir| {
            std::fs::read_dir(dir.path())
                .into_iter()
                .flatten()
                .flatten()
        })
        .filter(|entry| entry.path().extension().is_some_and(|ext| ext == "ready"))
        .count()
}

#[tokio::test]
async fn g2d_claude_starts_within_300_ms_of_spawn_with_a_spare_free() {
    let (_origin, dir, _bare) = project_with_remote();
    let data = tempfile::tempdir().unwrap();
    let log = data.path().join("launch.jsonl");
    let config = data.path().join("claude-config");
    let env = [
        ("CLAUDE_CONFIG_DIR", config.to_str().unwrap()),
        ("GIT_CONFIG_GLOBAL", "/dev/null"),
        ("GIT_CONFIG_NOSYSTEM", "1"),
        ("FAKE_CLAUDE_LAUNCH_LOG", log.to_str().unwrap()),
    ];
    let data_path = data.path().to_owned();
    let project = start_in(dir, data, &env);
    let client = project.client().await;
    client
        .request("project.setWorktrees", json!({"on": true, "check": "true"}))
        .await
        .unwrap();
    wait_for("a Spare Worktree ready", || {
        (ready_spares(&data_path) >= 1).then_some(())
    })
    .await;

    // The first Agent starts the test's terminal host, which the product's Daemon already has
    // running when it opens; it is timed but not judged.
    let began = now_us();
    project.spawn_agent(&client).await;
    let cold = wait_for("the first Claude Code start", || {
        exec_times(&log).first().copied()
    })
    .await;
    eprintln!(
        "g2d: first spawn after the Daemon started, exec after {:?}",
        since(began, cold)
    );
    wait_for("the pool to refill", || {
        (ready_spares(&data_path) >= 1).then_some(())
    })
    .await;

    let began = now_us();
    project.spawn_agent(&client).await;
    let warm = wait_for("the second Claude Code start", || {
        exec_times(&log).get(1).copied()
    })
    .await;
    let took = since(began, warm);
    eprintln!("g2d: spawn with a Spare free, exec after {took:?}");

    // A spawn right after that one meets no ready Spare unless the pool already refilled.
    let began = now_us();
    project.spawn_agent(&client).await;
    let next = wait_for("the third Claude Code start", || {
        exec_times(&log).get(2).copied()
    })
    .await;
    eprintln!(
        "g2d: spawn right after it, exec after {:?}",
        since(began, next)
    );

    let report = stage_report(&data_path);
    eprintln!("{report}");
    let second = report
        .lines()
        .nth(1)
        .expect("a trace line for the second Agent");
    let order = [
        "received",
        "worktree_ready",
        "launch_built",
        "worktree_retained",
        "claude_exec",
        "terminal_started",
    ];
    let at: Vec<_> = order
        .iter()
        .map(|stage| second.find(&format!(" {stage}=+")))
        .collect();
    assert!(
        at.iter().all(Option::is_some) && at.is_sorted(),
        "stages out of order or missing: {second}"
    );
    assert!(
        took < BUDGET,
        "spawn to exec took {took:?}, over {BUDGET:?}"
    );
}
