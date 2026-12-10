//! B41 to B44, B56a to B56c: the Daemon decides from `agent.status` Events when an Agent's Wake
//! request holds, fires it as one Message, sets at most one timer for the earliest open request's
//! deadline, and sends a parent the note of a child that fails or needs the user (B43). Requests
//! live in `project.db`, so a restart decides them again from the Event log and due times.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use contracts::agent::{DigestEntry, NodeKind, RailNode, WakeParams, Woken};
use contracts::{Actor, ActorKind, Event, EventData, Kind};
use rpc::{Bus, RpcError, code};
use tokio::sync::broadcast::error::RecvError;

use crate::digest::Reader;

/// `WakeParams` whose `ids` and `within` were checked while parsing.
#[derive(serde::Deserialize)]
#[serde(try_from = "WakeParams")]
struct WakeRequest(WakeParams);

impl TryFrom<WakeParams> for WakeRequest {
    type Error = &'static str;

    fn try_from(params: WakeParams) -> Result<Self, Self::Error> {
        if params.ids.is_empty() || params.ids.len() > 20 {
            return Err("ids must name 1 to 20 Agents");
        }
        if let Some(within) = params.within
            && !(messages::wake::MIN_WITHIN_MIN..=messages::wake::MAX_WITHIN_MIN).contains(&within)
        {
            return Err("within must be 1 to 1440 minutes");
        }
        Ok(Self(params))
    }
}

pub(super) fn parse_request(params: serde_json::Value) -> Result<WakeParams, RpcError> {
    Ok(rpc::params::<WakeRequest>(params)?.0)
}

/// What the deciding task remembers between Events: serialised by its lock, so a registration and a
/// live Event never decide one request at once.
#[derive(Default)]
pub struct Gate {
    /// The Kind each Agent had at its last Event, to see a change into `error` or `needs-you`.
    kinds: HashMap<String, Kind>,
    /// B56b: the earliest due time the single timer is currently armed for, `None` when no timer exists.
    armed_due: Option<i64>,
}

/// A request that fired: its waiter and the Agents it named.
struct Fired {
    waiter: String,
    ids: Vec<String>,
}

enum WakeStep {
    Due,
    Notified,
    Event(Result<Event, RecvError>),
}

#[derive(Clone)]
pub struct Waker {
    pub agents: Arc<agents::Agents>,
    pub reader: Reader,
    pub messages: Arc<messages::Messages>,
    pub digests: Arc<messages::digest::Seen>,
    pub bus: Bus,
    pub gate: Arc<tokio::sync::Mutex<Gate>>,
    pub notify: Arc<tokio::sync::Notify>,
    pub clock_file: Option<PathBuf>,
    pub todos: Arc<todos::Todos>,
    pub ctx: Arc<rpc::Ctx>,
}

pub(crate) fn is_agent(node: &RailNode) -> bool {
    match node.kind() {
        NodeKind::Group | NodeKind::Extension => false,
        NodeKind::Agent => true,
        NodeKind::Workstream => node.attempt().is_some(),
    }
}

fn kind_of(nodes: &[RailNode], id: &str) -> Option<Kind> {
    nodes
        .iter()
        .find(|node| node.id == id && is_agent(node))
        .and_then(|node| node.status().map(|status| status.kind))
}

fn label_of(nodes: &[RailNode], id: &str) -> Option<String> {
    nodes
        .iter()
        .find(|node| node.id == id && is_agent(node))
        .and_then(|node| node.status().map(|status| status.label.clone()))
}

/// B56b: whole minutes `id` has stayed in its current Kind at `now` (`0` below a minute).
fn minutes_in_kind(nodes: &[RailNode], id: &str, now: i64) -> u64 {
    let Some(since) = nodes
        .iter()
        .find(|node| node.id == id && is_agent(node))
        .and_then(|node| node.status().map(|status| status.since))
    else {
        return 0;
    };
    u64::try_from(now.saturating_sub(since).max(0) / 60_000).unwrap_or(0)
}

