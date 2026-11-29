//! HU4: an Extension granted `todos.own` hears, in a `todo` frame, when it gets, loses or is
//! answered on a Todo it owns, and a loss ends the Agents it started for that Todo.

use contracts::Actor;
use contracts::extension::{ToExtension, TodoEvent};
use serde_json::json;
use todos::Lease;

use super::Host;
use super::child::Child;
use super::node::node_id;
use crate::Daemon;

impl Host {
    /// Writes `event` to the Extension that is `actor`, when it is granted `todos.own` and live.
    async fn tell(
        &self,
        actor: &Actor,
        todo: u32,
        hold: u64,
        event: TodoEvent,
        answer: Option<String>,
    ) {
        if !self.may_own_todos(&actor.id) {
            return;
        }
        let frame = ToExtension::Todo {
            id: todo,
            hold,
            event,
            answer,
        };
        let child = self.state.lock().loaded.iter().find_map(|(dir, loaded)| {
            (node_id(dir) == actor.id)
                .then(|| loaded.live.clone())
                .flatten()
        });
        match child {
            Some(child) if child.send(&frame).await.is_ok() => {}
            _ => self.unheard.lock().push((actor.id.clone(), frame)),
        }
    }

    /// Sends what an Extension missed while it was not running, once `dir` runs as `child`.
    pub(super) async fn tell_unheard(&self, dir: &str, child: &Child) {
        let actor = node_id(dir);
        let missed: Vec<ToExtension> = {
            let mut unheard = self.unheard.lock();
            let (mine, rest) = unheard.drain(..).partition(|(id, _)| *id == actor);
            *unheard = rest;
            mine.into_iter().map(|(_, frame)| frame).collect()
        };
        for frame in missed {
            let _ = child.send(&frame).await;
        }
    }

    /// The Extension `holder` lost `todo`: it hears `event`, and the Agents it started for the
    /// Todo stop.
    pub(super) async fn lost(
        &self,
        daemon: &Daemon,
        holder: &Actor,
        todo: u32,
        hold: u64,
        event: TodoEvent,
    ) {
        self.tell(holder, todo, hold, event, None).await;
        let agents: Vec<String> = {
            let mut runs = self.todo_agents.lock();
            let (gone, kept) = runs.drain(..).partition(|(t, dir, _)| {
                *t == todo && node_id(dir) == holder.id
            });
            *runs = kept;
            gone.into_iter().map(|(_, _, agent)| agent).collect()
        };
        let Some(agent) = daemon.modules.get("agent") else {
            return;
        };
        let ctx = daemon.ctx(Actor::daemon());
        for id in agents {
            if let Err(err) = agent.call(&ctx, "agent.stop", json!({ "id": id })).await {
                eprintln!("extension agent {id} not stopped: {err}");
            }
        }
    }

    /// `todo.assign` ran as `by`: `before` is the lease the Todo had. The Extension that held it
    /// hears `taken` unless it made the change itself; the one now holding it hears `owned`.
    pub(crate) async fn owner_changed(
        &self,
        daemon: &Daemon,
        todo: u32,
        before: Option<Lease>,
        by: &Actor,
    ) {
        let after = daemon.todos.lease(todo).ok().flatten();
        let before_hold = before.as_ref().map(|lease| lease.hold);
        if let Some(old) = before
            .as_ref()
            .filter(|old| old.holder.id != by.id && after.as_ref().map(|l| l.hold) != Some(old.hold))
        {
            self.lost(daemon, &old.holder, todo, old.hold, TodoEvent::Taken)
                .await;
        }
        if let Some(new) = after.filter(|new| Some(new.hold) != before_hold) {
            self.tell(&new.holder, todo, new.hold, TodoEvent::Owned, None)
                .await;
        }
    }

    /// HU5 sends this when the user answers the question of the Extension that holds `todo`.
    #[expect(dead_code, reason = "HU5 sends it; HU4's test drives it")]
    pub(crate) async fn answered(&self, daemon: &Daemon, todo: u32, answer: &str) {
        if let Some(lease) = daemon.todos.lease(todo).ok().flatten() {
            self.tell(
                &lease.holder,
                todo,
                lease.hold,
                TodoEvent::Answered,
                Some(answer.to_owned()),
            )
            .await;
        }
    }
}
