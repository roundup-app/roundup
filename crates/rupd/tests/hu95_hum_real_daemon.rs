//! HU95: a real `rupd` runs the built hum. A Todo given to hum gets one kind question, one answer
//! starts that kind's first step, and the panel hum draws is one the Daemon accepts. Only `claude`
//! is a stand-in; no network or GitHub.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]
#[path = "support/rupd_harness.rs"]
mod rupd_harness;

use rpc::Client;
use serde_json::{Value, json};
use std::io::Read;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

const BOUND: Duration = Duration::from_secs(30);

/// Claude Code stand-in: it starts, begins a turn and keeps it open.
const FAKE: &str = r#"#!/usr/bin/env python3
import json, os, subprocess, sys, time, tty
if sys.argv[1:2] == ['--version']:
    print('2.1.300 (Claude Code)'); sys.exit(0)
if sys.argv[1:3] == ['plugin', 'list']:
    print('[]'); sys.exit(0)
if sys.argv[1:3] == ['plugin', 'test']:
    print('Q11 runtime hook closure: 1 pass'); sys.exit(0)
tty.setraw(0)
settings = json.load(open(sys.argv[sys.argv.index('--settings') + 1]))
def hook(event, fields):
    fields['hook_event_name'] = event
    for group in settings['hooks'][event]:
        for item in group['hooks']:
            subprocess.run(item['command'], shell=True, input=json.dumps(fields), text=True, check=True, stdout=subprocess.DEVNULL)
hook('SessionStart', {'session_id': '11111111-1111-4111-8111-111111111111', 'source': 'startup'})
hook('UserPromptSubmit', {'prompt': 'work'})
print('TURN', flush=True)
while True:
    time.sleep(1)
"#;

fn git(dir: &Path, args: &[&str]) {
    let done = Command::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@t"])
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(done.status.success(), "git {args:?}: {done:?}");
}

/// hum as the App bundles it: its manifest, its defaults and `esbuild`'s one file from its source.
fn write_bundle(bundle: &Path) {
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../extensions/hum");
    let dir = bundle.join("extensions/hum");
    std::fs::create_dir_all(dir.join("dist")).unwrap();
    std::fs::copy(
        source.join("rup-extension.json"),
        dir.join("rup-extension.json"),
    )
    .unwrap();
    std::fs::write(dir.join("package.json"), r#"{"type":"module"}"#).unwrap();
    copy_all(&source.join("defaults"), &dir.join("defaults"));
    let built = Command::new(source.join("node_modules/.bin/esbuild"))
        .args([
            "src/index.ts",
            "--bundle",
            "--platform=node",
            "--format=esm",
        ])
        .arg(format!("--outfile={}", dir.join("dist/index.js").display()))
        .current_dir(&source)
        .output()
        .unwrap();
    assert!(
        built.status.success(),
        "esbuild failed (run pnpm install): {built:?}"
    );
}

fn copy_all(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_all(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).unwrap();
        }
    }
}

struct Fx {
    daemon: rupd_harness::Rupd,
    secret: String,
    home: PathBuf,
    _root: tempfile::TempDir,
}

impl Fx {
    fn start() -> Self {
        let root = tempfile::tempdir().unwrap();
        let base = root.path().canonicalize().unwrap();
        let project = base.join("project");
        let home = base.join("home");
        std::fs::create_dir_all(&project).unwrap();
        std::fs::create_dir_all(home.join(".roundup/extensions")).unwrap();
        git(&project, &["init", "-q", "-b", "main"]);
        std::fs::write(project.join("README.md"), "x").unwrap();
        git(&project, &["add", "."]);
        git(&project, &["commit", "-q", "-m", "first"]);
        write_bundle(&base.join("bundle"));
        let claude = base.join("claude");
        std::fs::write(&claude, FAKE).unwrap();
        std::fs::set_permissions(&claude, std::fs::Permissions::from_mode(0o755)).unwrap();
        let bin = PathBuf::from(env!("CARGO_BIN_EXE_rupd"));
        let mut daemon = rupd_harness::start(&bin, &project, true, |cmd| {
            cmd.env("HOME", &home)
                .env("ROUNDUP_BUNDLED_EXTENSIONS", base.join("bundle/extensions"))
                .env("ROUNDUP_CLAUDE_BIN", &claude)
                .env("ROUNDUP_RUP_BIN", bin.with_file_name("rup"))
                .env("ROUNDUP_SIDECAR_DIR", base.join("unused-sidecar"))
                .env("CLAUDE_CONFIG_DIR", base.join("config"))
                .env("ROUNDUP_DATA_DIR", base.join("data"))
                .arg("--notify-bound")
                .stdout(Stdio::piped());
        });
        let mut line = [0u8; 76];
        daemon
            .child
            .stdout
            .as_mut()
            .unwrap()
            .read_exact(&mut line)
            .unwrap();
        let secret = std::str::from_utf8(&line)
            .unwrap()
            .strip_prefix("rupd-bound ")
            .and_then(|rest| rest.strip_suffix('\n'))
            .unwrap()
            .to_owned();
        Self {
            daemon,
            secret,
            home,
            _root: root,
        }
    }