/// B48(a), DCL3e: "already working", then the first label that names what a hold waits on.
fn why_working(labels: Vec<String>) -> String {
    match labels.iter().find(|label| label.starts_with("waiting on ")) {
        Some(label) => format!("already working, {label}"),
        None => "already working".to_owned(),
    }
}

impl Waker {
    /// B41: `agent.wake`. Saves the request, decides it at once, and answers `{id, fired}`.
    pub async fn ask(&self, caller: &Actor, params: WakeParams) -> Result<Woken, RpcError> {
        if caller.kind != ActorKind::Agent {
            return Err(RpcError::forbidden("only an Agent may ask to be woken"));
        }
        let WakeParams { ids, any, within } = WakeRequest::try_from(params)
            .map_err(|message| RpcError::new(code::INVALID_PARAMS, message))?
            .0;
        let mut seen = std::collections::HashSet::new();
        if let Some(repeated) = ids.iter().find(|id| !seen.insert(id.as_str())) {
            return Err(RpcError::new(
                code::INVALID_PARAMS,
                format!("{} is named twice", self.agents.rail_name(repeated)?),
            ));
        }
        if ids.contains(&caller.id) {
            return Err(RpcError::new(
                code::INVALID_PARAMS,
                "an Agent cannot wait on itself",
            ));
        }
        let mut gate = self.gate.lock().await;
        // The head is read before the Rail, so a finish between the two is replayed below.
        let head = self.bus.subscribe_after(Default::default())?.head();
        let nodes = self.reader.rail().await?;
        if ids.iter().any(|id| kind_of(&nodes, id).is_none()) {
            return Err(RpcError::not_found("an Agent that is gone"));
        }
        let present: Vec<String> = ids
            .iter()
            .filter(|id| kind_of(&nodes, id).is_some_and(messages::wake::finished))
            .cloned()
            .collect();
        let wake = self.messages.save_wake(
            &caller.id,
            &ids,
            any.unwrap_or(false),
            &present,
            head,
            within,
        )?;
        let id = wake.id;
        let replay = self.replay(&wake);
        self.decide(&mut gate, wake, &replay, &nodes).await;
        let fired = self.messages.wake(id)?.is_none();
        drop(gate);
        if !fired {
            self.notify.notify_one();
        }
        // B48(a): the one reason a request is saved and waits.
        let why = (!fired)
            .then(|| why_working(ids.iter().filter_map(|id| label_of(&nodes, id)).collect()));
        Ok(Woken { id, fired, why })
    }

    /// B44: the saved Events a request has not yet been decided on; none when the log no longer
    /// keeps them, so the present Kinds decide.
    fn replay(&self, wake: &messages::wake::Wake) -> Vec<Event> {
        match self.bus.saved_after(wake.seen) {
            Ok((events, _)) => events,
            Err(err) if err.code == code::EVENTS_EXPIRED => Vec::new(),
            Err(err) => {
                log::warn!("rupd: wake: the event log was not read: {}", err);
                Vec::new()
            }
        }
    }

