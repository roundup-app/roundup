//! IA8643f: refusing an unlanded Worktree's removal names the `worktree` field and its values.
//! IA8643d, IA8643e: `rail.remove` answers before the stop and the delete.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]
#[path = "support/child_run.rs"]
mod child_run;
#[allow(dead_code)]
#[path = "support/door_terminals.rs"]
mod door_terminals;
#[path = "support/rupd_harness.rs"]
mod rupd_harness;

use child_run::Run;
use rpc::Client;
use serde_json::{Value, json};
use std::path::Path;
use std::time::{Duration, Instant};

fn git(dir: &Path, args: &[&str]) {
    let ok = std::process::Command::new("git")
        .current_dir(dir)
        .args(args)
        .status()
        .unwrap()
        .success();
    assert!(ok, "git {args:?}");
}

fn repository(dir: &Path) {
    git(dir, &["init", "-q", "-b", "main"]);
    git(dir, &["add", "-A"]);
    git(
        dir,
        &[
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@t",
            "commit",
            "-q",
            "-m",
            "seed",
        ],
    );
}

#[tokio::test]
async fn ia8643f_the_refusal_names_the_field_and_its_values() {
    let run = Run::start_with(repository).await;
    run.user
        .request("project.setWorktrees", json!({"on": true, "check": null}))
        .await
        .unwrap();
    let door = run
        .user
        .request(
            "rail.createWorkstream",
            json!({"name":"team","parent":null}),
        )
        .await
        .unwrap();
    let caller = Client::connect(&run.daemon.socket).await.unwrap();
    caller
        .request(
            "daemon.identify",
            json!({"actor":{"kind":"agent","id":door["id"]}}),
        )
        .await
        .unwrap();
    let node = caller
        .request(
            "agent.spawn",
            json!({"name":"builder","cwd":run.dir.path(),"role":"job"}),
        )
        .await
        .unwrap();
    let id = node["id"].as_str().unwrap();
    std::fs::write(
        Path::new(node["worktree"]["path"].as_str().unwrap()).join("loose.txt"),
        "x",
    )
    .unwrap();

    let refusal = run
        .user
        .request("rail.remove", json!({"id": id}))
        .await
        .unwrap_err();

    assert!(
        refusal
            .message
            .contains("\"worktree\": \"discard\" or \"keep\""),
        "{}",
        refusal.message
    );
}

async fn agents(run: &Run, count: usize) -> Vec<Value> {
    run.user
        .request("project.setWorktrees", json!({"on": true, "check": null}))
        .await
        .unwrap();
    let door = run
        .user
        .request(
            "rail.createWorkstream",
            json!({"name":"team","parent":null}),
        )
        .await
        .unwrap();
    let caller = Client::connect(&run.daemon.socket).await.unwrap();
    caller
        .request(
            "daemon.identify",
            json!({"actor":{"kind":"agent","id":door["id"]}}),
        )
        .await
        .unwrap();
    let mut nodes = Vec::new();
    for n in 0..count {
        nodes.push(
            caller
                .request(
                    "agent.spawn",
                    json!({"name":format!("builder{n}"),"cwd":run.dir.path(),"role":"job"}),
                )
                .await
                .unwrap(),
        );
    }
    nodes
}

fn large(node: &Value) -> std::path::PathBuf {
    let target = Path::new(node["worktree"]["path"].as_str().unwrap()).join("target");
    std::fs::create_dir_all(&target).unwrap();
    for n in 0..15 {
        std::fs::File::create(target.join(format!("blob{n}")))
            .unwrap()
            .set_len(100 << 20)
            .unwrap();
    }
    target
}

async fn rail_ids(run: &Run) -> Vec<String> {
    run.user
        .request("rail.tree", json!({}))
        .await
        .unwrap()
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n["id"].as_str().unwrap().to_owned())
        .collect()
}

async fn wait_gone(paths: &[std::path::PathBuf], within: Duration) {
    let started = Instant::now();
    let mut tick = tokio::time::interval(Duration::from_millis(50));
    while paths.iter().any(|p| p.exists()) {
        assert!(started.elapsed() < within, "{paths:?} still there");
        tick.tick().await;
    }
}

