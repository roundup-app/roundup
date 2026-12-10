//! HU102: the Extension that asked a Todo's question may relay the owner's answer, through the production router.

use contracts::{Actor, ActorKind};
use rpc::RpcError;
use serde_json::{Value, json};
use tokio::sync::mpsc;

use std::time::Duration;

use super::super::with;
use super::hum;
use crate::{Conn, Daemon};

fn ext(name: &str) -> Actor {
    Actor {
        kind: ActorKind::Ext,
        id: format!("ext:{name}"),
        parent: None,
    }
}

async fn call(
    daemon: &Daemon,
    actor: Actor,
    method: &str,
    params: Value,
) -> Result<Value, RpcError> {
    let mut conn = Conn {
        attested: false,
        settings_granted: false,
        actor,
        peer: None,
        events: mpsc::unbounded_channel().0,
        output: None,
    };
    daemon.route_inner(&mut conn, method, params).await
}

#[tokio::test]
async fn hu102_only_the_asking_extension_relays_the_answer_to_its_question() {
    let fx = with(|root| hum(root, &["service", "todos.own"])).await;
    fx.hum_owns_todos().await;
    let daemon = &fx.daemon;
    let hum = ext("hum");
    let owner = serde_json::to_value(&hum).unwrap();
    let todo = async |title: &str| {
        let made = call(
            daemon,
            Actor::user(),
            "todo.create",
            json!({"title": title}),
        )
        .await
        .unwrap();
        let id = made["id"].clone();
        call(
            daemon,
            Actor::user(),
            "todo.assign",
            json!({"id": id, "owner": owner}),
        )
        .await
        .unwrap();
        id
    };
    let id = todo("asked").await;
    // hum asks once, on its first `owned`; the second Todo stays without a question.
    let mut tick = tokio::time::interval(Duration::from_millis(50));
    for _ in 0..100 {
        let thread = call(daemon, Actor::user(), "todo.comments", json!({"id": id}))
            .await
            .unwrap();
        if !thread.as_array().unwrap().is_empty() {
            break;
        }
        tick.tick().await;
    }
    let unasked = todo("unasked").await;

    for stranger in [
        ext("other"),
        Actor {
            kind: ActorKind::Agent,
            id: "a".into(),
            parent: None,
        },
    ] {
        let refused = call(
            daemon,
            stranger,
            "todo.answer",
            json!({"id": id, "text": "yes"}),
        )
        .await;
        assert!(refused.is_err(), "{refused:?}");
    }
    let wrong = call(
        daemon,
        hum.clone(),
        "todo.answer",
        json!({"id": unasked, "text": "x"}),
    )
    .await;
    assert!(wrong.is_err(), "{wrong:?}");
    let answered = call(
        daemon,
        hum.clone(),
        "todo.answer",
        json!({"id": id, "text": "yes"}),
    )
    .await
    .unwrap();
    assert_eq!(answered["body"], "yes");
    let again = call(
        daemon,
        hum,
        "todo.answer",
        json!({"id": id, "text": "twice"}),
    )
    .await;
    assert!(again.is_err(), "{again:?}");
}