    /// Decides `wake` from `events`, in order, and the Kinds in `nodes`: records what finished, and
    /// fires the request when it holds. Returns what fired.
    async fn decide(
        &self,
        _gate: &mut Gate,
        mut wake: messages::wake::Wake,
        events: &[Event],
        nodes: &[RailNode],
    ) -> Option<Fired> {
        let before = (wake.finished.clone(), wake.seen);
        for event in events {
            if let Some(seq) = event.seq {
                wake.seen = wake.seen.max(seq);
            }
            if let EventData::AgentStatus(status) = &event.data
                && wake.ids.contains(&status.id)
                && messages::wake::finished(status.status.kind)
                && !wake.finished.contains(&status.id)
            {
                wake.finished.push(status.id.clone());
            }
        }
        for id in wake.ids.clone() {
            // B41(c): an Agent that is gone counts as finished, with Kind `done`.
            let finished = kind_of(nodes, &id).is_none_or(messages::wake::finished);
            if finished && !wake.finished.contains(&id) {
                wake.finished.push(id);
            }
        }
        if !wake.holds() {
            if (wake.finished.clone(), wake.seen) != before
                && let Err(err) = self.messages.keep_wake(wake.id, &wake.finished, wake.seen)
            {
                log::warn!("rupd: wake: not kept: {}", err);
            }
            return None;
        }
        if kind_of(nodes, &wake.waiter) == Some(Kind::Done) {
            if (wake.finished.clone(), wake.seen) != before {
                let _ = self.messages.keep_wake(wake.id, &wake.finished, wake.seen);
            }
            return None;
        }
        let state = match self.reader.load_state().await {
            Ok(state) => state,
            Err(err) => {
                log::warn!("rupd: wake: not fired: {err}");
                return None;
            }
        };
        let entries: Result<Vec<DigestEntry>, _> =
            wake.ids.iter().map(|id| self.entry(id, &state)).collect();
        let entries = match entries {
            Ok(entries) => entries,
            Err(err) => {
                log::warn!("rupd: wake: not fired: {err}");
                return None;
            }
        };
        // DTC3: the change that finished these Agents is a digest the waiter gets in the Message
        // this request fires, not in a second turn after it, so it is stored before the request is.
        self.messages
            .push_changes_state(&self.digests, &state)
            .await;
        let body = messages::wake::note_body(&entries);
        match self
            .messages
            .fire_wake(wake.id, &wake.waiter, wake.ids.clone(), body)
            .await
        {
            Ok(true) => Some(Fired {
                waiter: wake.waiter,
                ids: wake.ids,
            }),
            Ok(false) => None,
            Err(err) => {
                log::warn!("rupd: wake: not fired: {}", err);
                None
            }
        }
    }

    fn entry(
        &self,
        id: &str,
        state: &messages::digest::DigestState,
    ) -> Result<DigestEntry, RpcError> {
        if let Some(entry) = self.digests.entry_of_state(id, state, false) {
            return Ok(entry);
        }
        Ok(DigestEntry {
            name: self.agents.rail_name(id)?,
            kind: Kind::Done,
            last: String::new(),
            todos: 0,
            link: None,
            pads: Vec::new(),
        })
    }

    /// B56b: fires `wake` as a deadline note in the one atomic write of B42.
    /// Returns `true` when the request left the open table; `false` when it stayed open and
    /// should be deferred until a later event.
    async fn fire_deadline(
        &self,
        _gate: &mut Gate,
        wake: messages::wake::Wake,
        nodes: &[RailNode],
        now: i64,
    ) -> bool {
        if !nodes.iter().any(|node| node.id == wake.waiter) {
            if let Err(err) = self.messages.drop_wakes_of(&wake.waiter) {
                log::warn!("rupd: wake: not dropped: {err}");
                return false;
            }
            return true;
        }
        if kind_of(nodes, &wake.waiter) == Some(Kind::Done) {
            return false;
        }
        let state = match self.reader.load_state().await {
            Ok(state) => state,
            Err(err) => {
                log::warn!("rupd: wake: deadline not fired: {err}");
                return false;
            }
        };
        let entries: Result<Vec<(DigestEntry, u64)>, RpcError> = wake
            .ids
            .iter()
            .map(|id| Ok((self.entry(id, &state)?, minutes_in_kind(nodes, id, now))))
            .collect();
        let entries = match entries {
            Ok(entries) => entries,
            Err(err) => {
                log::warn!("rupd: wake: deadline not fired: {err}");
                return false;
            }
        };
        let body = messages::wake::deadline_body(&entries);
        match self
            .messages
            .fire_wake(wake.id, &wake.waiter, wake.ids, body)
            .await
        {
            Ok(_) => true,
            Err(err) => {
                log::warn!("rupd: wake: deadline not fired: {err}");
                false
            }
        }
    }

