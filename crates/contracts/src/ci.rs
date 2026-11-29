//! HU11a: what a CI run's inbox ref holds, built by the Mac (HU13) and read by `rupd --ci`.

use crate::extension::Capability;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use specta::Type;

/// The Todo a step works on, as the Mac read it. `change` is the Todo's change counter, which a
/// write the step reports must still match (HU12b).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Type, JsonSchema)]
pub struct CiTodo {
    pub id: u32,
    pub title: String,
    pub body: String,
    #[specta(type = specta_typescript::Number)]
    pub change: u64,
    /// HU69: the Todo's comment thread, oldest first.
    #[serde(default)]
    pub comments: Vec<CiComment>,
}

/// HU69: one comment of the thread, with the id of the Actor that wrote it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Type, JsonSchema)]
pub struct CiComment {
    pub author: String,
    pub body: String,
}

/// A Pad the step reads, with the Revision the Mac read.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Type, JsonSchema)]
pub struct CiPad {
    pub name: String,
    pub text: String,
    #[specta(type = specta_typescript::Number)]
    pub revision: u64,
}

/// The Extension a run loads: the name of one bundled in the roundup checkout the runner built
/// the daemon from (HU71), and the capabilities the user's approval granted it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Type, JsonSchema)]
pub struct CiExtension {
    /// Unused since HU71: a Mac path means nothing on the runner, so a payload leaves it empty.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    #[specta(optional, type = String)]
    pub dir: String,
    #[serde(default)]
    pub name: String,
    pub grants: Vec<Capability>,
}

/// One step of one Todo, for `rupd --ci --run <run key>`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Type, JsonSchema)]
pub struct CiPayload {
    pub run_key: String,
    pub hold: String,
    pub todo: CiTodo,
    pub pads: Vec<CiPad>,
    pub step: String,
    pub branch: String,
    pub extension: CiExtension,
    #[specta(type = std::collections::BTreeMap<String, specta_typescript::Unknown>)]
    pub settings: Value,
    #[specta(type = specta_typescript::Number)]
    pub retries: u32,
    /// HU13: the user's answer to the question that ended the last step; `None` on a first start.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional, type = String)]
    pub answer: Option<String>,
    /// HU20a: the run this one resumes; `None` on a step that starts fresh.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional, type = String)]
    pub resume_of: Option<String>,
    /// HU39b: the branch the Mac's Project was started from, which the runner lands on when the
    /// event names no base; `None` from an older rupd.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional, type = String)]
    pub base: Option<String>,
}

/// What one report says happened on the runner. A Todo write carries the change counter and a Pad
/// write the Revision the payload read, which roundup compares before it applies the write (HU12b).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Type, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum CiKind {
    Status {
        status_kind: crate::Kind,
        label: String,
    },
    TodoWrite {
        todo: u32,
        #[specta(type = specta_typescript::Number)]
        change: u64,
        title: String,
        body: String,
        done: bool,
    },
    PadWrite {
        name: String,
        /// `None` for a Pad the payload did not hold.
        #[specta(type = Option<specta_typescript::Number>)]
        revision: Option<u64>,
        text: String,
    },
    BranchPushed {
        branch: String,
    },
    ConversationSaved {
        session: String,
    },
    StepDone,
    /// HU27: the step is ready to land but its runner could not open the pull request; roundup
    /// opens it on this Mac from `branch`.
    Ready {
        #[serde(flatten)]
        change: crate::extension::ReadyChange,
    },
    Question {
        text: String,
        choices: Vec<String>,
    },
    Landed,
    Capped,
    /// HU16: what the Agent's PTY printed since the last chunk, as base64 of the raw bytes, never
    /// parsed. `at` is the runner's clock in milliseconds since the Unix epoch.
    Terminal {
        #[specta(type = specta_typescript::Number)]
        at: u64,
        bytes: String,
    },
    /// HU38: the Terminal printed more than it keeps between two reads. The bytes from `from` up
    /// to `resumes` are lost; the next chunk starts at `resumes`.
    TerminalGap {
        #[specta(type = specta_typescript::Number)]
        at: u64,
        #[specta(type = specta_typescript::Number)]
        from: u64,
        #[specta(type = specta_typescript::Number)]
        resumes: u64,
    },
    /// HU35: the `/` commands and skills of the runner's own Claude Code session, as `agent.commands`
    /// lists them; the whole list replaces the one before.
    Commands {
        commands: Vec<crate::agent::SessionCommand>,
    },
}

/// One line of an Agent's outbox on `refs/roundup/runs/<run key>/<agent>`. `report` is
/// `<run key>/<agent>:<seq>`, `seq` from 1 and strictly rising, so a resumed step never reuses an
/// id roundup already marked. `run` is GitHub's run id, on the first report a runner pushes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Type, JsonSchema)]
pub struct CiReport {
    pub hold: String,
    pub report: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional, type = String)]
    pub run: Option<String>,
    pub kind: CiKind,
}

/// HU13: `$.ci.start`: start the step of a Todo the Extension holds on CI, or answer it with the
/// user's `answer`. The run key, hold, Pads and settings come from roundup, never from the caller.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Type, JsonSchema)]
pub struct CiStart {
    pub todo: u32,
    pub step: String,
    pub branch: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional, type = String)]
    pub answer: Option<String>,
}

/// HU13: `$.ci.stop`: end every CI run of the Todo.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Type, JsonSchema)]
pub struct CiStop {
    pub todo: u32,
}
