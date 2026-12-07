//! Rule 7 as a command: measure the Daemon, compare with the budgets file, fail on a miss.
// The benchmark CLI's stderr is its report, not a log (S8888e).
#![allow(clippy::print_stderr)]

pub mod budget;
mod error;
pub use error::{Error, Unmatched};
pub use measure::flood;
pub mod gate;
mod launch;
pub mod machine;
pub mod measure;
pub mod panel_click;
pub mod webview;

pub mod idle;

pub mod app;

pub mod paired;
