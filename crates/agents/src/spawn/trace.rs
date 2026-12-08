//! One log line per stage of `agent.spawn`, so the time from the call to Claude Code's start can be
//! read off the Daemon's log (`rupd.log`). Each line holds the Agent's id and the wall clock in
//! microseconds; a reader subtracts one stage from another.

/// The stages, in the order a spawn passes them.
#[derive(Clone, Copy)]
pub(crate) enum Stage {
    /// `agent.spawn` reached the Daemon.
    Received,
    /// The Agent's Worktree exists, or the Project has none.
    WorktreeReady,
    /// The launch argv, environment and settings files are built.
    LaunchBuilt,
    /// The Worktree's ownership is committed (`git finish`).
    WorktreeRetained,
    /// The launch command goes to the Terminal host: Claude Code's exec follows.
    ClaudeExec,
    /// The Terminal host answered that the Terminal runs.
    TerminalStarted,
    /// The first event came back from the running Terminal.
    FirstOutput,
}

impl Stage {
    fn name(self) -> &'static str {
        match self {
            Self::Received => "received",
            Self::WorktreeReady => "worktree_ready",
            Self::LaunchBuilt => "launch_built",
            Self::WorktreeRetained => "worktree_retained",
            Self::ClaudeExec => "claude_exec",
            Self::TerminalStarted => "terminal_started",
            Self::FirstOutput => "first_output",
        }
    }
}

/// One Daemon log line for `stage`; the log stamps it with the time.
pub(crate) fn stage(id: &str, stage: Stage) {
    log::info!(target: "spawn_trace", "agent={id} stage={}", stage.name());
}