    async fn fire_due(&self, deferred: &mut HashSet<u32>) {
        let mut gate = self.gate.lock().await;
        let Ok(nodes) = self.reader.rail().await else {
            return;
        };
        let now = self.messages.now_ms();
        self.fire_kills(&nodes, now).await;
        let wakes = self.messages.wakes().unwrap_or_default();
        for wake in wakes {
            let id = wake.id;
            if deferred.contains(&id) || wake.due_at.is_none_or(|due| due > now) {
                continue;
            }
            if !self.fire_deadline(&mut gate, wake, &nodes, now).await {
                deferred.insert(id);
            }
        }
    }

    fn earliest_due(&self, deferred: &HashSet<u32>) -> Option<i64> {
        let wake = self.messages.wakes().ok().and_then(|wakes| {
            wakes
                .into_iter()
                .filter(|wake| !deferred.contains(&wake.id))
                .filter_map(|wake| wake.due_at)
                .min()
        });
        [wake, self.earliest_kill()].into_iter().flatten().min()
    }

    /// T9432c: the start of the earliest unfired `kill_on` of an open Todo, on the Daemon's clock.
    fn earliest_kill(&self) -> Option<i64> {
        self.todos
            .unfired_kills()
            .ok()?
            .iter()
            .filter_map(|kill| crate::kill::starts_at(&kill.kill_on))
            .min()
    }

    /// T9432b: each unfired kill date that has begun fires once: a note to an owner that is an
    /// Agent on the Rail, else an unread comment by the Daemon that Needs you lists.
    async fn fire_kills(&self, nodes: &[RailNode], now: i64) {
        let Ok(kills) = self.todos.unfired_kills() else {
            return;
        };
        for kill in kills {
            if crate::kill::starts_at(&kill.kill_on).is_none_or(|start| start > now) {
                continue;
            }
            let agent = kill
                .owner
                .as_ref()
                .filter(|owner| owner.kind == ActorKind::Agent)
                .filter(|owner| {
                    nodes
                        .iter()
                        .any(|node| node.id == owner.id && is_agent(node))
                });
            let fired = match agent {
                None => self.todos.fire_kill_for_user(&self.ctx, &kill),
                Some(owner) => match self.todos.mark_kill_fired(kill.id, &kill.kill_on) {
                    Ok(true) => self
                        .reader
                        .call::<contracts::message::Message>(
                            "message",
                            "message.send",
                            serde_json::json!({"to": owner.id, "kind": "note", "body": kill.body()}),
                            Actor::daemon(),
                        )
                        .await
                        .map(|_| true),
                    other => other,
                },
            };
            if let Err(err) = fired {
                log::warn!("rupd: kill date of todo {} not fired: {}", kill.id, err);
            }
        }
    }

    async fn set_armed(&self, due: Option<i64>) {
        self.gate.lock().await.armed_due = due;
    }

    #[cfg(test)]
    async fn armed_due(&self) -> Option<i64> {
        self.gate.lock().await.armed_due
    }

    /// B44, B56c: decides every open request again, from the log and present Kinds first (B56c(d)),
    /// then fires any remaining overdue request as a deadline note once without a wait (B56c(b)).
    async fn recover(&self, deferred: &mut HashSet<u32>) {
        let wakes = match self.messages.wakes() {
            Ok(wakes) => wakes,
            Err(err) => {
                log::warn!("rupd: wake: requests not read: {}", err);
                return;
            }
        };
        if wakes.is_empty() {
            return;
        }
        let Ok(nodes) = self.reader.rail().await else {
            return;
        };
        let mut gate = self.gate.lock().await;
        let now = self.messages.now_ms();
        for wake in wakes {
            let id = wake.id;
            let due_at = wake.due_at;
            let replay = self.replay(&wake);
            if self
                .decide(&mut gate, wake, &replay, &nodes)
                .await
                .is_some()
            {
                continue;
            }
            if due_at.is_none()
                && let Err(err) = self.messages.assign_missing_due(id)
            {
                log::warn!("rupd: wake: due time not set: {err}");
            }
            if due_at.is_some_and(|due| due <= now)
                && let Ok(Some(still_open)) = self.messages.wake(id)
                && !self.fire_deadline(&mut gate, still_open, &nodes, now).await
            {
                deferred.insert(id);
            }
        }
    }