/// Rewrite the harness's fake `claude` so each program records its pid in `pids` and, at the
/// first exit key, waits `linger` seconds before it ends; `None` ignores its exit keys.
fn slow_to_stop(dir: &Path, pids: &Path, linger: Option<u32>) {
    let fake = dir.join("claude");
    let source = std::fs::read_to_string(&fake).unwrap();
    let source = source.replace(
        "tty.setraw(0)\n",
        &format!(
            "tty.setraw(0)\nopen({:?}, 'a').write(str(os.getpid()) + '\\n')\n",
            pids.to_str().unwrap()
        ),
    );
    let exit_key = match linger {
        Some(secs) => format!("(time.sleep({secs}), os._exit(0))"),
        None => "None".to_owned(),
    };
    let patched = source.replace(
        "if data == b'\\x03': os._exit(0)",
        &format!("if data == b'\\x03': {exit_key}"),
    );
    assert_ne!(patched, source, "the fake's exit key line moved");
    std::fs::write(&fake, patched).unwrap();
}

fn alive(pid: &str) -> bool {
    std::process::Command::new("kill")
        .args(["-0", pid])
        .stderr(std::process::Stdio::null())
        .status()
        .unwrap()
        .success()
}

#[tokio::test]
async fn ia8643d_removal_answers_before_the_stop_and_the_delete() {
    let pids = tempfile::NamedTempFile::new().unwrap();
    let run = Run::start_with(|dir| {
        repository(dir);
        std::fs::write(dir.join(".git/info/exclude"), "target\n").unwrap();
        slow_to_stop(dir, pids.path(), None);
    })
    .await;
    let node = agents(&run, 1).await.remove(0);
    let id = node["id"].as_str().unwrap();
    let worktree = Path::new(node["worktree"]["path"].as_str().unwrap()).to_owned();
    large(&node);
    wait_started(pids.path(), 2).await;

    let asked = Instant::now();
    run.user
        .request(
            "rail.remove",
            json!({"id": id, "operation": "ia8643d-1", "worktree": "discard"}),
        )
        .await
        .unwrap();
    assert!(asked.elapsed() < Duration::from_millis(500));
    assert!(!rail_ids(&run).await.contains(&id.to_owned()));
    let last = std::fs::read_to_string(pids.path()).unwrap();
    let removed = last.lines().last().unwrap().to_owned();
    assert!(alive(&removed), "the stop runs after the reply");
    wait_programs_gone_of(&removed, Duration::from_secs(7)).await;
    wait_gone(&[worktree], Duration::from_secs(10)).await;
}

async fn wait_started(pids: &Path, count: usize) {
    let started = Instant::now();
    let mut tick = tokio::time::interval(Duration::from_millis(50));
    while std::fs::read_to_string(pids)
        .unwrap_or_default()
        .lines()
        .count()
        < count
    {
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "programs not started"
        );
        tick.tick().await;
    }
}

async fn wait_programs_gone_of(pid: &str, within: Duration) {
    let started = Instant::now();
    let mut tick = tokio::time::interval(Duration::from_millis(50));
    while alive(pid) {
        assert!(started.elapsed() < within, "{pid} still running");
        tick.tick().await;
    }
}

#[tokio::test]
async fn ia8643e_a_selection_stops_its_agents_together() {
    let pids = tempfile::NamedTempFile::new().unwrap();
    let run = Run::start_with(|dir| {
        repository(dir);
        std::fs::write(dir.join(".git/info/exclude"), "target\n").unwrap();
        slow_to_stop(dir, pids.path(), Some(2));
    })
    .await;
    let nodes = agents(&run, 10).await;
    let ids: Vec<_> = nodes.iter().map(|n| n["id"].clone()).collect();
    let worktrees: Vec<_> = nodes
        .iter()
        .map(|n| {
            large(n);
            Path::new(n["worktree"]["path"].as_str().unwrap()).to_owned()
        })
        .collect();

    wait_started(pids.path(), 11).await;
    let asked = Instant::now();
    run.user
        .request(
            "rail.removeSelection",
            json!({"ids": ids, "operation": "ia8643e-1", "worktree": "discard"}),
        )
        .await
        .unwrap();
    assert!(asked.elapsed() < Duration::from_millis(500));
    assert!(
        rail_ids(&run)
            .await
            .iter()
            .all(|id| !ids.contains(&json!(id)))
    );
    let text = std::fs::read_to_string(pids.path()).unwrap();
    let removed: Vec<_> = text.lines().skip(1).collect();
    assert_eq!(removed.len(), 10);
    let stops = Instant::now();
    for pid in &removed {
        wait_programs_gone_of(pid, Duration::from_secs(4)).await;
    }
    assert!(
        stops.elapsed() < Duration::from_secs(4),
        "the stops overlap"
    );
    wait_gone(&worktrees, Duration::from_secs(10)).await;
}
