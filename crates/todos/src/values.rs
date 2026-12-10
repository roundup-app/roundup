//! Todo creation, edits and blocker transitions.
use contracts::todo::{CreateParams, SetBlockersParams, Todo, TodoId, UpdateParams};
use contracts::{EventData, Verb};
use rpc::Ctx;

use super::{Notice, Store, Todos, cycle, item};
use crate::error::Error;

impl Todos {
    /// The creator is the calling Actor; a `creator` field sent in the params is ignored.
    pub(super) async fn create(&self, ctx: &Ctx, p: CreateParams) -> Result<Todo, Error> {
        require_pr(p.pr)?;
        let owner = p
            .owner
            .map(contracts::common::Owner::into_actor)
            .transpose()
            .map_err(|error| Error::InvalidParams(error.to_string()))?;
        let todo = self.store()?.insert(
            &p.title,
            &p.body.unwrap_or_default(),
            &p.blockers.unwrap_or_default(),
            &ctx.actor,
            owner.as_ref(),
            p.priority,
            p.pr,
            p.handling,
            ctx.touches.sequence()?,
        )?;
        ctx.touch(Verb::Wrote, &item(todo.id))?;
        ctx.emit(EventData::TodoCreated(todo.clone().into()));
        Ok(todo)
    }

    pub(super) async fn update(&self, ctx: &Ctx, p: UpdateParams) -> Result<Todo, Error> {
        if p.title.is_none()
            && p.body.is_none()
            && p.priority.is_none()
            && p.pr.is_none()
            && p.handling.is_none()
        {
            return Err(Error::InvalidParams(
                "update needs a title, a body, a priority, a handling or a pr".into(),
            ));
        }
        require_pr(p.pr.flatten())?;
        let store = self.store()?;
        if p.title.is_none() && p.body.is_none() {
            let todo = store.get(p.id)?;
            if p.priority.is_none_or(|value| value == todo.priority)
                && p.pr.is_none_or(|value| value == todo.pr)
                && p.handling.is_none_or(|value| value == todo.handling)
            {
                store.require_change(p.id, p.expected_change)?;
                return Ok(todo);
            }
        }
        let todo = store.update(
            p.id,
            p.title.as_deref(),
            p.body.as_deref(),
            p.priority,
            p.pr,
            p.handling,
            p.expected_change,
            ctx.touches.sequence()?,
            &ctx.actor,
        )?;
        ctx.touch(Verb::Wrote, &item(p.id))?;
        ctx.emit(EventData::TodoUpdated(todo.clone().into()));
        Ok(todo)
    }

    pub(super) async fn complete(&self, ctx: &Ctx, p: TodoId) -> Result<Todo, Error> {
        let store = self.store()?;
        let was_open = !store.get(p.id)?.done;
        let candidates = if was_open {
            store.dependents_of(p.id)?
        } else {
            Vec::new()
        };
        let todo = store.set_done(p.id, true, ctx.touches.sequence()?, &ctx.actor)?;
        ctx.touch(Verb::Wrote, &item(p.id))?;
        ctx.emit(EventData::TodoUpdated(todo.clone().into()));
        self.emit_unblocked(ctx, &store, &candidates)?;
        Ok(todo)
    }

    /// T7708c: completes the Todo for the merge of its linked PR, as `ctx.actor` (the Daemon). A Todo
    /// already done, relinked since the read, or closed before by this very merge is left as it is.
    pub(super) async fn complete_by_merge(
        &self,
        ctx: &Ctx,
        id: u32,
        pr: u32,
        merged_at: &str,
    ) -> Result<Option<Todo>, Error> {
        let store = self.store()?;
        let todo = store.get(id)?;
        if todo.done
            || todo.pr != Some(pr)
            || store.merge_record(id)? == Some((pr, merged_at.to_owned()))
        {
            return Ok(None);
        }
        let candidates = store.dependents_of(id)?;
        let todo =
            store.set_done_by_merge(id, pr, merged_at, ctx.touches.sequence()?, &ctx.actor)?;
        ctx.touch(Verb::Wrote, &item(id))?;
        ctx.emit(EventData::TodoUpdated(todo.clone().into()));
        self.emit_unblocked(ctx, &store, &candidates)?;
        Ok(Some(todo))
    }

    pub(super) async fn reopen(&self, ctx: &Ctx, p: TodoId) -> Result<Todo, Error> {
        let store = self.store()?;
        let todo = store.get(p.id)?;
        if !todo.done {
            return Ok(todo);
        }
        let todo = store.set_done(p.id, false, ctx.touches.sequence()?, &ctx.actor)?;
        ctx.touch(Verb::Wrote, &item(p.id))?;
        ctx.emit(EventData::TodoUpdated(todo.clone().into()));
        Ok(todo)
    }

    pub(super) async fn set_blockers(
        &self,
        ctx: &Ctx,
        p: SetBlockersParams,
    ) -> Result<Todo, Error> {
        let store = self.store()?;
        let current = store.get(p.id)?;
        let was_blocked = current.blocked;
        store.require_all(&p.blockers)?;
        if cycle::creates_cycle_with(p.id, &p.blockers, |id| store.blockers_of(id))? {
            return Err(Error::Conflict(format!(
                "blockers {:?} would make todo {} block itself",
                p.blockers, p.id
            )));
        }
        let todo = store.set_blockers(
            p.id,
            &p.blockers,
            p.expected_change,
            ctx.touches.sequence()?,
            &ctx.actor,
        )?;
        ctx.touch(Verb::Wrote, &item(p.id))?;
        ctx.emit(EventData::TodoUpdated(todo.clone().into()));
        if was_blocked && !todo.blocked {
            self.emit_unblocked_ids(ctx, &store, &[p.id])?;
        }
        Ok(todo)
    }
}

/// T7708a: a PR number is at least 1.
fn require_pr(pr: Option<u32>) -> Result<(), Error> {
    if pr == Some(0) {
        return Err(Error::InvalidParams("pr must be at least 1".into()));
    }
    Ok(())
}

impl Todos {
    /// Emit `todo.unblocked` for each candidate that was blocked before and is no longer blocked,
    /// and tell the Extension that holds it (HU68), so it never has to poll.
    fn emit_unblocked(&self, ctx: &Ctx, store: &Store, candidates: &[u32]) -> Result<(), Error> {
        let mut unblocked = Vec::new();
        for &id in candidates {
            if !store.is_blocked(id)? {
                unblocked.push(id);
            }
        }
        self.emit_unblocked_ids(ctx, store, &unblocked)
    }

    fn emit_unblocked_ids(&self, ctx: &Ctx, store: &Store, ids: &[u32]) -> Result<(), Error> {
        for &id in ids {
            ctx.emit(EventData::TodoUnblocked(TodoId { id }));
            if let Some(lease) = store.lease(id)? {
                self.notify(Notice {
                    holder: lease.holder,
                    todo: id,
                    hold: lease.hold,
                    event: contracts::extension::TodoEvent::Unblocked,
                    answer: None,
                    ready: None,
                })?;
            }
        }
        Ok(())
    }
}
