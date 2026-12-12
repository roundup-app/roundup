//! What a Worktree's GitHub facts hold: its required checks, CI and pull request (NR10, U7371, WF8928g).

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use specta::Type;

/// NR10: only `Complete` carries a concluded required-check set; every other state keeps
/// `checks` empty so it never reads as passing.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Type, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum WorktreeEvidenceState {
    Complete,
    /// A required check is pending or none is required.
    Incomplete,
    /// The PR head moved while the checks were read.
    StaleHead,
    /// The forge read failed in a way that does not say why.
    Unknown,
    /// No usable `gh`, login, GitHub remote or answer in time.
    Unavailable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Type, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum WorktreeCheckConclusion {
    Passed,
    Failed,
    Skipped,
    Cancelled,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Type, JsonSchema)]
pub struct WorktreeRequiredCheck {
    pub name: String,
    pub conclusion: WorktreeCheckConclusion,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Type, JsonSchema)]
pub struct WorktreeEvidence {
    pub state: WorktreeEvidenceState,
    /// WF8928g: the read is older than the last ask, or names a head the branch has left.
    pub stale: bool,
    /// `host/owner/name`, so two repositories sharing a PR number stay distinct.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional, type = String)]
    pub repository: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional, type = String)]
    pub head: Option<String>,
    pub checks: Vec<WorktreeRequiredCheck>,
    /// Seconds since the Unix epoch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional, type = specta_typescript::Number)]
    pub read_at: Option<u64>,
    /// Changes whenever the repository, PR, head or check set does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional, type = String)]
    pub revision: Option<String>,
}

/// Optional forge checks, independent of an Agent's Kind or local git state.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Type, JsonSchema)]
pub struct WorktreeCi {
    pub state: WorktreeCiState,
    /// WF8928g: the read is older than the last ask.
    pub stale: bool,
    /// WF8928g: when GitHub last answered, in seconds since the Unix epoch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional, type = specta_typescript::Number)]
    pub read_at: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Type, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum WorktreeCiState {
    Passed,
    Failed,
    Running,
    NoCi,
    Conflicts,
    Error,
    Unknown,
}

/// A positive forge PR number, optionally retained after a failed refresh.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Type, JsonSchema)]
pub struct WorktreePr {
    #[specta(type = specta_typescript::Number)]
    pub number: std::num::NonZeroU64,
    /// WF8928g: the read is older than the last ask.
    pub stale: bool,
    /// U7371a: `gh`'s `isDraft`. Omitted when `gh` did not say.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional, type = bool)]
    pub draft: Option<bool>,
    /// WF8928g: when GitHub last answered, in seconds since the Unix epoch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional, type = specta_typescript::Number)]
    pub read_at: Option<u64>,
    /// U7371d: the pull's `html_url`, an `https` GitHub address. Omitted when GitHub gave none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional, type = String)]
    pub url: Option<String>,
}