    async fn user(&self) -> Client {
        Client::connect(&self.daemon.socket).await.unwrap()
    }

    async fn app(&self) -> Client {
        let client = self.user().await;
        client
            .request("app.attest", json!({ "secret": self.secret }))
            .await
            .unwrap();
        client
    }

    fn log(&self) -> String {
        std::fs::read_to_string(self.home.join(".roundup/extension-logs/hum.log"))
            .unwrap_or_default()
    }
}

async fn until<T>(what: &str, mut probe: impl AsyncFnMut() -> Option<T>) -> T {
    let mut tick = tokio::time::interval(Duration::from_millis(50));
    tokio::time::timeout(BOUND, async {
        loop {
            tick.tick().await;
            if let Some(found) = probe().await {
                return found;
            }
        }
    })
    .await
    .unwrap_or_else(|_| panic!("never saw {what}"))
}

/// The comments of the Todo that ask which kind of work it is.
async fn questions(user: &Client, id: u64) -> Vec<Value> {
    let comments = user
        .request("todo.comments", json!({"id": id}))
        .await
        .unwrap();
    comments
        .as_array()
        .unwrap()
        .iter()
        .filter(|comment| {
            comment["question"].is_object() && comment["body"] == "Which kind of work is this?"
        })
        .cloned()
        .collect()
}

#[tokio::test]
async fn hu95_a_real_daemon_draws_the_panel_and_one_answer_starts_the_kind() {
    let fx = Fx::start();
    let mut tick = tokio::time::interval(Duration::from_millis(50));
    for _ in 0..200 {
        tick.tick().await;
        if fx
            .user()
            .await
            .request("extension.settings", json!({"dir": "hum"}))
            .await
            .is_ok()
        {
            break;
        }
    }
    let app = fx.app().await;
    app.request("extension.setOn", json!({"dir": "hum", "on": true}))
        .await
        .unwrap();
    let user = fx.user().await;
    until("hum running", async || {
        let tree = user.request("rail.tree", json!({})).await.ok()?;
        tree.as_array()?
            .iter()
            .any(|n| n["id"] == "ext:hum")
            .then_some(())
    })
    .await;

    let todo = user
        .request("todo.create", json!({"title": "talk to me"}))
        .await
        .unwrap();
    let id = todo["id"].as_u64().unwrap();
    user.request(
        "todo.assign",
        json!({"id": id, "owner": {"kind": "ext", "id": "ext:hum", "parent": null}}),
    )
    .await
    .unwrap();

    until("the kind question", async || {
        (questions(&user, id).await.len() == 1).then_some(())
    })
    .await;
    let asked = questions(&user, id).await;
    let choices = asked[0]["question"]["choices"].clone();
    assert!(
        choices.as_array().unwrap().contains(&json!("docs")),
        "{choices}"
    );

    user.request("todo.answer", json!({"id": id, "choice": "docs"}))
        .await
        .unwrap();

    until("hum's step Agent", async || {
        let tree = user.request("rail.tree", json!({})).await.ok()?;
        tree.as_array()?
            .iter()
            .any(|n| {
                n["kind"] == "agent"
                    && n["parent"] == "ext:hum"
                    && n["name"]
                        .as_str()
                        .is_some_and(|name| name.contains("talk to me"))
            })
            .then_some(())
    })
    .await;
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert_eq!(questions(&user, id).await.len(), 1, "one kind question");

    let panel = until("hum's panel", async || {
        let read = app
            .request("panel.read", json!({"dir": "hum"}))
            .await
            .ok()?;
        read["panel"]["elements"][format!("row-{id}")]
            .is_object()
            .then_some(read)
    })
    .await;
    assert_eq!(
        panel["panel"]["elements"][format!("row-{id}-chip")]["kind"],
        "chip"
    );
    assert!(
        !fx.log().contains("could not draw"),
        "hum.log:\n{}",
        fx.log()
    );
}
