//! CC2: a Builder on Sonnet whose PR's checks fail restarts on Opus with the same Effort, once,
//! through a real Daemon, a fake `claude`, `wt` and `gh`.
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

use child_run::{BOUND, Run};
use rpc::Client;
use serde_json::{Value, json};
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

fn script(path: &Path, body: &str) {
    std::fs::write(path, body).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

fn git(dir: &Path, args: &[&str]) {
    let ok = std::process::Command::new("git")
        .current_dir(dir)
        .args(args)
        .status()
        .unwrap()
        .success();
    assert!(ok, "git {args:?}");
}

/// The Project is a git repository, and fake `wt` and `gh` on `PATH` report a failed required check.
fn forge(dir: &Path) {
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
    let bin = dir.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    script(
        &bin.join("wt"),
        r#"#!/bin/sh
d=$(dirname "$0")
case " $* " in *" --full "*) full=true ;; *) full=false ;; esac
rows=""
for path in $(git worktree list --porcelain | sed -n 's|^worktree \(.*/worktrees/.*\)|\1|p'); do
  rows="$rows{\"branch\":\"roundup/$(basename "$path")\",\"worktree\":{\"path\":\"$path\"},\"checks\":{\"status\":\"failed\",\"source\":\"pr\",\"stale\":false},\"pr\":{\"number\":23}},"
done
echo "{\"schema\":2,\"repo\":{},\"collected\":{\"ci\":$full,\"summary\":false},\"items\":[${rows%,}]}"
"#,
    );
    script(
        &bin.join("gh"),
        r#"#!/bin/sh
d=$(dirname "$0")
case "$1 $2" in
"pr view") echo "{\"number\":23,\"headRefOid\":\"$(git rev-parse HEAD)\",\"url\":\"https://github.com/acme/widgets/pull/23\"}" ;;
"pr checks") cat "$d/checks.json"; exit 1 ;;
esac
"#,
    );
    std::fs::write(
        bin.join("checks.json"),
        r#"[{"name":"check","bucket":"fail"},{"name":"rules","bucket":"pass"}]"#,
    )
    .unwrap();
}

async fn tree(run: &Run) -> Vec<Value> {
    run.user
        .request("rail.tree", ())
        .await
        .unwrap()
        .as_array()
        .unwrap()
        .clone()
}

async fn model_of(run: &Run, id: &str) -> Option<String> {
    tree(run)
        .await
        .iter()
        .find(|node| node["id"] == id)
        .and_then(|node| node["model"].as_str().map(str::to_owned))
}

/// The launches the fake `claude` recorded in the Builder's Worktree.
fn launches(worktree: &Path, id: &str) -> Vec<Value> {
    let all: Vec<Value> = std::fs::read_to_string(worktree.join(format!("launches-{id}.jsonl")))
        .unwrap_or_default()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    all
}

fn model_flag(launch: &Value) -> Option<String> {
    let argv = launch["argv"].as_array().unwrap();
    let at = argv.iter().position(|arg| arg == "--model")?;
    argv[at + 1].as_str().map(str::to_owned)
}

#[tokio::test]
async fn cc2_a_failed_check_moves_a_builder_to_opus_once() {
    let run = Run::start_with(forge).await;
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
    let id = node["id"].as_str().unwrap().to_owned();
    tokio::time::timeout(BOUND, async {
        while model_of(&run, &id).await.as_deref() != Some("opus") {
            run.user
                .request("agent.worktreeState", json!({"id":id}))
                .await
                .unwrap();
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
    })
    .await
    .expect("the Builder moves to Opus");
    for _ in 0..5 {
        run.user
            .request("agent.worktreeState", json!({"id":id}))
            .await
            .unwrap();
    }
    let started = launches(Path::new(node["worktree"]["path"].as_str().unwrap()), &id);
    let models: Vec<_> = started.iter().map(model_flag).collect();
    assert_eq!(
        models,
        [Some("sonnet".to_owned()), Some("opus".to_owned())],
        "one restart, on Opus"
    );
    for launch in &started {
        let argv = launch["argv"].as_array().unwrap();
        let at = argv.iter().position(|arg| arg == "--effort").unwrap();
        assert_eq!(argv[at + 1], "medium");
    }
    assert_eq!(model_of(&run, &id).await.as_deref(), Some("opus"));
}
