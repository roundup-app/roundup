//! OC8711a, OC8711b, OC8734b, OC8734c: a pass whose store revisions and in-memory inputs are
//! unchanged reads no record, and a changed store is the only one read.

use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

use async_trait::async_trait;
use contracts::agent::RailNode;
use rpc::{Bus, Ctx, Module, RpcError};
use serde_json::{Value, json};

use crate::digest::{Reader, push_once};
use crate::facts::Facts;
use crate::workstream_state::{Tell, tell_once};

use super::*;

/// A store of `records` that counts its reads and moves `revision` on a write.
struct Store {
    namespace: &'static [&'static str],
    records: parking_lot::Mutex<Vec<Value>>,
    revision: AtomicU64,
    reads: AtomicUsize,
}

impl Store {
    fn new(namespace: &'static [&'static str], records: Vec<Value>) -> Arc<Self> {
        Arc::new(Self {
            namespace,
            records: parking_lot::Mutex::new(records),
            revision: AtomicU64::new(1),
            reads: AtomicUsize::new(0),
        })
    }

    fn write(&self, record: Value) {
        self.records.lock().push(record);
        self.revision.fetch_add(1, Ordering::SeqCst);
    }

    fn replace(&self, records: Vec<Value>) {
        *self.records.lock() = records;
        self.revision.fetch_add(1, Ordering::SeqCst);
    }

    fn reads(&self) -> usize {
        self.reads.load(Ordering::SeqCst)
    }
}

#[async_trait]
impl Module for Store {
    fn namespaces(&self) -> &'static [&'static str] {
        self.namespace
    }

    async fn call(&self, _: &Ctx, _: &str, _: Value) -> Result<Value, RpcError> {
        self.reads.fetch_add(1, Ordering::SeqCst);
        rpc::reply(&*self.records.lock())
    }

    fn revision(&self) -> Option<u64> {
        Some(self.revision.load(Ordering::SeqCst))
    }
}

pub(crate) struct Fixture {
    daemon: Daemon,
    reader: Reader,
    rail: Arc<Store>,
    todos: Arc<Store>,
    pads: Arc<Store>,
    messages: Arc<Store>,
    _dir: tempfile::TempDir,
}

fn node(id: usize) -> Value {
    serde_json::to_value(
        serde_json::from_value::<RailNode>(json!({
            "id": id.to_string(), "kind": "agent", "name": id.to_string(), "parent": null,
            "order": 0, "status": {"kind": "idle", "label": "", "since": 1, "finished": "0"},
            "can_resume": false, "can_make_workstream": false, "can_save_as_mode": false,
            "yolo": false, "stray": [],
        }))
        .unwrap(),
    )
    .unwrap()
}

fn todo(id: u32) -> Value {
    json!({
        "id": id, "title": format!("todo {id}"), "body": "", "done": false, "blockers": [],
        "blocked": false, "created_at": 0, "updated_at": 0, "refs": [],
        "creator": {"kind": "agent", "id": "1", "parent": null}, "home": null, "owner": null,
        "priority": null, "pr": null,
    })
}

fn pad(name: &str) -> Value {
    json!({
        "incarnation": "1", "name": name, "text": "text", "updated_at": 0, "revision": 1,
        "home": null, "visibility": "shown", "creator": {"kind": "user", "id": "user", "parent": null},
    })
}

/// A store 100x the owner's: 1,000 Agents, 5,000 Todos and 1,000 Pads.
fn fixture() -> Fixture {
    fixture_of(1_000, 5_000, 1_000)
}

/// A store of `agents` Rail rows, `todos` Todos and `pads` Pads.
pub(crate) fn fixture_of(agents: usize, todos: usize, pads: usize) -> Fixture {
    let dir = tempfile::tempdir().unwrap();
    let daemon = crate::auto_tests::running_daemon(dir.path());
    let rail = Store::new(&["rail"], (0..agents).map(node).collect());
    let todos = Store::new(&["todo"], (0..todos as u32).map(todo).collect());
    let pads = Store::new(
        &["pad"],
        (0..pads).map(|i| pad(&format!("pad-{i}"))).collect(),
    );
    let messages = Store::new(&["message"], Vec::new());
    let mut modules = daemon.modules.clone();
    for store in [&rail, &todos, &pads, &messages] {
        modules.insert(store.namespace[0], store.clone());
    }
    let reader = Reader::new(
        &modules,
        Bus::new(),
        daemon.touches.clone(),
        None,
        String::new(),
    )
    .with_agents(daemon.agents.clone());
    Fixture {
        daemon,
        reader,
        rail,
        todos,
        pads,
        messages,
        _dir: dir,
    }
}

impl Fixture {
    fn reads(&self) -> usize {
        [&self.rail, &self.todos, &self.pads, &self.messages]
            .iter()
            .map(|store| store.reads())
            .sum()
    }

    pub(crate) fn read_count(&self) -> usize {
        self.reads()
    }

