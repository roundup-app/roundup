//! HU13: `$.ci.start` is for an Extension granted `ci`, and a public repo is refused.

use std::time::Duration;

use contracts::extension::{ApproveParams, Capability, SetOnParams};
use rpc::code;
use serde_json::{Value, json};

use super::{Fx, extensions, with};

const HUM: &str = r#"export function register(on) {
  on("action", { name: "user.hum", label: "Hum" }, async () => ({}));
}
"#;

pub(super) fn hum(root: &std::path::Path) {
    let dir = extensions(root).join("hum");
    std::fs::create_dir_all(&dir).unwrap();
    let manifest = json!({"name": "hum", "module": "index.mjs", "permissions": [], "uses": ["service", "todos.own", "ci"], "settings": [{"name": "noteToCiAgent", "label": "Note to a running CI Agent", "type": "bool", "default": false}]});
    std::fs::write(dir.join("rup-extension.json"), manifest.to_string()).unwrap();
    std::fs::write(dir.join("index.mjs"), HUM).unwrap();
}

fn manifest(granted: Vec<Capability>) -> super::super::manifest::Manifest {
    super::super::manifest::Manifest {
        name: "hum".into(),
        module: "index.mjs".into(),
        permissions: Vec::new(),
        uses: granted.clone(),
        dir: "hum".into(),
        granted,
        settings: Vec::new(),
        commands: Vec::new(),
    }
}

impl Fx {
    pub(super) async fn hum_may_start_ci(&self) {
        let mut tick = tokio::time::interval(Duration::from_millis(50));
        let loading = loop {
            let on = SetOnParams {
                dir: "hum".into(),
                on: true,
            };
            match self.daemon.extensions.set_on(&on) {
                Ok(loading) => break loading,
                Err(_) => {
                    tick.tick().await;
                }
            }
        };
        loading.await.unwrap();
        let mut tick = tokio::time::interval(Duration::from_millis(50));
        let mut user = self.user().await;
        while user.call("action.userList", Value::Null).await["result"]
            .as_array()
            .is_some_and(Vec::is_empty)
        {
            tick.tick().await;
        }
        let approve = ApproveParams {
            dir: "hum".into(),
            name: "hum".into(),
            uses: vec![Capability::Service, Capability::TodosOwn, Capability::Ci],
        };
        for _ in 0..200 {
            if self.daemon.extensions.approve(approve.clone()).is_ok() {
                break;
            }
            tick.tick().await;
        }
        for _ in 0..200 {
            if self.daemon.extensions.may_own_todos("ext:hum")
                && self.daemon.extensions.is_live("ext:hum")
            {
                return;
            }
            tick.tick().await;
        }
        panic!("hum never ran with its grants");
    }
}

#[tokio::test]
async fn hu13_an_extension_not_granted_ci_cannot_start_a_run() {
    let fx = with(hum).await;
    let granted = manifest(vec![Capability::TodosOwn]);
    for function in ["start", "stop"] {
        let err = fx
            .daemon
            .extensions
            .call(
                &fx.daemon,
                &granted,
                &format!("ci.{function}"),
                json!({"todo": 1, "step": "s", "branch": "b"}),
            )
            .await
            .unwrap_err();
        assert_eq!(err.code, code::FORBIDDEN, "{function}");
    }
}

#[tokio::test]
async fn hu13_a_public_repo_is_refused_and_the_thread_says_why() {
    let bin = tempfile::tempdir().unwrap();
    let fake = crate::github::tests::fake_gh(
        bin.path(),
        "case \"$1 $2\" in 'repo view') echo '{\"visibility\":\"PUBLIC\"}';; esac; exit 0",
    );
    crate::github::tests::FAKE.with(|f| *f.borrow_mut() = Some(fake));
    let fx = with(hum).await;
    fx.hum_may_start_ci().await;
    let mut user = fx.user().await;
    let hum_actor = json!({"kind": "ext", "id": "ext:hum", "parent": null});
    let id = user.call("todo.create", json!({"title": "t"})).await["result"]["id"].clone();
    let mut tick = tokio::time::interval(Duration::from_millis(50));
    for _ in 0..100 {
        let assigned = user
            .call("todo.assign", json!({"id": id, "owner": hum_actor}))
            .await;
        if assigned["error"].is_null() {
            break;
        }
        tick.tick().await;
    }

    let err = fx
        .daemon
        .extensions
        .call(
            &fx.daemon,
            &manifest(vec![Capability::Ci]),
            "ci.start",
            json!({"todo": id, "step": "s", "branch": "b"}),
        )
        .await
        .unwrap_err();
    assert!(err.message.starts_with("public_repo"), "{err:?}");
    let argv = std::fs::read_to_string(bin.path().join("gh.argv")).unwrap();
    assert!(!argv.contains("workflow"), "{argv}");
    let thread = user
        .call("todo.comments", json!({"id": id}))
        .await
        .to_string();
    assert!(thread.contains("public"), "{thread}");
}
