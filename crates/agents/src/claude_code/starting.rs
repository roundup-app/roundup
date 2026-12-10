//! The spawn seam of a Claude Code Agent: working until it says otherwise.

use super::{ClaudeCode, Ending, Kind};
use crate::{AgentAdapter, View};

/// The spawn seam: the adapter of a program that has just started, working until it says
/// otherwise, and its first view.
pub(crate) fn starting(
    clock: impl Fn() -> i64 + Send + 'static,
) -> (Box<dyn AgentAdapter + Send>, View) {
    let adapter = ClaudeCode::starting(clock);
    let view = adapter.view();
    (Box::new(adapter), view)
}

/// B56: `starting`, for a program whose first prompt is typed after the session starts.
pub(crate) fn starting_prompted(
    clock: impl Fn() -> i64 + Send + 'static,
) -> (Box<dyn AgentAdapter + Send>, View) {
    let mut adapter = ClaudeCode::starting(clock);
    adapter.awaiting_prompt = true;
    let view = adapter.view();
    (Box::new(adapter), view)
}

/// PS9.2: `starting`, for an Agent whose tooling pushes no Signal.
#[cfg(feature = "test-support")]
pub(crate) fn hookless(
    clock: impl Fn() -> i64 + Send + 'static,
) -> (Box<dyn AgentAdapter + Send>, View) {
    let adapter = ClaudeCode::starting(clock).without_hooks();
    let view = adapter.view();
    (Box::new(adapter), view)
}

impl ClaudeCode {
    /// TS13: still `starting`, with no Signal yet and no first prompt owed by a later typing.
    pub(super) fn starting_unsignalled(&self) -> bool {
        self.hooked
            && !self.awaiting_prompt
            && self.ending == Ending::Running
            && self
                .status
                .as_ref()
                .is_some_and(|s| s.kind == Kind::Working && s.label == "starting")
    }
}