    pub(crate) async fn digest(&self, facts: &mut Facts, last: &mut Option<Arc<digest::World>>) {
        let messages = self.daemon.sender.get().unwrap();
        let settlements = settlement::Settlements::in_memory().unwrap();
        let seen = messages::digest::Seen::default();
        push_once(
            &self.reader,
            messages,
            &seen,
            &settlements,
            facts,
            last,
            None,
        )
        .await
        .unwrap();
    }

    /// The Rail store, for a Messages runtime that reads it.
    pub(crate) fn rail_module(&self) -> Arc<dyn Module> {
        self.rail.clone()
    }

    pub(crate) async fn state(&self, tell: &Tell, last: &mut Option<workstream_state::Inputs>) {
        tell_once(
            &self.reader,
            &self.daemon.sender,
            &self.daemon.agents,
            &self.daemon.bus,
            tell,
            last,
        )
        .await;
    }
}

pub(crate) fn allocated(run: impl Future<Output = ()>) -> u64 {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    allocation_counter::measure(|| runtime.block_on(run)).bytes_total
}

#[test]
fn oc8711a_an_unchanged_digest_pass_reads_nothing_and_allocates_under_1mb() {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let f = fixture();
    let (mut facts, mut last) = (Facts::default(), None);
    runtime.block_on(f.digest(&mut facts, &mut last));
    let read = f.reads();
    assert!(read > 0);
    let bytes = allocated(f.digest(&mut facts, &mut last));
    assert_eq!(f.reads(), read);
    assert!(
        bytes < 1_000_000,
        "an unchanged pass allocated {bytes} bytes"
    );
}

#[test]
fn oc8711b_an_unchanged_rail_pass_allocates_under_1mb() {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let f = fixture();
    let (tell, mut last) = (Tell::default(), None);
    runtime.block_on(f.state(&tell, &mut last));
    let read = f.reads();
    assert!(read > 0);
    let bytes = allocated(f.state(&tell, &mut last));
    assert_eq!(f.reads(), read);
    assert!(
        bytes < 1_000_000,
        "an unchanged pass allocated {bytes} bytes"
    );
}

#[tokio::test]
async fn oc8711a_a_changed_record_is_the_only_one_read() {
    let f = fixture();
    f.reader.world().await.unwrap();
    let before = [&f.rail, &f.todos, &f.pads, &f.messages].map(|s| s.reads());
    f.todos.write(todo(5_000));
    let world = f.reader.world().await.unwrap();
    let after = [&f.rail, &f.todos, &f.pads, &f.messages].map(|s| s.reads());
    assert_eq!(world.todos().len(), 5_001);
    assert_eq!(
        [
            after[0] - before[0],
            after[1] - before[1],
            after[2] - before[2],
            after[3] - before[3]
        ],
        [0, 1, 0, 0]
    );
}

fn row(id: &str, kind: &str, parent: Option<&str>, status: &str) -> Value {
    serde_json::to_value(
        serde_json::from_value::<RailNode>(json!({
            "id": id, "kind": kind, "name": id, "parent": parent, "order": 0,
            "status": {"kind": status, "label": "", "since": 1, "finished": "0"},
            "can_resume": false, "can_make_workstream": false, "can_save_as_mode": false,
            "yolo": false, "stray": [],
        }))
        .unwrap(),
    )
    .unwrap()
}

#[tokio::test]
async fn oc8711b_a_changed_workstream_is_the_only_one_read() {
    let f = fixture();
    let rows = |child: &str| {
        vec![
            row("ws", "workstream", None, "idle"),
            row("c", "agent", Some("ws"), child),
        ]
    };
    f.rail.replace(rows("idle"));
    let mut events = f.daemon.bus.subscribe();
    let (tell, mut last) = (Tell::default(), None);
    f.state(&tell, &mut last).await;
    let before = [&f.rail, &f.todos, &f.pads, &f.messages].map(|s| s.reads());
    f.rail.replace(rows("error"));
    f.state(&tell, &mut last).await;
    let after = [&f.rail, &f.todos, &f.pads, &f.messages].map(|s| s.reads());
    assert!(after[0] > before[0], "the changed Rail is read");
    assert_eq!(
        [after[1], after[2], after[3]],
        [before[1], before[2], before[3]]
    );
    let mut told = || {
        std::iter::from_fn(|| events.try_recv().ok())
            .filter(|e| matches!(e.data, contracts::EventData::RailNodesChanged(_)))
            .count()
    };
    assert_eq!(told(), 1, "the change is told once");
    f.state(&tell, &mut last).await;
    assert_eq!(told(), 0, "an unchanged pass tells nothing");
}

#[tokio::test]
async fn oc8734c_a_change_without_an_event_is_found() {
    let f = fixture();
    let (mut facts, mut last) = (Facts::default(), None);
    f.digest(&mut facts, &mut last).await;
    let read = f.reads();
    // The write sends no event: the Bus is never told, as when a Daemon missed it.
    f.pads.write(pad("late"));
    f.digest(&mut facts, &mut last).await;
    assert!(f.reads() > read);
    assert!(last.unwrap().pads().iter().any(|pad| pad.name == "late"));
}
