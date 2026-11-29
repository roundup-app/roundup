//! HU4: an Extension granted `todos.own` hears, in a `todo` frame, when it gets, loses or is
//! answered on a Todo it owns, and a loss ends the Agents it started for that Todo.

use contracts::Actor;
use contracts::extension::{ToExtension, TodoEvent};
use serde_json::json;
use todos::Notice;

use super::Host;
use super::child::Child;
use super::node::node_id;
use crate::Daemon;

impl Host {
    /// Writes `notice` to the Extension that holds the Todo, once it runs and is granted
    /// `todos.own`. `taken` and `lapsed` also stop the Agents it started for that Todo.
    pub(super) async fn tell(&self, daemon: &Daemon, notice: Notice) {
        let Notice {
            holder,
            todo,
            hold,
            event,
            answer,
        } = notice;
        if self.may_own_todos(&holder.id) {
            let frame = ToExtension::Todo {
                id: todo,
                hold,
                event,
                answer,
            };
            let child = self.state.lock().loaded.iter().find_map(|(dir, loaded)| {
                (node_id(dir) == holder.id)
                    .then(|| loaded.live.clone())
                    .flatten()
            });
            match child {
                Some(child) if child.send(&frame).await.is_ok() => {}
                _ => self.unheard.lock().push((holder.id.clone(), frame)),
            }
        }
        if matches!(event, TodoEvent::Taken | TodoEvent::Lapsed) {
            self.stop_agents_for(daemon, &holder, todo).await;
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

    /// Stops every Agent `holder` started for `todo`, and no other.
    async fn stop_agents_for(&self, daemon: &Daemon, holder: &Actor, todo: u32) {
        let agents: Vec<String> = {
            let mut runs = self.todo_agents.lock();
            let (gone, kept) = runs
                .drain(..)
                .partition(|(t, dir, _)| *t == todo && node_id(dir) == holder.id);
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
}
