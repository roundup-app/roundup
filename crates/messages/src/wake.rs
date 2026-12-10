//! B41 to B44: the saved Wake requests of Agents, and the one write that fires one. The Daemon
//! decides from `agent.status` Events when a request holds; this module keeps the requests across a
//! restart and turns a pending request into exactly one Message.

use crate::Error;
use contracts::agent::DigestEntry;
use contracts::message::{MessageKind, SendParams};
use contracts::{Actor, Kind};
use rpc::Ctx;

use crate::digest::{cut, kind_word};
use crate::pushes::Payload;
use crate::{Messages, lock};

pub(crate) const PREFIX: &str = "[wake]";
pub const DEFAULT_WITHIN_MIN: u32 = 60;
pub const MIN_WITHIN_MIN: u32 = 1;
pub const MAX_WITHIN_MIN: u32 = 1440;
const MINUTE_MS: i64 = 60_000;
const ENTRY_BYTES: usize = 512;
const OPEN_REQUESTS: u32 = 8;
/// The text of the refusal that tells a firing its request was already fired.
const GONE: &str = "wake request already fired";

/// One open request: `waiter` is told when `ids` finish, all of them or `any_of` the first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wake {
    pub id: u32,
    pub waiter: String,
    pub ids: Vec<String>,
    pub any_of: bool,
    /// The named Agents seen finished since the request, in the order named.
    pub finished: Vec<String>,
    /// The Event number up to which the request was decided (B44).
    pub seen: u64,
    /// B56a: Unix ms on the Daemon's clock when this request fires as a deadline if unfinished.
    pub due_at: Option<i64>,
}

impl Wake {
    /// B41: whether the request holds.
    #[must_use]
    pub fn holds(&self) -> bool {
        if self.any_of {
            !self.finished.is_empty()
        } else {
            self.ids.iter().all(|id| self.finished.contains(id))
        }
    }
}

/// B41: a Kind is finished when the Agent has nothing running for the one who waits. DCL3a: the
/// Adapter reports `Working`, never `Idle`, while background work outlives a Stop, so work still
/// running is already unfinished here.
#[must_use]
pub fn finished(kind: Kind) -> bool {
    matches!(kind, Kind::Idle | Kind::Done | Kind::Error | Kind::NeedsYou)
}

/// B42: the body of a firing: `[wake]`, then one entry for each named Agent in the order named.
#[must_use]
pub fn note_body(entries: &[DigestEntry]) -> String {
    let line = |text: &str| text.replace(['\n', '\r'], " ");
    let mut body = PREFIX.to_owned();
    for entry in entries {
        let text = format!(
            "{} is {}\n  last: {}",
            line(&entry.name),
            kind_word(entry.kind),
            line(&entry.last)
        );
        body.push('\n');
        body.push_str(&cut(&text, ENTRY_BYTES));
    }
    body
}

/// B56b: the body of a deadline firing: `[wake] deadline`, then one entry for each named Agent in
/// the order named, with the whole minutes in that Kind at the firing (`0` below a minute).
#[must_use]
pub fn deadline_body(entries: &[(DigestEntry, u64)]) -> String {
    let line = |text: &str| text.replace(['\n', '\r'], " ");
    let mut body = format!("{PREFIX} deadline");
    for (entry, minutes) in entries {
        let text = format!(
            "{} is {}\n  held: {}m\n  last: {}",
            line(&entry.name),
            kind_word(entry.kind),
            minutes,
            line(&entry.last)
        );
        body.push('\n');
        body.push_str(&cut(&text, ENTRY_BYTES));
    }
    body
}

impl Messages {
    /// Current time on the store's clock, in milliseconds since the Unix epoch.
    #[must_use]
    pub fn now_ms(&self) -> i64 {
        (self.inner.clock)()
    }

    /// B41, B56a: saves a request for `waiter`, due `within` minutes from now (default 60).
    /// Refused with `INVALID_PARAMS` outside 1 to 1440, or `CONFLICT` at the eighth open request.
    pub fn save_wake(
        &self,
        waiter: &str,
        ids: &[String],
        any_of: bool,
        finished: &[String],
        seen: u64,
        within: Option<u32>,
    ) -> Result<Wake, Error> {
        let minutes = within.unwrap_or(DEFAULT_WITHIN_MIN);
        if !(MIN_WITHIN_MIN..=MAX_WITHIN_MIN).contains(&minutes) {
            return Err(Error::invalid_params(format!(
                "within must be {MIN_WITHIN_MIN} to {MAX_WITHIN_MIN} minutes"
            )));
        }
        let due_at = (self.inner.clock)().saturating_add(i64::from(minutes) * MINUTE_MS);
        let store = lock(&self.inner.store);
        if store.count_wakes(waiter)? >= OPEN_REQUESTS {
            return Err(Error::conflict(format!(
                "{waiter} already has {OPEN_REQUESTS} open wake requests"
            )));
        }
        store.insert_wake(waiter, ids, any_of, finished, seen, due_at)
    }

