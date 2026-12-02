#![allow(clippy::unwrap_used)]
use contracts::{Actor, ActorKind};
use pads::Pads;
use provenance::Touches;
use rpc::{Bus, Ctx, Module};
use serde_json::json;
use std::sync::Arc;

fn agent(id: &str) -> Actor {
    Actor {
        kind: ActorKind::Agent,
        id: id.into(),
        parent: None,
    }
}

fn ctx(actor: Actor) -> Ctx {
    Ctx {
        actor,
        bus: Bus::new(),
        touches: Arc::new(Touches::in_memory().unwrap()),
    }
}

#[tokio::test]
async fn pu1_another_agent_cannot_write_the_note() {
    let dir = tempfile::tempdir().unwrap();
    let pads = Pads::open(dir.path(), Bus::new()).unwrap();
    let owner = ctx(agent("a1"));
    let other = ctx(agent("a2"));
    pads.call(&owner, "pad.create", json!({"name":"note-a1","text":"one"}))
        .await
        .unwrap();
    for (method, params) in [
        ("pad.write", json!({"name":"note-a1","text":"x"})),
        ("pad.append", json!({"name":"note-a1","text":"x"})),
        ("pad.create", json!({"name":"note-a1","text":"x"})),
        ("pad.write", json!({"name":"NOTE-a1","text":"x"})),
        ("pad.append", json!({"name":"Note-A1","text":"x"})),
        ("pad.move", json!({"name":"note-a1","home":null})),
        (
            "pad.setVisibility",
            json!({"name":"note-a1","visibility":"internal"}),
        ),
        (
            "pad.rename",
            json!({"name":"note-a1","newName":"x","expectedIncarnation":"1"}),
        ),
        ("pad.delete", json!({"name":"note-a1","operation":"op1"})),
    ] {
        let err = pads.call(&other, method, params).await.unwrap_err();
        assert_eq!(err.code, rpc::code::FORBIDDEN, "{method}");
    }
    pads.call(&owner, "pad.write", json!({"name":"NOTE-A1","text":"two"}))
        .await
        .unwrap();
    pads.call(
        &ctx(Actor::user()),
        "pad.write",
        json!({"name":"note-a1","text":"three"}),
    )
    .await
    .unwrap();
    let read = pads
        .call(&other, "pad.read", json!({"name":"note-a1"}))
        .await
        .unwrap();
    assert_eq!(read["text"], "three");
}

#[tokio::test]
async fn pu9_an_agent_can_create_note_ideas() {
    let dir = tempfile::tempdir().unwrap();
    let pads = Pads::open(dir.path(), Bus::new()).unwrap();
    pads.set_roster(|| vec!["a1".into()]);
    pads.call(
        &ctx(agent("a2")),
        "pad.create",
        json!({"name":"note-ideas","text":"x"}),
    )
    .await
    .unwrap();
    pads.call(
        &ctx(agent("a1")),
        "pad.write",
        json!({"name":"note-ideas","text":"y"}),
    )
    .await
    .unwrap();
}

#[tokio::test]
async fn pu9_another_agent_still_cannot_write_a_rail_agents_note() {
    let dir = tempfile::tempdir().unwrap();
    let pads = Pads::open(dir.path(), Bus::new()).unwrap();
    pads.set_roster(|| vec!["a1".into()]);
    let err = pads
        .call(
            &ctx(agent("a2")),
            "pad.create",
            json!({"name":"NOTE-A1","text":"x"}),
        )
        .await
        .unwrap_err();
    assert_eq!(err.code, rpc::code::FORBIDDEN);
}
