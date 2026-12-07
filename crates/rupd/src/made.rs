//! LH19, LH20: what an Agent made for the user to read: its shown Pads and the files
//! it published, read from the records the Pads and publications already keep (no model
//! call), and one `agent.made` event whenever an Agent's list changes.

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use contracts::links::{MAX_MADE, MadeItem, MadeKind};
use contracts::{Actor, ActorKind, Event, EventData};
use rpc::{Bus, RpcError};
use tokio::sync::broadcast::{
    Receiver,
    error::{RecvError, TryRecvError},
};

use crate::deliverables::Publications;

pub(crate) struct Made {
    bus: Bus,
    /// Takes every event from the Bus's start, so a read applies the Pad or publication
    /// event that preceded it before it answers.
    events: parking_lot::Mutex<Receiver<Event>>,
    pads: Arc<pads::Pads>,
    #[cfg(test)]
    full_reads: std::sync::atomic::AtomicUsize,
    publications: Arc<Publications>,
    /// The list the last event kept for each Agent; an Agent with none is absent, and `None`
    /// until `watch` has read the store once.
    seen: parking_lot::Mutex<Option<HashMap<String, Vec<MadeItem>>>>,
}

impl Made {
    pub(crate) fn new(pads: Arc<pads::Pads>, publications: Arc<Publications>, bus: Bus) -> Self {
        Self {
            events: parking_lot::Mutex::new(bus.subscribe()),
            bus,
            #[cfg(test)]
            full_reads: Default::default(),
            pads,
            publications,
            seen: Default::default(),
        }
    }

    /// Every Agent's list: its shown Pads, then its published files, each
    /// in creation order, the oldest dropped past `MAX_MADE`.
    fn lists(&self) -> Result<BTreeMap<String, Vec<MadeItem>>, RpcError> {
        #[cfg(test)]
        self.full_reads
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let mine = |actor: &Actor| (actor.kind == ActorKind::Agent).then(|| actor.id.clone());
        let mut lists: BTreeMap<String, Vec<MadeItem>> = BTreeMap::new();
        let mut pads = self.pads.list_all()?;
        pads.sort_by_key(|pad| pad.incarnation.parse::<i64>().unwrap_or(i64::MAX));
        for pad in pads {
            if pad.visibility != contracts::agent::RailVisibility::Shown {
                continue;
            }
            if let Some(agent) = mine(&pad.creator) {
                lists.entry(agent).or_default().push(MadeItem {
                    kind: MadeKind::Pad,
                    id: pad.name.clone(),
                    title: pad.name,
                });
            }
        }
        for (maker, id, title) in self.publications.made_files()? {
            lists.entry(maker).or_default().push(MadeItem {
                kind: MadeKind::File,
                id,
                title,
            });
        }
        for list in lists.values_mut() {
            let extra = list.len().saturating_sub(MAX_MADE);
            list.drain(..extra);
        }
        Ok(lists)
    }

    /// LH19: what `agent` made as of the last Pad or publication event; the events that
    /// came before this read are applied first.
    pub(crate) fn read(&self, agent: &str) -> Result<Vec<MadeItem>, RpcError> {
        self.sync()?;
        Ok(self
            .seen
            .lock()
            .as_ref()
            .and_then(|kept| kept.get(agent).cloned())
            .unwrap_or_default())
    }

