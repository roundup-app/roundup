//! A5168a, A5168b (`scenarios/workstream-github.md`): the GitHub tools, which run the owner's own `gh`.
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use specta::Type;

/// A PR or an Issue by its number in the Project's repository.
#[derive(Clone, Debug, Serialize, Deserialize, Type, JsonSchema)]
pub struct Number {
    pub number: i32,
}

#[derive(Clone, Debug, Serialize, Deserialize, Type, JsonSchema)]
pub struct SetBodyParams {
    pub number: i32,
    pub body: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Type, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum State {
    Open,
    Closed,
    Merged,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Type, JsonSchema)]
pub struct Pr {
    pub number: u32,
    pub url: String,
    pub title: String,
    pub body: String,
    pub state: State,
    pub draft: bool,
    /// Auto-merge is enabled.
    #[serde(rename = "autoMerge")]
    pub auto_merge: bool,
    /// The head commit.
    pub head: String,
    #[serde(rename = "mergedAt")]
    pub merged_at: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Type, JsonSchema)]
pub struct Issue {
    pub number: u32,
    pub url: String,
    pub title: String,
    pub body: String,
    pub state: State,
    pub labels: Vec<String>,
    #[serde(rename = "stateReason")]
    pub state_reason: Option<String>,
}

/// HU26: open a PR from `head` into `base`.
#[derive(Clone, Debug, Serialize, Deserialize, Type, JsonSchema)]
pub struct PrCreateParams {
    pub head: String,
    pub base: String,
    pub title: String,
    pub body: String,
    /// HU98: labels to set in the creating call; one the repository lacks is left out and named in the answer.
    #[serde(default)]
    pub labels: Vec<String>,
}

/// HU98: the PR `github.prCreate` opened and the labels asked for that the repository lacks.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Type, JsonSchema)]
pub struct PrCreated {
    #[serde(flatten)]
    pub pr: Pr,
    #[serde(rename = "missingLabels")]
    pub missing_labels: Vec<String>,
}

/// HU26: a branch by name.
#[derive(Clone, Debug, Serialize, Deserialize, Type, JsonSchema)]
pub struct BranchParams {
    pub branch: String,
}

/// HU26: what the repository's rules ask of a change that lands on a branch.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Type, JsonSchema)]
pub struct BranchRules {
    /// A rule requires a PR to change the branch.
    #[serde(rename = "requiresPr")]
    pub requires_pr: bool,
    /// The checks that must pass first.
    #[serde(rename = "requiredChecks")]
    pub required_checks: Vec<String>,
    /// The merge methods the PR rule allows; empty when it names none.
    #[serde(rename = "mergeMethods")]
    pub merge_methods: Vec<String>,
}