    /// One live Event: decide each request it can move, end the requests of an Agent that ended
    /// (B41(f)), and send a parent the note of a child in `error` or `needs-you` (B43).
    async fn live(&self, event: Event) {
        let status = match &event.data {
            EventData::AgentStatus(status) => Some(status),
            EventData::RailChanged | EventData::RailNodesChanged(_) => None,
            _ => return,
        };
        let mut gate = self.gate.lock().await;
        let wakes = self.messages.wakes().unwrap_or_default();
        let attention_due = status.is_some_and(|status| {
            let previous = gate.kinds.insert(status.id.clone(), status.status.kind);
            previous != Some(status.status.kind)
                && matches!(status.status.kind, Kind::Error | Kind::NeedsYou)
        });
        if wakes.is_empty() && !attention_due {
            return;
        }
        let Ok(nodes) = self.reader.rail().await else {
            return;
        };
        let mut fired = Vec::new();
        for wake in wakes {
            // B41(f): a removed waiter ends its requests. One that stopped keeps them, unfired,
            // since a resume of it (B36) is the same Agent; nothing is sent to a `done` Agent.
            if kind_of(&nodes, &wake.waiter).is_none() {
                if let Err(err) = self.messages.drop_wakes_of(&wake.waiter) {
                    log::warn!("rupd: wake: not dropped: {}", err);
                }
                continue;
            }
            fired.extend(
                self.decide(&mut gate, wake, std::slice::from_ref(&event), &nodes)
                    .await,
            );
        }
        if !attention_due {
            return;
        }
        let Some(status) = status else { return };
        let Some(child) = nodes.iter().find(|node| node.id == status.id) else {
            return;
        };
        // A7494b: a nested Mode asks the user, never its parent, so no push reaches the parent.
        if child.mode_prompt().is_some() {
            return;
        }
        let Some(parent) = child.parent.clone() else {
            return;
        };
        let told_by_wake = fired
            .iter()
            .any(|f| f.waiter == parent && f.ids.contains(&status.id));
        if told_by_wake || !nodes.iter().any(|node| node.id == parent && is_agent(node)) {
            return;
        }
        let Ok(state) = self.reader.load_state().await else {
            return;
        };
        if let Some(entry) = self.digests.entry_of_state(&status.id, &state, true)
            && !self
                .digests
                .repeats_last_note(&parent, &status.id, status.status.kind)
            && let Err(err) = self.messages.note_attention(&parent, &entry).await
        {
            log::warn!("rupd: wake: note to {parent} not sent: {}", err);
        }
    }

    async fn wait_until(&self, wait: Duration, events: &mut rpc::Live) -> WakeStep {
        let sleep = tokio::time::sleep(wait);
        tokio::pin!(sleep);
        tokio::select! {
            () = &mut sleep => WakeStep::Due,
            () = self.notify.notified() => WakeStep::Notified,
            got = events.recv() => WakeStep::Event(got),
        }
    }

    async fn wait_event(&self, events: &mut rpc::Live) -> WakeStep {
        tokio::select! {
            () = self.notify.notified() => WakeStep::Notified,
            got = events.recv() => WakeStep::Event(got),
        }
    }