    /// LH20: applies each event waiting; the Agents whose list a Pad or publication event
    /// changed are told once, and `seen` is the list that event kept.
    fn sync(&self) -> Result<(), RpcError> {
        let mut moved = self.seen.lock().is_none();
        {
            let mut events = self.events.lock();
            loop {
                match events.try_recv() {
                    Ok(event) => moved |= Self::moves(&event),
                    Err(TryRecvError::Lagged(_)) => moved = true,
                    Err(_) => break,
                }
            }
        }
        if !moved {
            return Ok(());
        }
        let now: HashMap<_, _> = self.lists()?.into_iter().collect();
        let mut seen = self.seen.lock();
        let first = seen.is_none();
        let before = seen.take().unwrap_or_default();
        let mut changed: Vec<String> = before
            .keys()
            .filter(|agent| !now.contains_key(*agent))
            .cloned()
            .collect();
        changed.extend(
            now.iter()
                .filter(|(agent, list)| before.get(*agent) != Some(*list))
                .map(|(agent, _)| agent.clone()),
        );
        *seen = Some(now);
        drop(seen);
        if !first {
            for id in changed {
                self.bus.emit(
                    Actor::daemon(),
                    EventData::AgentMade(contracts::agent::NodeId { id }),
                );
            }
        }
        Ok(())
    }

    /// LH20: whether an event is a change to a Pad or a publication.
    fn moves(event: &Event) -> bool {
        matches!(
            event.data,
            EventData::PadChanged(_)
                | EventData::PadRenamed { .. }
                | EventData::PadDeleted(_)
                | EventData::DeliverablePublished { .. }
                | EventData::DeliverableChanged
        )
    }

    /// Runs for as long as the Bus lives: each event wakes `sync`, which tells the Agents
    /// whose list a Pad or publication change moved.
    pub(crate) async fn watch(self: Arc<Self>, mut events: Receiver<Event>) {
        loop {
            if let Err(err) = self.sync() {
                eprintln!("agent.made: the lists could not be read: {err:?}");
            }
            match events.recv().await {
                Ok(_) | Err(RecvError::Lagged(_)) => {}
                Err(RecvError::Closed) => return,
            }
        }
    }
}

impl crate::Daemon {
    pub(crate) async fn agent_made(
        &self,
        conn: &mut crate::Conn,
        p: contracts::agent::NodeId,
    ) -> Result<Vec<MadeItem>, RpcError> {
        self.agents.guard_reach(&conn.actor, &p.id, true)?;
        self.made.read(&p.id)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::Ordering::Relaxed;

    use serde_json::json;

    use crate::auto_tests::{call, running_daemon};

    #[tokio::test]
    async fn rc8901b_made_reads_nothing_and_equals_a_full_read() {
        let dir = tempfile::tempdir().unwrap();
        let daemon = running_daemon(dir.path());
        let agent = call(&daemon, "rail.createWorkstream", json!({"name": "a"})).await["id"]
            .as_str()
            .unwrap()
            .to_owned();
        daemon.made.sync().unwrap();
        for index in 0..3 {
            call(
                &daemon,
                "pad.create",
                json!({"name": format!("p{index}"), "text": "x"}),
            )
            .await;
        }
        let reads = daemon.made.full_reads.load(Relaxed);
        for _ in 0..5 {
            let kept = daemon.made.read(&agent).unwrap();
            assert_eq!(
                kept,
                daemon
                    .made
                    .lists()
                    .unwrap()
                    .remove(&agent)
                    .unwrap_or_default()
            );
        }
        assert_eq!(
            daemon.made.full_reads.load(Relaxed) - reads,
            1 + 5,
            "one read for the event that moved the lists, one per comparison above, none per read"
        );
    }

    #[tokio::test]
    async fn rc8901e_seen_is_set_by_the_event_not_the_read() {
        let dir = tempfile::tempdir().unwrap();
        let daemon = running_daemon(dir.path());
        daemon.made.sync().unwrap();
        let before = daemon.made.seen.lock().clone();
        daemon.made.read("nobody").unwrap();
        assert_eq!(*daemon.made.seen.lock(), before);
        assert!(before.is_some(), "the first sync filled the lists");
        call(&daemon, "pad.create", json!({"name": "p", "text": "x"})).await;
        let lists = daemon.made.full_reads.load(Relaxed);
        daemon.made.read("nobody").unwrap();
        assert_eq!(daemon.made.full_reads.load(Relaxed), lists + 1);
    }
}
