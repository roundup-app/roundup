//! AMG8: stopping an Agent ends a process it left in its own process group and re-parented to
//! the init process, within 5 s, through a real Daemon; a live Agent's process and an unmarked one
//! keep running.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]
#![allow(clippy::disallowed_methods)] // a test starts its own `sh` and reads its own harness path
#[path = "support/rupd_harness.rs"]
mod rupd_harness;

use std::io::{BufRead, BufReader};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use rpc::Client;
use serde_json::json;

/// Starts `sleep 600` disowned from a new process group, so its parent exits and it is
/// re-parented; `agent` and `socket` mark it as `agent`'s, when given.
fn left(marks: Option<(&str, &Path)>) -> Left {
    let mut sh = std::process::Command::new("sh");
    sh.args(["-c", "sleep 600 >/dev/null 2>&1 </dev/null & echo $!"])
        .env_remove("ROUNDUP_AGENT")
        .env_remove("RUPD_SOCKET")
        .process_group(0);
    if let Some((agent, socket)) = marks {
        sh.env("ROUNDUP_AGENT", agent).env("RUPD_SOCKET", socket);
    }
    let out = sh.output().unwrap();
    assert!(out.status.success());
    Left(String::from_utf8_lossy(&out.stdout).trim().parse().unwrap())
}

/// A left `sleep`, killed at the end of the test whatever its outcome.
struct Left(u32);

impl Left {
    fn runs(&self) -> bool {
        std::process::Command::new("kill")
            .args(["-0", &self.0.to_string()])
            .status()
            .unwrap()
            .success()
    }
}

impl Drop for Left {
    fn drop(&mut self) {
        let _ = std::process::Command::new("kill")
            .args(["-9", &self.0.to_string()])
            .status();
    }
}

#[tokio::test]
async fn amg8_stopping_an_agent_ends_the_process_it_left() {
    let dir = tempfile::tempdir().unwrap();
    let bin = PathBuf::from(env!("CARGO_BIN_EXE_rupd"));
    let rup = bin.with_file_name("rup");
    assert!(rup.is_file(), "cargo build -p rup first");
    let mut daemon = rupd_harness::start(&bin, dir.path(), true, |cmd| {
        cmd.env("ROUNDUP_RUP_BIN", rup)
            .env(
                "ROUNDUP_CLAUDE_BIN",
                Path::new(env!("CARGO_MANIFEST_DIR")).join("../rup/tests/e2e/fake_claude.py"),
            )
            .env("CLAUDE_CONFIG_DIR", dir.path().join("config"))
            .env("FAKE_CLAUDE_LAUNCH_LOG", dir.path().join("launches"))
            .env("FAKE_CLAUDE_INPUT_LOG", dir.path().join("inputs"));
    });
    let (lines, logged) = std::sync::mpsc::channel();
    let stderr = daemon.stderr.take().unwrap();
    std::thread::spawn(move || {
        for line in BufReader::new(stderr).lines().map_while(Result::ok) {
            let _ = lines.send(line);
        }
    });
    let user = Client::connect(&daemon.socket).await.unwrap();
    let door = user
        .request("rail.createWorkstream", json!({"name": "work"}))
        .await
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_owned();
    user.request("rail.startDoor", json!({"id": door}))
        .await
        .unwrap();
    let caller = Client::connect(&daemon.socket).await.unwrap();
    caller
        .request(
            "daemon.identify",
            json!({"actor": {"kind": "agent", "id": door}}),
        )
        .await
        .unwrap();
    let agent = caller
        .request(
            "agent.spawn",
            json!({"cwd": dir.path(), "name": "worker", "scout": true, "role": "job",
                "order": {"kind": "work", "title": "Work", "ask": "Work", "done": "Done", "limits": []}}),
        )
        .await
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_owned();

    let orphan = left(Some((&agent, &daemon.socket)));
    let doors = left(Some((&door, &daemon.socket)));
    let unmarked = left(None);

    user.request("agent.stop", json!({"id": agent}))
        .await
        .unwrap();
    let stopped = Instant::now();
    while orphan.runs() && stopped.elapsed() < Duration::from_secs(5) {
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert!(
        !orphan.runs(),
        "the stopped Agent's left process ends within 5 s"
    );
    assert!(doors.runs(), "another, live Agent's process keeps running");
    assert!(unmarked.runs(), "an unmarked process keeps running");
    let line = format!("rupd: ended 1 processes left by Agent {agent}");
    let until = Instant::now() + Duration::from_secs(3);
    let seen = std::iter::from_fn(|| {
        logged
            .recv_timeout(until.saturating_duration_since(Instant::now()))
            .ok()
    })
    .any(|l| l == line);
    assert!(seen, "the Daemon logs {line:?}");
}