    /// B44: every open request, oldest first.
    pub fn wakes(&self) -> Result<Vec<Wake>, Error> {
        lock(&self.inner.store).wakes()
    }

    /// B56d: gives a request saved before due times existed the default deadline, counted from now.
    pub fn assign_missing_due(&self, id: u32) -> Result<(), Error> {
        let due_at = self
            .now_ms()
            .saturating_add(i64::from(DEFAULT_WITHIN_MIN) * MINUTE_MS);
        lock(&self.inner.store).set_due_if_missing(id, due_at)
    }

    /// B44: the request `id` if it is still open.
    pub fn wake(&self, id: u32) -> Result<Option<Wake>, Error> {
        lock(&self.inner.store).wake(id)
    }

    /// B44: the request `id` has been decided up to Event `seen`, with `finished` seen finished.
    pub fn keep_wake(&self, id: u32, finished: &[String], seen: u64) -> Result<(), Error> {
        lock(&self.inner.store).update_wake(id, finished, seen)
    }

    /// B41(f): `waiter` ended, so its requests are dropped without a note.
    pub fn drop_wakes_of(&self, waiter: &str) -> Result<(), Error> {
        lock(&self.inner.store).delete_wakes_of(waiter)
    }

    /// B42: in one write, removes request `wake` and creates the Message `body` from the Daemon
    /// to `to`, a Wake of `ids`, the Agents it names in the order named. `false` when the request was not open, so nothing was made.
    pub async fn fire_wake(
        &self,
        wake: u32,
        to: &str,
        ids: Vec<String>,
        body: String,
    ) -> Result<bool, Error> {
        let ctx = Ctx {
            actor: Actor::daemon(),
            bus: self.inner.bus.clone(),
            touches: std::sync::Arc::clone(&self.inner.touches),
        };
        let params = SendParams {
            to: to.to_owned(),
            kind: MessageKind::Note,
            body,
            reply_to: None,
        };
        match self
            .send_message_with(&ctx, params, false, Payload::Wake { ids }, Some(wake), None)
            .await
        {
            Ok(_) => Ok(true),
            Err(err) if err.to_string() == GONE => Ok(false),
            Err(err) => Err(err),
        }
    }

    /// B43: tells `parent`, at once and outside B22's caps, that `entry`'s Agent failed or needs
    /// the user. The note is the digest push of that entry (B33).
    pub async fn note_attention(&self, parent: &str, entry: &DigestEntry) -> Result<(), Error> {
        let ctx = Ctx {
            actor: Actor::daemon(),
            bus: self.inner.bus.clone(),
            touches: std::sync::Arc::clone(&self.inner.touches),
        };
        let stands_for = 1 + crate::pushes::take_waiting(&self.inner, parent, &entry.name).await;
        let params = SendParams {
            to: parent.to_owned(),
            kind: MessageKind::Note,
            body: crate::pushes::counted(&crate::digest::push_body(entry), stands_for),
            reply_to: None,
        };
        let payload = Payload::Digest {
            entries: vec![entry.clone()],
            stands_for,
        };
        self.send_message(&ctx, params, false, payload)
            .await
            .map(drop)
    }

    /// B42: inside the write that makes the note, the request goes with it.
    pub(crate) fn fire_inside(&self, store: &crate::store::Store, wake: u32) -> Result<(), Error> {
        if store.delete_wake(wake)? {
            Ok(())
        } else {
            Err(Error::conflict(GONE))
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};

    use async_trait::async_trait;
    use contracts::agent::{DigestEntry, NodeKind};
    use contracts::{Kind, Status};
    use provenance::Touches;
    use rpc::{Bus, Ctx, Module, RpcError};
    use serde_json::Value;

    use super::*;
    use crate::Env;

    struct StaticRail(Vec<contracts::agent::RailNode>);

    #[async_trait]
    impl Module for StaticRail {
        fn namespaces(&self) -> &'static [&'static str] {
            &["agent", "rail"]
        }

        async fn call(&self, _ctx: &Ctx, method: &str, _params: Value) -> Result<Value, RpcError> {
            match method {
                "rail.tree" => Ok(serde_json::to_value(&self.0).unwrap()),
                _ => Err(RpcError::method_not_found(method)),
            }
        }
    }

