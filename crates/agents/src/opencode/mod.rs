//! The OpenCode Adapter (OA1 to OA4): the vendor's own TUI run as a black-box PTY (P4). Its
//! tooling pushes no Signal, so its Kind comes from its Terminal's program status (PS9.2).
//! Outside this module an id, a variable and a config key are opaque (P8).

mod launch;
mod models;

use contracts::agent::FinalTextKind;
use contracts::{Kind, Status};
use std::sync::Arc;

use crate::{AgentAdapter, Folded, Observation, View};

pub(crate) use launch::{Request, discard, launch};
pub(crate) use models::{engine, models};

#[derive(Clone, Copy, PartialEq)]
enum Ending {
    Running,
    Exited,
    /// Roundup killed it on purpose, so the exit that follows is not an error.
    Stopped,
    /// A21: roundup could not save the Agent's conversation. Final like `Stopped`.
    Failed,
}

pub struct OpenCode {
    status: Option<Status>,
    ending: Ending,
    /// U3566c: the Agent's published finishes, carried across Attempts by its caller.
    finished: u64,
    clock: Box<dyn Fn() -> i64 + Send>,
}

impl OpenCode {
    fn new(clock: impl Fn() -> i64 + Send + 'static) -> Self {
        Self {
            status: None,
            ending: Ending::Running,
            finished: 0,
            clock: Box::new(clock),
        }
    }

    /// An adapter for a program that has just started: working until it says otherwise.
    fn starting(clock: impl Fn() -> i64 + Send + 'static) -> Self {
        let mut adapter = Self::new(clock);
        adapter.settle(Kind::Working, "starting".into(), false);
        adapter
    }

    /// Adopt `kind` and `label`; `since` moves only when the Kind does. A working turn that
    /// reaches `idle` or `done` counts one finish.
    fn settle(&mut self, kind: Kind, label: String, finishing: bool) -> Option<Status> {
        let finish = finishing
            && self
                .status
                .as_ref()
                .is_some_and(|status| status.kind == Kind::Working)
            && matches!(kind, Kind::Idle | Kind::Done);
        let since = match &self.status {
            Some(current) if current.kind == kind => current.since,
            _ => (self.clock)(),
        };
        let finished = self.finished + u64::from(finish);
        let next = Status {
            kind,
            label,
            since,
            finished: finished.to_string(),
        };
        if self.status.as_ref() == Some(&next) {
            return None;
        }
        self.finished = finished;
        self.status = Some(next.clone());
        Some(next)
    }

    fn exit(&mut self, code: Option<i32>) -> Option<Status> {
        if matches!(self.ending, Ending::Stopped | Ending::Failed) {
            return None;
        }
        self.ending = Ending::Exited;
        match code {
            Some(0) if self.status.as_ref().is_some_and(|s| s.kind == Kind::Done) => None,
            Some(0) => self.settle(Kind::Done, "exited 0".into(), true),
            Some(code) => self.settle(Kind::Error, format!("exited {code}"), false),
            None => self.settle(Kind::Error, "exited by signal".into(), false),
        }
    }

    /// TS1: a Message reaching an `idle` Agent is its next prompt, so its turn starts here.
    fn delivered(&mut self) -> Option<Status> {
        let idle = self.status.as_ref().is_some_and(|s| s.kind == Kind::Idle);
        if self.ending != Ending::Running || !idle {
            return None;
        }
        self.settle(Kind::Working, "working".into(), false)
    }

    fn fold(&mut self, observation: Observation) -> Option<Status> {
        match observation {
            Observation::Exit { code } => self.exit(code),
            Observation::Stopped if self.ending != Ending::Running => None,
            Observation::Stopped => {
                self.ending = Ending::Stopped;
                self.settle(Kind::Done, "stopped".into(), false)
            }
            Observation::Failed(_) if self.ending != Ending::Running => None,
            Observation::Failed(label) => {
                self.ending = Ending::Failed;
                self.settle(Kind::Error, label, false)
            }
            Observation::Program(status) if self.ending == Ending::Running => {
                self.settle(status.kind, status.label, true)
            }
            Observation::Delivered => self.delivered(),
            Observation::Finished(finished) => {
                self.finished = finished;
                if let Some(status) = &mut self.status {
                    status.finished = finished.to_string();
                }
                None
            }
            Observation::Restored(status) => {
                self.status = Some(Status {
                    finished: self.finished.to_string(),
                    ..status
                });
                None
            }
            _ => None,
        }
    }

    fn view(&self) -> View {
        View {
            status: self.status.clone(),
            finished: self.finished,
            final_text: FinalTextKind::Unknown,
            turn: None,
            completed_turn: None,
            completed: None,
            compactions: 0,
            retained: None,
            ended: self.ending != Ending::Running,
            hooked: false,
            next_due: None,
            needs_snapshot: false,
            quiet_since: None,
            unclear: None,
            commands: Arc::default(),
            // No session-commands handshake exists to ask for.
            commands_asked: true,
        }
    }
}

impl AgentAdapter for OpenCode {
    fn observe(&mut self, observation: Observation) -> Folded {
        let changed = self.fold(observation);
        Folded {
            changed,
            completion_changed: false,
            view: self.view(),
        }
    }
}

/// The spawn seam: the adapter of a program that has just started, and its first view.
pub(crate) fn starting(
    clock: impl Fn() -> i64 + Send + 'static,
) -> (Box<dyn AgentAdapter + Send>, View) {
    let adapter = OpenCode::starting(clock);
    let view = adapter.view();
    (Box::new(adapter), view)
}

#[cfg(test)]
mod tests;
