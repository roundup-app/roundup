//! The OpenCode Adapter (OA1 to OA4): the vendor's own TUI run as a black-box PTY (P4). Its
//! tooling pushes no Signal, so its Kind comes from its Terminal's program status (PS9.2).
//! Outside this module an id, a variable and a config key are opaque (P8).

mod launch;
mod models;

pub(crate) use launch::{Request, discard, launch};
pub(crate) use models::{engine, models};

pub(crate) use crate::program_fold::starting;

#[cfg(test)]
mod tests;
