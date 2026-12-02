//! H7200: a builder Job takes its caller's place on the Rail, and the caller ends once it runs.

use super::*;
use contracts::agent::Order;

/// Where the builder stands: under `parent`, ahead of the caller's row `before`.
pub(super) struct Takes {
    pub parent: Option<String>,
    pub before: Option<String>,
    /// PU2: the first prompt's `Details`, and the Role the picked-up Agent keeps.
    pub fresh: Option<Fresh>,
}

pub(super) struct Fresh {
    pub details: String,
    pub role: Option<contracts::agent::SpawnRole>,
}

impl Agents {
    /// H7200a: start a Job for `order` whose first prompt names Pad `pad`, in the place of Agent
    /// `ctx.actor`. A Mode (A4452c) stays, so its builder starts as its own root Agent.
    pub async fn start_handoff(
        &self,
        ctx: &Ctx,
        order: Order,
        pad: &str,
    ) -> Result<RailNode, RpcError> {
        let caller = self.shared.node(&ctx.actor.id)?;
        let mode = caller
            .mode_prompt()
            .is_some_and(|prompt| !prompt.trim().is_empty());
        let takes = Takes {
            parent: caller.parent.clone().filter(|_| !mode),
            before: (!mode).then(|| caller.id.clone()),
            fresh: None,
        };
        let params = serde_json::from_value(serde_json::json!({
            "cwd": self.project_dir(),
            "role": "job",
            "order": order,
            "prompt": format!(
                "Read Pad `{pad}` with `pad_read` first: it holds the detail this order leaves out."
            ),
        }))
        .map_err(RpcError::internal)?;
        self.spawn_in(ctx, params, Some(&takes)).await
    }

    /// H7200b: end the Agent that handed off, once its builder runs and it has its reply. Its row
    /// goes with it (A32).
    pub async fn end_caller(&self, actor: Actor, id: &str) -> Result<(), RpcError> {
        self.shared.retire(actor, id).await
    }
}

/// PU2: the most of a pickup note the first prompt carries.
const NOTE_MAX: usize = 32 * 1024;

/// PU1, PU5: the one message that asks Agent `id` for its pickup note.
pub fn note_ask(id: &str) -> String {
    format!(
        "Write your pickup note now: create or rewrite Pad `note-{id}`, in your Workstream, and no \
         other Pad. It has four sections, in this order: `Stopped at` (where you stopped), \
         `Next step` (the exact next step), `Open questions`, and `Decisions` (each decision with \
         why). Start each decision line with `settled` or `working`: mark it `settled` only when \
         the owner's own words in this conversation decided it, and `working` when you assumed it."
    )
}

impl Agents {
    /// PU3: the time on the injected clock, in milliseconds.
    pub fn now(&self) -> i64 {
        (self.shared.clock)()
    }

    /// PU3: `id` is an Agent, not a Door, whose process runs.
    pub fn live_agent(&self, id: &str) -> bool {
        !self.is_door(id)
            && self
                .shared
                .node(id)
                .is_ok_and(|node| node.kind() == NodeKind::Agent)
            && matches!(self.shared.runs().slot(id), Some(Slot::Running(run)) if !run.ended())
    }

    /// CC6: show Agent `id` on the Rail in Kind `error` with `reason`.
    pub fn show_error(&self, id: &str, reason: &str) {
        self.shared
            .show_ci_status(id, contracts::Kind::Error, reason);
    }

    /// PU2: `id` is an exited Agent that is not a Door.
    pub fn pickable(&self, id: &str) -> Result<RailNode, RpcError> {
        let node = self.shared.node(id)?;
        if self.is_door(id) || node.kind() != NodeKind::Agent {
            return Err(RpcError::conflict(format!(
                "{id} is a Door: nothing to pick up"
            )));
        }
        if matches!(self.shared.runs().slot(id), Some(Slot::Running(run)) if !run.ended()) {
            return Err(RpcError::conflict(format!(
                "{id} is running: nothing to pick up"
            )));
        }
        Ok(node)
    }

    /// PU2: start one Agent afresh from exited Agent `id`'s Work order, Role, Model, Effort and
    /// `note`, in its place; `id` is retired only once the new Agent runs.
    pub async fn start_pickup(
        &self,
        ctx: &Ctx,
        id: &str,
        pad: &str,
        note: &str,
        briefing: bool,
    ) -> Result<RailNode, RpcError> {
        let node = self.pickable(id)?;
        let order = node.work();
        let role = self.shared.rail().role(crate::rail::agent_id(id)?)?;
        let (text, cut) = match note.char_indices().nth(NOTE_MAX) {
            Some((end, _)) => (&note[..end], true),
            None => (note, false),
        };
        let rest = if cut {
            format!("\n\n(The note is cut here; read Pad `{pad}` with `pad_read` for the rest.)")
        } else {
            String::new()
        };
        let briefing = if briefing {
            "Make your first reply a briefing of 3 to 5 lines: where the earlier Agent stopped, \
             the next step, and the open questions and `working` decisions you need the owner for.\n\n"
        } else {
            ""
        };
        let details = format!(
            "You pick up work an earlier Agent stopped. Its note is Pad `{pad}`; keep it \
             current by rewriting that Pad, and begin with the note's Next step.\n\n\
             Each decision in the note is marked `settled` or `working`. In your first reply, \
             confirm every `working` decision, and every one with no mark, with the owner. \
             Never raise a `settled` decision again unless the owner does.\n\n{briefing}{text}{rest}"
        );
        let takes = Takes {
            parent: node.parent.clone(),
            before: Some(node.id.clone()),
            fresh: order.is_some().then(|| Fresh {
                details: details.clone(),
                role,
            }),
        };
        let params = serde_json::from_value(serde_json::json!({
            "cwd": self.project_dir(),
            "parent": node.parent,
            "order": order,
            "prompt": order.is_none().then_some(&details),
            "model": node.model(),
            "effort": node.effort(),
        }))
        .map_err(RpcError::internal)?;
        let fresh = self.spawn_in(ctx, params, Some(&takes)).await?;
        self.shared.retire(Actor::user(), id).await?;
        Ok(fresh)
    }
}
