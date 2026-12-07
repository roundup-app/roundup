//! AMG1: the environment marks a process as an Agent's, whatever its parent or session.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]
#![allow(clippy::disallowed_methods)] // the test names its own child's environment

use agents::guard::{Live, Source};
use std::collections::HashSet;
use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};

#[test]
fn amg1_a_child_in_its_own_session_is_marked_by_its_environment() {
    let mut shell = Command::new("sh")
        .args([
            "-c",
            "setsid sleep 30 >/dev/null 2>&1 </dev/null & echo $!; wait",
        ])
        .env("ROUNDUP_AGENT", "amg1-agent")
        .env("RUPD_SOCKET", "/amg1/own.sock")
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let root = shell.id();
    let mut line = String::new();
    BufReader::new(shell.stdout.take().unwrap())
        .read_line(&mut line)
        .unwrap();
    let mut live = Live::new("/amg1/own.sock", None, move || HashSet::from([root]));
    let found = live.sample().readings;
    for r in &found {
        live.end(r.pid);
    }
    let _ = shell.kill();
    let _ = shell.wait();
    assert!(found.iter().any(|r| r.pid != root), "the child is read");
    assert!(
        found
            .iter()
            .all(|r| r.agent.as_deref() == Some("amg1-agent"))
    );
}
