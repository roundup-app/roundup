//! The Codex Adapter (CA1 to CA4): the vendor's own TUI run as a black-box PTY (P4). Its tooling
//! pushes no Signal, so its Kind comes from its Terminal's program status (PS9.2), folded as
//! every such Adapter's is. Outside this module an id, a variable and a config key are opaque
//! (P8).

mod launch;
mod models;

pub(crate) use crate::program_fold::starting;
pub(crate) use launch::{Request, launch};
pub(crate) use models::{efforts, engine, models};

#[cfg(test)]
mod tests;
