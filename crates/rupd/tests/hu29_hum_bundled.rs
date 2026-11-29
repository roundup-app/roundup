//! HU29: hum comes with roundup. A real `rupd` is started with a bundle folder holding
//! `extensions/hum/` (the repo's manifest, a stand-in module); no `claude`, network or GitHub.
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
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

struct Home {
    base: PathBuf,
    _root: tempfile::TempDir,
}

struct Project {
    daemon: rupd_harness::Rupd,
    secret: String,
}

fn hum_manifest() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../extensions/hum/rup-extension.json")
}

/// The capabilities hum's manifest asks for, so a capability a later PR adds needs no edit here.
fn hum_uses() -> Vec<String> {
    let manifest: Value =
        serde_json::from_str(&std::fs::read_to_string(hum_manifest()).unwrap()).unwrap();
    serde_json::from_value(manifest["uses"].clone()).unwrap()
}

/// The repo's own manifest for hum, with a stand-in module that lists the action `probe.hum`.
fn write_bundle(bundle: &Path) {
    let dir = bundle.join("extensions/hum");
    std::fs::create_dir_all(dir.join("dist")).unwrap();
    std::fs::copy(hum_manifest(), dir.join("rup-extension.json")).unwrap();
    std::fs::write(dir.join("package.json"), r#"{"type":"module"}"#).unwrap();
    std::fs::write(
        dir.join("dist/index.js"),
        r#"export function register(on) {
  on("action", { name: "probe.hum", label: "Probe" }, async () => ({ done: true }));
}
"#,
    )
    .unwrap();
}

impl Home {
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        let base = root.path().canonicalize().unwrap();
        std::fs::create_dir_all(base.join("home/.roundup/extensions")).unwrap();
        write_bundle(&base.join("bundle"));
        Self { base, _root: root }
    }

    /// A `rupd` on its own Project and data folder, started with the bundle folder.
    fn project(&self, name: &str) -> Project {
        let project = self.base.join(name);
        let data = self.base.join(format!("data-{name}"));
        std::fs::create_dir_all(&project).unwrap();
        std::fs::create_dir_all(&data).unwrap();
        let bin = PathBuf::from(env!("CARGO_BIN_EXE_rupd"));
        let mut daemon = rupd_harness::start(&bin, &project, true, |cmd| {
            cmd.env("HOME", self.base.join("home"))
                .env(
                    "ROUNDUP_BUNDLED_EXTENSIONS",
                    self.base.join("bundle/extensions"),
                )
                .env("ROUNDUP_SIDECAR_DIR", self.base.join("unused-sidecar"))
                .env("CLAUDE_CONFIG_DIR", self.base.join("config"))
                .env("ROUNDUP_DATA_DIR", &data)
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
        Project { daemon, secret }
    }
}

impl Project {
    async fn user(&self) -> Client {
        Client::connect(&self.daemon.socket).await.unwrap()
    }

    async fn attested(&self) -> Client {
        let client = self.user().await;
        client
            .request("app.attest", json!({ "secret": self.secret }))
            .await
            .unwrap();
        client
    }

    /// Once the loader has scanned the bundle folder and knows `dir`.
    async fn settings(&self, dir: &str) -> Value {
        let mut tick = tokio::time::interval(Duration::from_millis(50));
        for _ in 0..200 {
            tick.tick().await;
            if let Ok(settings) = self
                .user()
                .await
                .request("extension.settings", json!({ "dir": dir }))
                .await
            {
                return settings;
            }
        }
        panic!("{dir} was never loaded");
    }

    async fn set_on(&self, dir: &str, on: bool) -> Value {
        self.attested()
            .await
            .request("extension.setOn", json!({ "dir": dir, "on": on }))
            .await
            .unwrap()
    }

    async fn approve(&self, dir: &str, uses: &[String]) {
        self.attested()
            .await
            .request(
                "extension.approve",
                json!({ "dir": dir, "name": dir, "uses": uses }),
            )
            .await
            .unwrap();
    }

    async fn listed_actions(&self) -> Vec<String> {
        let rows = self
            .user()
            .await
            .request("action.userList", Value::Null)
            .await
            .unwrap();
        rows.as_array()
            .unwrap()
            .iter()
            .map(|row| row["name"].as_str().unwrap().to_owned())
            .collect()
    }

    async fn has_mode_node(&self, dir: &str) -> bool {
        let tree = self
            .user()
            .await
            .request("rail.tree", Value::Null)
            .await
            .unwrap();
        tree.as_array()
            .unwrap()
            .iter()
            .any(|node| node["id"] == format!("ext:{dir}"))
    }
}

#[tokio::test]
async fn hu29_rupd_loads_the_bundled_hum() {
    let home = Home::new();
    let project = home.project("a");
    let settings = project.settings("hum").await;
    assert_eq!(settings["dir"], "hum");
    assert_eq!(settings["on"], false);
    assert!(!project.has_mode_node("hum").await);
}

#[tokio::test]
async fn hu29_hum_runs_only_where_it_is_on() {
    let home = Home::new();
    let a = home.project("a");
    let b = home.project("b");

    a.settings("hum").await;
    let uses = hum_uses();
    // `service` is granted without approval; every other capability waits for the owner.
    let mut asked: Vec<String> = uses.iter().filter(|c| *c != "service").cloned().collect();
    asked.sort();
    assert!(!asked.is_empty());
    let mut waiting: Vec<String> =
        serde_json::from_value(a.set_on("hum", true).await["waiting"].clone()).unwrap();
    waiting.sort();
    assert_eq!(waiting, asked);
    a.approve("hum", &uses).await;
    let mut tick = tokio::time::interval(Duration::from_millis(50));
    for _ in 0..400 {
        tick.tick().await;
        if a.has_mode_node("hum").await && a.listed_actions().await == ["probe.hum"] {
            break;
        }
    }
    assert!(a.has_mode_node("hum").await);
    assert_eq!(a.listed_actions().await, ["probe.hum"]);
    assert_eq!(a.set_on("hum", true).await, json!({"waiting": []}));

    tokio::time::sleep(Duration::from_millis(500)).await;
    assert!(!b.has_mode_node("hum").await);
    assert!(b.listed_actions().await.is_empty());
}
