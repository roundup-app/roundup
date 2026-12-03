use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use contracts::{Actor, EventData};
use rpc::Bus;
use serde_json::json;

use super::access::{Access, Clock, Ranges, SignIn};
use super::desk::{Desk, Hidden};
use super::desk_tests::{Fake, Quiet, node};
use super::hub::Hub;
use super::{Flags, Phone, wire};

struct Seam {
    phone: Phone,
    fake: Arc<Fake>,
    hub: Arc<Hub>,
    quiet: Arc<Quiet>,
    flags: Arc<Flags>,
    changes: Arc<AtomicUsize>,
}

fn seam(dir: &std::path::Path) -> Seam {
    let fake = Arc::new(Fake::default());
    let quiet = Arc::new(Quiet::default());
    let hub = Hub::new(quiet.clone(), quiet.clone());
    let access = Arc::new(Access::new(Clock::new()));
    let changes = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&changes);
    access.on_change(Arc::new(move || {
        counted.fetch_add(1, Ordering::SeqCst);
    }));
    let flags = Arc::new(Flags::open(&dir.join("hidden")));
    let hidden: Hidden = {
        let (flags, fake) = (Arc::clone(&flags), Arc::clone(&fake));
        Arc::new(move |id| flags.covers(&fake.nodes.lock(), id))
    };
    let desk = Desk::new(
        "Home",
        fake.clone(),
        Arc::clone(&hub),
        Arc::clone(&access),
        hidden,
    );
    let feed: super::Feed = Arc::new(|_| super::Aborting(tokio::spawn(async {})));
    let phone = Phone::with_access(
        dir,
        ([127, 0, 0, 1], 0).into(),
        Ranges::private(),
        access,
        hub.clone(),
        desk,
        Arc::clone(&flags),
        feed,
    );
    Seam {
        phone,
        fake,
        hub,
        quiet,
        flags,
        changes,
    }
}

fn signed_in(seam: &Seam) -> u32 {
    let access = seam.phone.access();
    let SignIn::Granted(token) = access.sign_in(&access.issue_code(), "iPhone") else {
        panic!("a fresh code signs in");
    };
    access.session(&token).unwrap().0
}

fn under(id: &str, parent: &str) -> contracts::agent::RailNode {
    let mut child = node(id, "needs-you", 1, "1");
    child.parent = Some(parent.into());
    child
}

fn frame(link: &mut super::hub::Link) -> String {
    String::from_utf8(link.frames.try_recv().unwrap().to_vec()).unwrap()
}

#[tokio::test]
async fn ph8_disconnect_phone_closes_the_view_within_a_second() {
    let dir = tempfile::tempdir().unwrap();
    let s = seam(dir.path());
    s.fake.put(node("a", "needs-you", 1, "1"));
    let id = signed_in(&s);
    let mut link = s.hub.connect_as(id);
    s.phone.parts.desk.open(id, "a", 50, 30).await.unwrap();
    assert_eq!(s.phone.looking()[0].agent, "a");
    assert_eq!(s.phone.looking()[0].name, "iPhone");

    let ended = tokio::time::timeout(Duration::from_secs(1), s.phone.disconnect(id)).await;
    assert!(ended.unwrap());

    assert!(frame(&mut link).contains("The Mac ended this session"));
    assert!(s.phone.looking().is_empty());
    assert_eq!(s.fake.sizes_of("t-a"), (120, 40), "the App's size returns");
    assert_eq!(s.phone.access().phones().len(), 1, "still signed in");
    assert!(!s.phone.disconnect(99).await);
}

#[tokio::test]
async fn ph8_the_mark_goes_when_the_phone_leaves() {
    let dir = tempfile::tempdir().unwrap();
    let s = seam(dir.path());
    s.fake.put(node("a", "needs-you", 1, "1"));
    let id = signed_in(&s);
    let _link = s.hub.connect_as(id);
    let before = s.changes.load(Ordering::SeqCst);
    s.phone.parts.desk.open(id, "a", 50, 30).await.unwrap();
    assert_eq!(s.phone.looking().len(), 1);
    assert!(s.changes.load(Ordering::SeqCst) > before, "the App is told");
    let before = s.changes.load(Ordering::SeqCst);
    s.phone.parts.desk.close(id).await;
    assert!(s.phone.looking().is_empty());
    assert!(s.changes.load(Ordering::SeqCst) > before, "the App is told");
}

