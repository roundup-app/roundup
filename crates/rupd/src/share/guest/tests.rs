//! SH18, SH19 against a fake owner's Mac at the far end of a duplex Link.
use super::*;
use contracts::Kind;
use contracts::share::GuestAgent;
use std::sync::atomic::AtomicI64;
use tokio::io::{DuplexStream, duplex};

struct Owner {
    to_guest: DuplexStream,
    from_guest: tokio::io::Lines<BufReader<DuplexStream>>,
}

fn link() -> (Link, Owner) {
    let (guest_read, to_guest) = duplex(1 << 16);
    let (guest_write, owner_read) = duplex(1 << 16);
    let link = Link {
        read: Box::new(guest_read),
        write: Box::new(guest_write),
        hold: Box::new(()),
    };
    let owner = Owner {
        to_guest,
        from_guest: BufReader::new(owner_read).lines(),
    };
    (link, owner)
}

fn push(pad: &str, status: Kind) -> Value {
    let push = Push {
        snapshot: ShareSnapshot {
            workstream: "w1".into(),
            name: "Kitchen".into(),
            owner: "sam".into(),
            agents: vec![GuestAgent {
                name: "a".into(),
                status,
                login: "sam".into(),
                mac: "Sam's Mac".into(),
            }],
        },
        pads: vec![json!({"name": pad})],
        todos: vec![],
    };
    json!({"jsonrpc": "2.0", "method": "share.push", "params": push})
}

async fn silent(owner: &mut Owner) -> bool {
    tokio::time::timeout(
        std::time::Duration::from_millis(50),
        owner.from_guest.next_line(),
    )
    .await
    .is_err()
}

async fn settle() {
    tokio::time::sleep(std::time::Duration::from_millis(50)).await;
}

#[tokio::test]
async fn sh18_the_copy_follows_the_owners_pushes() {
    let (link, mut owner) = link();
    let now = Arc::new(AtomicI64::new(1_000));
    let clock = Arc::clone(&now);
    let shared = Shared::serve(link, "sam", move || clock.load(Ordering::SeqCst));
    assert!(shared.copy().is_none());

    owner
        .to_guest
        .write_all(format!("{}\n", push("one", Kind::Working)).as_bytes())
        .await
        .unwrap();
    settle().await;
    now.store(1_000, Ordering::SeqCst);
    owner
        .to_guest
        .write_all(format!("{}\n", push("two", Kind::Idle)).as_bytes())
        .await
        .unwrap();
    settle().await;

    now.store(4_000, Ordering::SeqCst);
    let copy = shared.copy().expect("a push arrived");
    assert_eq!(copy.push.pads, vec![json!({"name": "two"})]);
    assert_eq!(copy.push.snapshot.agents[0].status, Kind::Idle);
    assert_eq!(copy.age_ms(now.load(Ordering::SeqCst)), 3_000);
    assert!(silent(&mut owner).await);
}

#[tokio::test]
async fn sh19_an_asleep_owner_gives_the_cause_and_nothing_queues() {
    let (link, mut owner) = link();
    let shared = Shared::serve(link, "sam", || 5);
    owner
        .to_guest
        .write_all(format!("{}\n", push("one", Kind::Idle)).as_bytes())
        .await
        .unwrap();
    settle().await;
    let Owner {
        to_guest,
        from_guest,
    } = owner;
    drop(to_guest);
    let mut owner = Owner {
        to_guest: duplex(1).0,
        from_guest,
    };
    settle().await;

    let err = shared
        .call("pad.write", json!({"name": "one"}))
        .await
        .unwrap_err();
    assert_eq!(
        err.to_string(),
        "sam's Mac is unreachable (asleep or offline)"
    );
    assert_eq!(
        shared.copy().unwrap().push.pads,
        vec![json!({"name": "one"})]
    );
    assert!(shared.pending.lock().is_empty());
    // the owner's end of the Link sees no edit, now or later
    assert!(silent(&mut owner).await);
}
