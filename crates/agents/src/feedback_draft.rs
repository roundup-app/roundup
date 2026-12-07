//! AF1, AF2: the draft report each Agent saved, at most one, kept in memory: it waits for the
//! user's Send, and a restart or the Agent's removal drops it.

use std::collections::HashMap;
use std::sync::Mutex;

use super::*;
use contracts::event::EventData;
use contracts::feedback::Draft;

#[derive(Default)]
pub(crate) struct Drafts(Mutex<HashMap<String, Draft>>);

impl Drafts {
    fn map(&self) -> std::sync::MutexGuard<'_, HashMap<String, Draft>> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub(crate) fn has(&self, id: &str) -> bool {
        self.map().contains_key(id)
    }

    pub(crate) fn forget(&self, id: &str) {
        self.map().remove(id);
    }
}

impl Agents {
    /// AF1: `agent`'s draft becomes `draft`, replacing any earlier one. A blank text is refused.
    pub fn save_feedback_draft(&self, agent: &str, draft: Draft) -> Result<(), RpcError> {
        if draft.text.trim().is_empty() {
            return Err(RpcError::new(
                code::INVALID_PARAMS,
                "text must not be blank",
            ));
        }
        self.shared.node(agent)?;
        self.shared
            .drafts
            .map()
            .insert(agent.to_owned(), draft.clone());
        self.announce_draft(agent, Some(draft));
        Ok(())
    }

    pub fn feedback_draft(&self, agent: &str) -> Option<Draft> {
        self.shared.drafts.map().get(agent).cloned()
    }

    /// AF2: the draft is gone, by Close, Escape or a Send.
    pub fn discard_feedback_draft(&self, agent: &str) {
        if self.shared.drafts.map().remove(agent).is_some() {
            self.announce_draft(agent, None);
        }
    }

    fn announce_draft(&self, agent: &str, draft: Option<Draft>) {
        self.shared.bus.emit(
            Actor::daemon(),
            EventData::FeedbackDrafted {
                agent: agent.to_owned(),
                draft,
            },
        );
        self.shared
            .bus
            .emit(Actor::daemon(), EventData::RailChanged);
    }
}
