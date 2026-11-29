//! HU4: the `todo` frame an Extension granted `todos.own` hears, over a real `node` child.

use std::path::Path;
use std::time::Duration;

use contracts::extension::{ApproveParams, Capability};
use serde_json::{Value, json};

use super::{Fx, extensions, with};

const HUM: &str = r#"import { appendFileSync } from "node:fs";
export function register(on) {
  on("action", { name: "user.hum", label: "Hum" }, async () => ({}));
  on("action", { name: "user.quit", label: "Die" }, async () => process.exit(0));
  on("todo", async (_$, frame) =>
    appendFileSync(new URL("frames.log", import.meta.url), JSON.stringify(frame) + "\n"));
}
"#;

fn hum(root: &Path, uses: &[&str]) {
    let dir = extensions(root).join("hum");
    std::fs::create_dir_all(&dir).unwrap();
    let manifest = json!({"name": "hum", "module": "index.mjs", "permissions": ["store"], "uses": uses});
    std::fs::write(dir.join("rup-extension.json"), manifest.to_string()).unwrap();
    std::fs::write(dir.join("index.mjs"), HUM).unwrap();
}

impl Fx {
    /// Approves `hum`'s `todos.own` and waits until it runs with it granted.
    async fn hum_owns_todos(&self) {
        let mut user = self.user().await;
        while user.call("action.userList", Value::Null).await["result"]
            .as_array()
            .is_some_and(Vec::is_empty)
        {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        let approve = ApproveParams {
            dir: "hum".into(),
            name: "hum".into(),
            uses: vec![Capability::TodosOwn],
        };
        for _ in 0..200 {
            if self.daemon.extensions.approve(approve.clone()).is_ok() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        for _ in 0..200 {
            if self.daemon.extensions.may_own_todos("ext:hum")
                && self.daemon.extensions.is_live("ext:hum")
            {
                return;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        panic!("hum never ran with todos.own");
    }

    /// The frames `hum` has heard once there are `count`, or after a quiet 2 s.
    async fn frames(&self, count: usize) -> Vec<Value> {
        let file = extensions(self.root.path()).join("hum/frames.log");
        for _ in 0..40 {
            let frames: Vec<Value> = std::fs::read_to_string(&file)
                .unwrap_or_default()
                .lines()
                .map(|line| serde_json::from_str(line).unwrap())
                .collect();
            if frames.len() >= count {
                return frames;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        Vec::new()
    }
}

#[tokio::test]
async fn hu4_the_todo_frame_says_owned_taken_lapsed_and_answered() {
    let fx = with(|root| hum(root, &["todos.own"])).await;
    fx.hum_owns_todos().await;
    let mut user = fx.user().await;
    let hum = json!({"kind": "ext", "id": "ext:hum", "parent": null});
    let id = user.call("todo.create", json!({"title": "t"})).await["result"]["id"].clone();
    user.call("todo.assign", json!({"id": id, "owner": hum})).await;
    let frames = fx.frames(1).await;
    assert_eq!(frames[0]["event"], "owned");
    assert_eq!(frames[0]["id"], id);
    let hold = frames[0]["hold"].clone();

    fx.daemon
        .extensions
        .answered(&fx.daemon, id.as_u64().unwrap() as u32, "yes")
        .await;
    let frames = fx.frames(2).await;
    assert_eq!(frames[1]["event"], "answered");
    assert_eq!(frames[1]["answer"], "yes");

    user.call("todo.assign", json!({"id": id, "owner": null})).await;
    let frames = fx.frames(3).await;
    assert_eq!(frames[2]["event"], "taken");
    assert_eq!(frames[2]["hold"], hold);

    user.call("todo.assign", json!({"id": id, "owner": hum})).await;
    assert_eq!(fx.frames(4).await[3]["event"], "owned");
    user.call("action.run", json!({"name": "user.quit"})).await;
    for _ in 0..200 {
        if !fx.daemon.extensions.is_live("ext:hum") {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    fx.daemon
        .extensions
        .tick_leases(&fx.daemon, Duration::from_secs(11 * 60))
        .await;
    fx.hum_owns_todos().await;
    let frames = fx.frames(5).await;
    assert_eq!(frames[4]["event"], "lapsed");
    assert_eq!(frames[4]["id"], id);
}

#[tokio::test]
async fn hu4_an_extension_without_todos_own_hears_nothing() {
    let fx = with(|root| hum(root, &[])).await;
    for _ in 0..200 {
        if fx.daemon.extensions.is_live("ext:hum") {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let mut user = fx.user().await;
    let hum = json!({"kind": "ext", "id": "ext:hum", "parent": null});
    let id = user.call("todo.create", json!({"title": "t"})).await["result"]["id"].clone();
    let refused = user.call("todo.assign", json!({"id": id, "owner": hum})).await;
    assert!(refused["error"].is_object());
    fx.daemon
        .extensions
        .answered(&fx.daemon, id.as_u64().unwrap() as u32, "yes")
        .await;
    assert!(fx.frames(1).await.is_empty());
}