    fn live_agent(id: &str, kind: Kind) -> contracts::agent::RailNode {
        let mut node = crate::tests::node(
            id,
            NodeKind::Agent,
            false,
            Some(Status {
                kind,
                label: "working".into(),
                since: 0,
                finished: "0".into(),
            }),
        );
        if let Some(door) = node.door_mut() {
            door.attempt = Some(contracts::agent::Ordinal::first());
            door.status_revision = Some(contracts::agent::Ordinal::first());
            door.terminal_id = Some(format!("t-{id}"));
        }
        node
    }

    fn open_messages(
        dir: &std::path::Path,
        clock: Arc<AtomicI64>,
        fail_wake: Arc<AtomicBool>,
    ) -> Messages {
        let rail = Arc::new(StaticRail(vec![
            live_agent("w", Kind::Idle),
            live_agent("c", Kind::Working),
        ]));
        let env = Env {
            touches: Arc::new(Touches::in_memory().unwrap()),
            clock: Arc::new(move || clock.load(Ordering::SeqCst)),
            fault: Arc::new(move |op| {
                if op == "wake" && fail_wake.load(Ordering::SeqCst) {
                    Err(Error::internal("injected fault in wake"))
                } else {
                    Ok(())
                }
            }),
        };
        Messages::open_with(dir, Bus::new(), rail, env).unwrap()
    }

    #[test]
    fn b56a_within_sets_the_due_time_and_60_is_the_default() {
        let dir = tempfile::tempdir().unwrap();
        let clock = Arc::new(AtomicI64::new(10_000));
        let messages = open_messages(
            dir.path(),
            Arc::clone(&clock),
            Arc::new(AtomicBool::new(false)),
        );

        let explicit = messages
            .save_wake("w", &["c".into()], false, &[], 1, Some(5))
            .unwrap();
        assert_eq!(explicit.due_at, Some(10_000 + 5 * MINUTE_MS));

        clock.store(25_000, Ordering::SeqCst);
        let default = messages
            .save_wake("w", &["c".into()], false, &[], 2, None)
            .unwrap();
        assert_eq!(default.due_at, Some(25_000 + 60 * MINUTE_MS));

        let min = messages
            .save_wake("w", &["c".into()], false, &[], 3, Some(1))
            .unwrap();
        assert_eq!(min.due_at, Some(25_000 + MINUTE_MS));

        let max = messages
            .save_wake("w", &["c".into()], false, &[], 4, Some(1440))
            .unwrap();
        assert_eq!(max.due_at, Some(25_000 + 1440 * MINUTE_MS));

        for bad in [0, 1441] {
            let err = messages
                .save_wake("w", &["c".into()], false, &[], 5, Some(bad))
                .unwrap_err();
            assert!(matches!(err, Error::InvalidParams(_)), "{bad}: {err}");
        }
        assert_eq!(messages.wakes().unwrap().len(), 4);
    }

    #[tokio::test]
    async fn b56b_the_deadline_firing_is_the_one_write_of_b42() {
        let dir = tempfile::tempdir().unwrap();
        let clock = Arc::new(AtomicI64::new(1_000));
        let fail = Arc::new(AtomicBool::new(true));
        let messages = open_messages(dir.path(), clock, Arc::clone(&fail));

        let wake = messages
            .save_wake("w", &["c".into()], false, &[], 0, Some(5))
            .unwrap();
        let body = deadline_body(&[(
            DigestEntry {
                name: "alpha".into(),
                kind: Kind::Working,
                last: "building".into(),
                todos: 0,
                link: None,
                pads: Vec::new(),
            },
            7,
        )]);
        assert!(body.starts_with("[wake] deadline\n"), "{body}");
        assert!(
            body.contains("alpha is working\n  held: 7m\n  last: building"),
            "{body}"
        );

        let err = messages
            .fire_wake(wake.id, "w", vec!["c".into()], body.clone())
            .await
            .unwrap_err();
        assert!(err.to_string().contains("injected fault in wake"), "{err}");
        assert!(
            messages.wake(wake.id).unwrap().is_some(),
            "wake stayed open after rollback"
        );
        assert!(
            messages.store().unwrap().list().unwrap().is_empty(),
            "no message created on rollback"
        );

        fail.store(false, Ordering::SeqCst);
        let fired = messages
            .fire_wake(wake.id, "w", vec!["c".into()], body.clone())
            .await
            .unwrap();
        assert!(fired);
        assert!(
            messages.wake(wake.id).unwrap().is_none(),
            "wake removed on commit"
        );
        let saved = messages.store().unwrap().list().unwrap();
        assert_eq!(saved.len(), 1);
        assert_eq!(saved[0].body, body);
        // Firing again finds it gone and creates no second note.
        assert!(
            !messages
                .fire_wake(wake.id, "w", vec!["c".into()], body)
                .await
                .unwrap()
        );
        assert_eq!(messages.store().unwrap().list().unwrap().len(), 1);
    }
}
