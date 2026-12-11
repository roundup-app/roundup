//! U7946a, U7951a, U9571a-U9571b: the bound on a spawn's first prompt, and the prompt typed when
//! a note was left unread.

use super::*;
use crate::steer::SteerError;

impl Shared {
    /// U7946a: `FIRST_PROMPT_BOUND` after a spawn, a first prompt without a receipt leaves `prepared`
    /// for `uncertain`, with the cause its parent reads on `agent.instructions`.
    /// U7951a: `started` is the delivery's own start time on `clock`, so a re-armed bound counts
    /// only what is left of it.
    pub(super) fn bound_first_prompt(&self, id: &str, attempt: &str, started: i64) {
        let Some(shared) = self.me.upgrade() else {
            return;
        };
        let (id, attempt) = (id.to_owned(), attempt.to_owned());
        tokio::spawn(async move {
            let spent =
                Duration::from_millis((shared.clock)().saturating_sub(started).max(0) as u64);
            tokio::time::sleep(shared.first_prompt_bound.saturating_sub(spent)).await;
            let cause = format!(
                "no receipt within {} s of the spawn",
                shared.first_prompt_bound.as_secs_f64()
            );
            match crate::rail::agent_id(&id).and_then(|agent| {
                shared
                    .rail()
                    .expire_first_instruction(agent, &attempt, &cause)
            }) {
                Ok(true) => {
                    log::warn!("agents: prompt not delivered to {id}: {cause}");
                    // U9571b: a child that never took its prompt is not `working` for good.
                    if let Some(Slot::Running(run)) = shared.runs().slot_mut(&id)
                        && run.attempt() == attempt
                    {
                        run.first_mut().lapse();
                    }
                    if let Err(err) =
                        shared.observe(Actor::daemon(), &id, &attempt, Observation::Silent)
                    {
                        log::warn!("agents: {id} kept its starting Status: {err}");
                    }
                }
                Ok(false) => {}
                Err(err) => log::warn!("agents: delivery bound of {id}: {err}"),
            }
        });
    }

    /// U7951a: a Daemon reopen drops the timers of `bound_first_prompt`, so arm each delivery still
    /// `prepared` again from its saved start time.
    pub(super) fn rearm_first_prompt_bounds(&self) {
        let prepared = match self.rail().prepared_first_instructions() {
            Ok(prepared) => prepared,
            Err(err) => {
                log::warn!("agents: delivery bounds not re-armed: {err}");
                return;
            }
        };
        for (agent, attempt, started) in prepared {
            self.bound_first_prompt(&agent, &attempt, started);
        }
    }

    /// U9571a: an idle Claude takes no turn from a note, so a child whose session has started and
    /// has heard no Signal within `first_note_grace` of that start gets the prompt typed. A child
    /// whose session never starts (a vendor question holds it) is left to the bound of U9571b.
    pub(super) async fn type_unread_first_prompt(
        &self,
        id: &str,
        attempt: &str,
        text: &str,
    ) -> Option<Result<(), SteerError>> {
        // `None`: the Attempt is gone; else whether its session started, and its Signal count.
        let state = || match self.runs().slot(id) {
            Some(Slot::Running(run))
                if run.attempt() == attempt
                    && !run.ended()
                    && !run.closing()
                    && !run.first().lapsed() =>
            {
                Some((run.session_started().is_some(), run.signals()))
            }
            _ => None,
        };
        let started = async {
            loop {
                let observed = self.events.observed.notified();
                if state().is_none_or(|(started, _)| started) {
                    return;
                }
                observed.await;
            }
        };
        let _ = tokio::time::timeout(self.first_prompt_bound, started).await;
        let Some((true, heard)) = state() else {
            return None;
        };
        let taken = async {
            loop {
                let observed = self.events.observed.notified();
                if state().is_none_or(|(_, now)| now != heard) {
                    return;
                }
                observed.await;
            }
        };
        if tokio::time::timeout(self.first_note_grace, taken)
            .await
            .is_ok()
        {
            return None;
        }
        let record = PromptRecord {
            attempt: None,
            revision: None,
            written: None,
            retry_enter: true,
        };
        Some(
            self.prompt(id, text, Some(attempt), true, Some(record))
                .await,
        )
    }
}