#[tokio::test]
async fn ph9_a_hidden_node_and_its_children_send_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let s = seam(dir.path());
    s.fake.put(node("w", "working", 1, "1"));
    s.fake.put(under("c", "w"));
    s.fake.put(node("open", "needs-you", 1, "1"));
    s.phone.set_hidden("w", true).await.unwrap();

    let id = signed_in(&s);
    let mut link = s.hub.connect_as(id);
    let listing = s.phone.parts.desk.list(5).await.unwrap();
    let ids: Vec<&str> = listing.projects[0]
        .waiting
        .iter()
        .map(|row| row.id.as_str())
        .collect();
    assert_eq!(ids, ["open"]);
    assert_eq!(listing.projects[0].working, 0);
    assert!(s.phone.parts.desk.open(id, "c", 50, 30).await.is_err());
    assert!(s.quiet.outs.lock().is_empty(), "no Terminal was subscribed");

    let bus = Bus::new();
    let feed = wire::status_feed(bus.clone(), {
        let (flags, fake) = (Arc::clone(&s.flags), Arc::clone(&s.fake));
        Arc::new(move |id| flags.covers(&fake.nodes.lock(), id))
    });
    let _feed = feed(Arc::clone(&s.hub));
    for node in ["c", "open"] {
        let status = serde_json::from_value(json!({
            "id": node, "attempt": "1", "status_revision": "2",
            "status": {"kind": "needs-you", "label": "x", "since": 1, "finished": "0"}
        }))
        .unwrap();
        bus.emit(Actor::daemon(), EventData::AgentStatus(Box::new(status)));
    }
    tokio::time::sleep(Duration::from_millis(100)).await;
    let told = frame(&mut link);
    assert!(told.contains("open") && !told.contains("\"c\""), "{told}");
    assert!(
        link.frames.try_recv().is_err(),
        "nothing of the hidden node"
    );
}

#[tokio::test]
async fn ph9_a_phone_viewing_it_is_disconnected_at_once() {
    let dir = tempfile::tempdir().unwrap();
    let s = seam(dir.path());
    s.fake.put(node("w", "working", 1, "1"));
    s.fake.put(under("c", "w"));
    let id = signed_in(&s);
    let mut link = s.hub.connect_as(id);
    s.phone.parts.desk.open(id, "c", 50, 30).await.unwrap();

    s.phone.set_hidden("w", true).await.unwrap();

    assert!(frame(&mut link).contains("The Mac ended this session"));
    assert!(s.phone.looking().is_empty());
    assert_eq!(s.fake.sizes_of("t-c"), (120, 40));
    assert_eq!(s.phone.hidden(), ["w"]);
    s.phone.set_hidden("w", false).await.unwrap();
    assert!(s.phone.hidden().is_empty());
}

#[tokio::test]
async fn ph9_the_choice_survives_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    let before = seam(dir.path());
    before.fake.put(node("w", "working", 1, "1"));
    before.phone.set_hidden("w", true).await.unwrap();
    drop(before);

    let after = seam(dir.path());
    after.fake.put(node("w", "working", 1, "1"));
    after.fake.put(under("c", "w"));
    assert_eq!(after.phone.hidden(), ["w"]);
    assert!(after.flags.covers(&after.fake.nodes.lock(), "c"));
}

#[tokio::test]
async fn ph9_the_flag_is_set_and_kept_through_the_rpc_methods() {
    use crate::tests::{ask, daemon_in};
    let dir = tempfile::tempdir().unwrap();
    let first = daemon_in(dir.path());
    let line = |method: &str, params: serde_json::Value| {
        json!({"id": 1, "method": method, "params": params}).to_string()
    };
    let set = ask(
        &first,
        &line("phone.setHidden", json!({"node": "w", "on": true})),
    )
    .await;
    assert!(set.get("error").is_none(), "{set}");
    drop(first);
    let again = daemon_in(dir.path());
    let hidden = ask(&again, &line("phone.hidden", json!(null))).await;
    assert_eq!(hidden["result"], json!(["w"]));
    let state = ask(&again, &line("phone.state", json!(null))).await;
    assert_eq!(state["result"], json!({"on": false}));
}