    /// Runs until the Bus closes, holding at most one timer for the earliest open deadline (B56b).
    pub async fn run(self, mut events: rpc::Live) {
        if let Ok(nodes) = self.reader.rail().await {
            let mut gate = self.gate.lock().await;
            for node in nodes.iter().filter(|node| is_agent(node)) {
                if let Some(status) = &node.status() {
                    gate.kinds.insert(node.id.clone(), status.kind);
                }
            }
        }
        let _clock_watch = self.clock_file.as_ref().map(|path| {
            let notify = Arc::clone(&self.notify);
            let dir = path
                .parent()
                .filter(|dir| !dir.as_os_str().is_empty())
                .unwrap_or(std::path::Path::new("."));
            agents::file_stream::shared().register(
                dir,
                agents::file_stream::Scope::Folder,
                move |_| {
                    notify.notify_one();
                },
            )
        });
        let mut deferred = HashSet::new();
        self.recover(&mut deferred).await;
        loop {
            let step = match self.earliest_due(&deferred) {
                Some(due) => {
                    let now = self.messages.now_ms();
                    if due <= now {
                        self.set_armed(None).await;
                        self.fire_due(&mut deferred).await;
                        continue;
                    }
                    let wait = Duration::from_millis(
                        due.saturating_sub(now).clamp(0, i64::MAX / 4) as u64,
                    );
                    self.set_armed(Some(due)).await;
                    self.wait_until(wait, &mut events).await
                }
                None => {
                    self.set_armed(None).await;
                    self.wait_event(&mut events).await
                }
            };
            match step {
                WakeStep::Due => {
                    self.set_armed(None).await;
                    self.fire_due(&mut deferred).await;
                }
                WakeStep::Notified => {
                    deferred.clear();
                }
                WakeStep::Event(got) => {
                    deferred.clear();
                    match got {
                        Ok(event) => self.live(event).await,
                        Err(RecvError::Lagged(_)) => self.recover(&mut deferred).await,
                        Err(RecvError::Closed) => {
                            self.set_armed(None).await;
                            return;
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn c6629b_a_bad_wake_ids_list_fails_to_parse() {
        let ids = |n: usize| serde_json::json!({"ids": (0..n).map(|i| i.to_string()).collect::<Vec<_>>()});
        for bad in [0, 21] {
            let err = super::parse_request(ids(bad)).unwrap_err();
            assert_eq!(err.code, rpc::code::INVALID_PARAMS);
            assert!(err.message.contains("ids must name 1 to 20 Agents"));
        }
        for good in [1, 20] {
            assert_eq!(super::parse_request(ids(good)).unwrap().ids.len(), good);
        }
    }

    #[test]
    fn dcl3e_wake_why_carries_the_hold_label() {
        let labels = vec!["working".to_owned(), "waiting on `npm test`".to_owned()];
        assert_eq!(
            why_working(labels),
            "already working, waiting on `npm test`"
        );
        assert_eq!(why_working(vec!["working".into()]), "already working");
    }

    async fn settle() {
        for _ in 0..16 {
            tokio::task::yield_now().await;
        }
    }

    fn working_node(id: &str, name: &str, since: i64) -> RailNode {
        serde_json::from_value(serde_json::json!({
            "id": id, "kind": "agent", "name": name, "parent": null, "order": 0,
            "status": { "kind": "working", "label": "working", "since": since, "finished": "0" },
            "attempt": "1", "status_revision": "1",
            "terminal_id": format!("t-{id}"), "worktree": null, "can_resume": false, "yolo": false,
            "channel": null, "stray": [], "model": null, "effort": null, "work": null, "auto": false
        }))
        .unwrap()
    }

    #[tokio::test(start_paused = true)]
    async fn b56b_one_timer_serves_the_earliest_request() {
        let dir = tempfile::tempdir().unwrap();
        let origin = tokio::time::Instant::now();
        let base_ms: i64 = 1_000_000;
        let clock: messages::Clock =
            Arc::new(move || base_ms + origin.elapsed().as_millis() as i64);
        let (daemon, _watchers, state, messages) =
            crate::test_support::reply_daemon_with(dir.path(), false, clock, Arc::new(|_| Ok(())));
        {
            let mut nodes = state.nodes.lock();
            nodes.clear();
            nodes.push(working_node("1", "waiter", base_ms));
            nodes.push(working_node("2", "alpha", base_ms));
            nodes.push(working_node("3", "beta", base_ms));
            nodes.push(working_node("4", "gamma", base_ms));
        }
        let waker = Waker {
            agents: Arc::clone(&daemon.agents),
            reader: daemon.reader(),
            messages: Arc::clone(&messages),
            digests: Arc::clone(&daemon.digests),
            bus: daemon.bus.clone(),
            gate: Arc::clone(&daemon.wake_gate),
            notify: Arc::clone(&daemon.wake_notify),
            clock_file: None,
            todos: Arc::clone(&daemon.todos),
            ctx: Arc::new(daemon.ctx(Actor::daemon())),
        };
        let task = tokio::spawn(waker.clone().run(daemon.bus.subscribe()));
        settle().await;
        assert_eq!(
            waker.armed_due().await,
            None,
            "no timer with no open request"
        );

        let waiter = Actor {
            kind: ActorKind::Agent,
            id: "1".into(),
            parent: None,
        };
        // Three requests added out of due-time order: 10m, then earlier 3m, then middle 6m.
        let r10 = waker
            .ask(
                &waiter,
                WakeParams {
                    ids: vec!["2".into()],
                    any: None,
                    within: Some(10),
                },
            )
            .await
            .unwrap();
        assert!(!r10.fired);
        settle().await;
        assert_eq!(waker.armed_due().await, Some(base_ms + 10 * 60_000));

        let r3 = waker
            .ask(
                &waiter,
                WakeParams {
                    ids: vec!["3".into()],
                    any: None,
                    within: Some(3),
                },
            )
            .await
            .unwrap();
        assert!(!r3.fired);
        settle().await;
        assert_eq!(
            waker.armed_due().await,
            Some(base_ms + 3 * 60_000),
            "earlier request re-arms the single timer"
        );

        let r6 = waker
            .ask(
                &waiter,
                WakeParams {
                    ids: vec!["4".into()],
                    any: None,
                    within: Some(6),
                },
            )
            .await
            .unwrap();
        assert!(!r6.fired);
        settle().await;
        assert_eq!(
            waker.armed_due().await,
            Some(base_ms + 3 * 60_000),
            "later request leaves the earliest timer intact"
        );

        // First deadline (3m) fires and re-arms for 6m.
        tokio::time::advance(Duration::from_secs(3 * 60)).await;
        settle().await;
        assert_eq!(messages.wakes().unwrap().len(), 2);
        assert_eq!(waker.armed_due().await, Some(base_ms + 6 * 60_000));

        // Second deadline (6m) fires and re-arms for 10m.
        tokio::time::advance(Duration::from_secs(3 * 60)).await;
        settle().await;
        assert_eq!(messages.wakes().unwrap().len(), 1);
        assert_eq!(waker.armed_due().await, Some(base_ms + 10 * 60_000));

        // Third deadline (10m) fires; no open requests remain, so no timer exists.
        tokio::time::advance(Duration::from_secs(4 * 60)).await;
        settle().await;
        assert!(messages.wakes().unwrap().is_empty());
        assert_eq!(waker.armed_due().await, None);

        // Dropping a waiter re-arms the single timer back to None (B41(f)).
        waker
            .ask(
                &waiter,
                WakeParams {
                    ids: vec!["2".into()],
                    any: None,
                    within: Some(5),
                },
            )
            .await
            .unwrap();
        settle().await;
        assert!(waker.armed_due().await.is_some());
        state.nodes.lock().retain(|n| n.id != "1");
        daemon.bus.emit(Actor::daemon(), EventData::RailChanged);
        settle().await;
        assert!(messages.wakes().unwrap().is_empty());
        assert_eq!(waker.armed_due().await, None);

        task.abort();
    }

    #[tokio::test(start_paused = true)]
    async fn t9432c_one_timer_serves_wake_requests_and_kill_dates() {
        let dir = tempfile::tempdir().unwrap();
        let origin = tokio::time::Instant::now();
        let day = crate::kill::starts_at("2030-01-02").unwrap();
        let base_ms = day - 3_600_000;
        let clock: messages::Clock =
            Arc::new(move || base_ms + origin.elapsed().as_millis() as i64);
        let (daemon, _watchers, state, messages) =
            crate::test_support::reply_daemon_with(dir.path(), false, clock, Arc::new(|_| Ok(())));
        {
            let mut nodes = state.nodes.lock();
            nodes.clear();
            nodes.push(working_node("1", "waiter", base_ms));
            nodes.push(working_node("2", "alpha", base_ms));
        }
        let waker = Waker {
            agents: Arc::clone(&daemon.agents),
            reader: daemon.reader(),
            messages: Arc::clone(&messages),
            digests: Arc::clone(&daemon.digests),
            bus: daemon.bus.clone(),
            gate: Arc::clone(&daemon.wake_gate),
            notify: Arc::clone(&daemon.wake_notify),
            clock_file: None,
            todos: Arc::clone(&daemon.todos),
            ctx: Arc::new(daemon.ctx(Actor::daemon())),
        };
        let task = tokio::spawn(waker.clone().run(daemon.bus.subscribe()));
        settle().await;
        assert_eq!(waker.armed_due().await, None, "nothing open, no timer");

        let call = |method: &'static str, params: serde_json::Value| {
            let reader = daemon.reader();
            async move {
                reader
                    .call::<serde_json::Value>("todo", method, params, Actor::daemon())
                    .await
                    .unwrap()
            }
        };
        let later = call(
            "todo.create",
            serde_json::json!({"title": "later", "kill_on": "2030-01-04"}),
        )
        .await;
        settle().await;
        let jan4 = crate::kill::starts_at("2030-01-04").unwrap();
        assert_eq!(waker.armed_due().await, Some(jan4));
        let sooner = call(
            "todo.create",
            serde_json::json!({"title": "sooner", "kill_on": "2030-01-03"}),
        )
        .await;
        settle().await;
        let jan3 = crate::kill::starts_at("2030-01-03").unwrap();
        assert_eq!(
            waker.armed_due().await,
            Some(jan3),
            "an earlier date re-arms the one timer"
        );

        let waiter = Actor {
            kind: ActorKind::Agent,
            id: "1".into(),
            parent: None,
        };
        waker
            .ask(
                &waiter,
                WakeParams {
                    ids: vec!["2".into()],
                    any: None,
                    within: Some(10),
                },
            )
            .await
            .unwrap();
        settle().await;
        assert_eq!(
            waker.armed_due().await,
            Some(base_ms + 10 * 60_000),
            "a request due before every date is the one timer"
        );
        tokio::time::advance(Duration::from_secs(11 * 60)).await;
        settle().await;
        assert!(messages.wakes().unwrap().is_empty());
        assert_eq!(waker.armed_due().await, Some(jan3), "re-armed for the date");

        call(
            "todo.update",
            serde_json::json!({"id": sooner["id"], "kill_on": "2030-01-05"}),
        )
        .await;
        settle().await;
        assert_eq!(
            waker.armed_due().await,
            Some(jan4),
            "an update that moves the earliest date sets the timer again"
        );
        call("todo.complete", serde_json::json!({"id": later["id"]})).await;
        settle().await;
        assert_eq!(
            waker.armed_due().await,
            Some(crate::kill::starts_at("2030-01-05").unwrap()),
            "completing the earliest Todo sets the timer again"
        );
        call(
            "todo.delete",
            serde_json::json!({"operation": "t9432c", "ids": [sooner["id"]]}),
        )
        .await;
        settle().await;
        assert_eq!(waker.armed_due().await, None, "no date left, no timer");

        let last = call(
            "todo.create",
            serde_json::json!({"title": "last", "kill_on": "2030-01-03"}),
        )
        .await;
        settle().await;
        tokio::time::advance(Duration::from_secs(25 * 3_600)).await;
        settle().await;
        assert_eq!(waker.armed_due().await, None, "a firing leaves no timer");
        assert!(daemon.todos.unfired_kills().unwrap().is_empty());
        assert_eq!(last["kill_on"], "2030-01-03");

        task.abort();
    }
}
