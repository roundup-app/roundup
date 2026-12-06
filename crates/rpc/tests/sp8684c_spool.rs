//! SP8684c: each Project and App has its own Spool, and removal is O(1).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

use std::path::Path;

use rpc::spool;

#[test]
fn sp8684c_a_daemon_sees_only_its_own_spool() {
    let root = tempfile::tempdir().unwrap();
    let daemons = ["/p1/rupd.sock", "/p2/rupd.sock", "/app1.sock", "/app2.sock"];
    // The same Agent id in every Project: a line must never apply to another Project's Agent.
    for socket in daemons {
        let queue = spool::queue(root.path(), Path::new(socket));
        spool::append(
            &queue,
            "7:1",
            &format!("{{\"id\":\"7:1\",\"from\":\"{socket}\"}}"),
        )
        .unwrap();
    }
    for socket in daemons {
        let queue = spool::queue(root.path(), Path::new(socket));
        let seen = spool::pending(&queue).unwrap();
        assert_eq!(seen.len(), 1);
        assert!(seen[0].line().unwrap().contains(socket));
    }
}

#[test]
fn sp8684c_removing_an_item_writes_no_other_item() {
    let queue = tempfile::tempdir().unwrap();
    for seq in 1..=200 {
        let id = format!("a1:{seq}");
        spool::append(queue.path(), &id, &format!("{{\"id\":\"{id}\"}}")).unwrap();
    }
    let stamp = |id: &str| {
        std::fs::metadata(queue.path().join(id))
            .unwrap()
            .modified()
            .unwrap()
    };
    let (first, last) = (stamp("a1:2"), stamp("a1:200"));

    spool::remove(queue.path(), "a1:1").unwrap();

    // Removal unlinks one file: no other item is rewritten, however many are left.
    assert_eq!(spool::pending(queue.path()).unwrap().len(), 199);
    assert_eq!((stamp("a1:2"), stamp("a1:200")), (first, last));
    assert!(!queue.path().join("a1:1").exists());
}
