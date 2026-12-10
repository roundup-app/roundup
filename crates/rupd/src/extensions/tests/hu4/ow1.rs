//! OW1: a refused Todo owner names why, over a real `node` child.

use std::time::Duration;

use contracts::extension::{ApproveParams, Capability};
use serde_json::{Value, json};

use super::super::{Fx, extensions, with};

const HUM: &str = r#"export function register(on) {
  on("action", { name: "user.hum", label: "Hum" }, async () => ({}));
}
"#;

async fn hum(grant: bool) -> Fx {
    let fx = with(|root| {
        let dir = extensions(root).join("hum");
        std::fs::create_dir_all(&dir).unwrap();
        let manifest = json!({"name": "hum", "module": "index.mjs", "permissions": [], "uses": ["service", "todos.own"]});
        std::fs::write(dir.join("rup-extension.json"), manifest.to_string()).unwrap();
        std::fs::write(dir.join("index.mjs"), HUM).unwrap();
    })
    .await;
    fx.listed(&["user.hum"]).await;
    let mut uses = vec![Capability::Service];
    if grant {
        uses.push(Capability::TodosOwn);
    }
    let approve = ApproveParams {
        dir: "hum".into(),
        name: "hum".into(),
        uses,
    };
    let mut tick = tokio::time::interval(Duration::from_millis(50));
    for _ in 0..200 {
        if fx.daemon.extensions.approve(approve.clone()).is_ok() {
            break;
        }
        tick.tick().await;
    }
    for _ in 0..200 {
        if fx.daemon.extensions.is_live("ext:hum")
            && fx.daemon.extensions.may_own_todos("ext:hum") == grant
        {
            break;
        }
        tick.tick().await;
    }
    fx
}

async fn assign(fx: &Fx, owner: &str) -> Value {
    let mut user = fx.user().await;
    let id = user.call("todo.create", json!({"title": "t"})).await["result"]["id"].clone();
    user.call(
        "todo.assign",
        json!({"id": id, "owner": {"kind": "ext", "id": owner}}),
    )
    .await
}

#[tokio::test]
async fn ow1_a_bare_extension_dir_is_refused_naming_ext_hum() {
    let fx = hum(true).await;
    let reply = assign(&fx, "hum").await;
    let message = reply["error"]["message"].as_str().unwrap();
    assert!(message.contains("no Extension `hum`"), "{reply}");
    assert!(message.contains("did you mean `ext:hum`?"), "{reply}");
    let unknown = assign(&fx, "nope").await;
    let message = unknown["error"]["message"].as_str().unwrap();
    assert!(message.contains("no Extension `nope`"), "{unknown}");
    assert!(!message.contains("did you mean"), "{unknown}");
}

#[tokio::test]
async fn ow1_an_ungranted_extension_owner_names_the_missing_grant() {
    let fx = hum(false).await;
    let reply = assign(&fx, "ext:hum").await;
    let message = reply["error"]["message"].as_str().unwrap();
    assert!(
        message.contains("ext:hum") && message.contains("todos.own"),
        "{reply}"
    );
    assert!(!message.contains("no Extension"), "{reply}");
}

#[tokio::test]
async fn ow1_the_ext_prefixed_id_sets_the_owner() {
    let fx = hum(true).await;
    let reply = assign(&fx, "ext:hum").await;
    assert_eq!(reply["result"]["owner"]["id"], "ext:hum", "{reply}");
}
