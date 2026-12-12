use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::conn::{GENERATION, MIN_CORE};

/// herdr-core's error object: `code`, and `data.kind` and `data.hint`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct RpcError {
    pub code: i64,
    pub message: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub hint: String,
}

impl RpcError {
    pub(crate) fn from_value(v: &Value) -> RpcError {
        let text = |p: &str| {
            v.get("data")
                .and_then(|d| d.get(p))
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned()
        };
        RpcError {
            code: v.get("code").and_then(Value::as_i64).unwrap_or_default(),
            message: v
                .get("message")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned(),
            kind: text("kind"),
            hint: text("hint"),
        }
    }
}

impl std::fmt::Display for RpcError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{} ({}, {}): {}",
            self.message, self.code, self.kind, self.hint
        )
    }
}

/// Why a core could not be read. Each cause is its own variant.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// `herdr-core` is not on the host's PATH (or the local program does not exist).
    #[error("herdr-core is missing")]
    Missing,
    /// The core refused the protocol generation, or answered one other than ours.
    #[error("herdr-core refused protocol generation {GENERATION}: {0}")]
    Refused(RpcError),
    /// CH7077g: the core's `hello` named a version older than [`MIN_CORE`], or none this client reads.
    #[error(
        "herdr-core {0} is older than {MIN_CORE}, the oldest this build runs on; update herdr-core"
    )]
    TooOld(String),
    /// MC32: the core's `hello` lists no such method, so the call is not made and nothing else
    /// (no exec) stands in for it.
    #[error("herdr-core lists no {0}; update herdr-core")]
    NoMethod(String),
    /// MC72: `herdr-core machine update` failed; holds the `kind` of the CLI's JSON error line,
    /// or `update_failed` when it printed none.
    #[error("{0}")]
    Update(String),
    /// MC87: an ssh step of `install_core` failed; holds ssh's last stderr line.
    #[error("{0}")]
    Install(String),
    /// MC87: the install ran but `ssh <host> herdr-core --version` does not answer.
    #[error("herdr-core is not on the ssh PATH")]
    NotOnPath,
    /// The pipe closed before or during the call.
    #[error("connection to herdr-core closed")]
    Closed,
    /// No answer within the timeout.
    #[error("herdr-core did not answer")]
    TimedOut,
    /// The core answered the call with an error.
    #[error("herdr-core error: {0}")]
    Rpc(RpcError),
    /// The core said something outside the protocol.
    #[error("herdr-core protocol error: {0}")]
    Protocol(String),
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
}

impl Error {
    /// The code a caller returns for this cause.
    pub fn code(&self) -> &'static str {
        match self {
            Error::Missing => "core_missing",
            Error::Refused(_) => "unsupported_generation",
            Error::TooOld(_) => "core_too_old",
            Error::NoMethod(_) => "core_no_method",
            Error::Update(_) => "update_failed",
            Error::Install(_) => "install_failed",
            Error::NotOnPath => "not_on_path",
            Error::Closed => "core_closed",
            Error::TimedOut => "core_silent",
            Error::Rpc(_) => "core_error",
            Error::Protocol(_) => "core_protocol",
            Error::Io(_) => "core_io",
        }
    }
}

impl Error {
    /// MC71: the failure's kind for the App's sentence table: the core's `data.kind`, the CLI's
    /// `kind`, `invalid_params` for the core's -32602, else [`Error::code`].
    pub fn kind(&self) -> String {
        match self {
            Error::Rpc(e) if !e.kind.is_empty() => e.kind.clone(),
            Error::Rpc(e) if e.code == -32602 => "invalid_params".to_owned(),
            Error::Update(kind) => kind.clone(),
            other => other.code().to_owned(),
        }
    }
}

pub type Result<T> = std::result::Result<T, Error>;
