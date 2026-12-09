//! The agy Adapter (AY1 to AY4): the vendor's own `agy` TUI (the Antigravity CLI) run as a
//! PTY (P4). Its hooks push Signals that move its Kind; a launch carries them, and the rup MCP
//! server, in a folder of roundup's own, so nothing of the user's agy setup is written (P8).
//! Outside this module an id, a variable and a payload key are opaque.

mod hook;
mod launch;
mod models;

pub(crate) use hook::{cut, launch_ack, owns, receipt, see};
pub(crate) use launch::{Request, discard, launch};
pub(crate) use models::{engine, is_tier, models};

use crate::program_fold;
use crate::{AgentAdapter, View};

/// The spawn seam: agy's fold, idle until its first turn, and its first view.
pub(crate) fn starting(
    clock: impl Fn() -> i64 + Send + 'static,
) -> (Box<dyn AgentAdapter + Send>, View) {
    program_fold::hooked(clock, hook::moved, hook::program_moved)
}

/// AY10: `starting` for a launch that carries a prompt, Working until its first `Stop`.
pub(crate) fn starting_working(
    clock: impl Fn() -> i64 + Send + 'static,
) -> (Box<dyn AgentAdapter + Send>, View) {
    program_fold::hooked_working(clock, hook::moved, hook::program_moved)
}

#[cfg(test)]
mod tests;
