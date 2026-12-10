//! Creation parameters for Agents, Workstreams, Modes and Door starts.

use super::Order;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use specta::Type;

/// G10: the launch fields `agent.spawn` and `agent.adopt` share, so a field one gains reaches both.
#[derive(Clone, Debug, Default, Serialize, Deserialize, Type, JsonSchema)]
pub struct LaunchParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional, type = super::RailVisibility)]
    pub visibility: Option<super::RailVisibility>,
    pub parent: Option<String>,
    /// O2: replaces `prompt` for a user's spawn; an Agent's spawn gives both, and `prompt` alone is
    /// `INVALID_PARAMS` (O8).
    #[serde(default)]
    #[specta(optional, type = Order)]
    pub order: Option<Order>,
    /// A36, M12: the child's Model, an id; without one the Project's for the Role applies. Any id
    /// `models.list` offers is accepted.
    #[serde(default)]
    #[specta(optional)]
    pub model: Option<String>,
    /// A36: the child's Effort, an id from `models.list`. Only the user sets it.
    #[serde(default)]
    #[specta(optional)]
    #[schemars(skip)]
    pub effort: Option<String>,
    /// ST1: the Claude Code settings, a JSON object of at most 64 KiB that roundup merges with its
    /// own keys into the Agent's `--settings` file and keeps for every resume. Only the user and
    /// the Project's program send it; any other caller's is `FORBIDDEN` (ST4). `rup` reads
    /// `--settings @file` from a file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional, type = std::collections::BTreeMap<String, specta_typescript::Unknown>)]
    pub settings: Option<serde_json::Value>,
    /// SD1: absolute folders the child may use besides its own, each under the system temporary
    /// folder or the caller's worktree. They ride the vendor's `--add-dir` (SD2) and are kept for
    /// every resume. `rup agent spawn --dir <path>` repeats it.
    #[serde(default, rename = "extraDirs", skip_serializing_if = "Vec::is_empty")]
    #[specta(optional, type = Vec<String>)]
    pub extra_dirs: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, Type, JsonSchema)]
pub struct SpawnParams {
    #[serde(flatten)]
    pub launch: LaunchParams,
    /// A5765e: immutable source names and identities, supplied only by the target user connection.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "StartAttribution::deserialize_present"
    )]
    #[specta(optional, type = StartAttribution)]
    #[schemars(skip)]
    pub start_attribution: Option<StartAttribution>,
    /// U4590: initial PTY columns; absent keeps the hostless 80-column default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional, type = u16)]
    pub cols: Option<u16>,
    /// U4590: initial PTY rows; absent keeps the hostless 24-row default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional, type = u16)]
    pub rows: Option<u16>,

    /// U3801: only the user selects permissions for this launch; omission keeps vendor defaults.
    #[serde(
        default,
        rename = "permissionMode",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(optional, type = PermissionMode)]
    #[schemars(skip)]
    pub permission_mode: Option<PermissionMode>,
    /// U3802: an opaque engine id from `models.list`; omission keeps the current Adapter.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional, type = String)]
    pub engine: Option<String>,

    /// MC13: the Machine the Agent runs on, an ssh name from `machine.list`; absent runs it on this Mac.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional, type = String)]
    pub machine: Option<String>,
    pub cwd: String,
    /// HU8: start the Agent in a roundup Worktree on this branch, whatever the Project's Worktrees
    /// setting; a later spawn naming the same branch starts in the same Worktree.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional, type = SpawnWorktree)]
    pub worktree: Option<SpawnWorktree>,
    pub prompt: Option<String>,
    /// DCL9: an Agent's spawn names the Subagent's role, `job`, `consult` or `mode`; without one
    /// the call is refused. The user's own spawn has no role. A `mode` (A7494a) takes `name` and
    /// the first `prompt`, no `order`.
    #[serde(default)]
    #[specta(optional, type = SpawnRole)]
    pub role: Option<SpawnRole>,
    /// A28: the child's Rail name, at most 42 characters; A9 never renames it. Name the child after
    /// its task. Without one, A9 names it from its first prompt.
    #[serde(default)]
    #[specta(optional, type = String)]
    pub name: Option<String>,
    /// U6414a: the App sends `true` when `name` is one it supplied, not one the user typed; the
    /// row is then not marked as named by the user. Only the user's spawn may say so.
    #[serde(default, rename = "appNamed", skip_serializing_if = "Option::is_none")]
    #[specta(optional, type = bool)]
    #[schemars(skip)]
    pub app_named: Option<bool>,
    /// LC4: start a scout, which reads and searches only (`Read`, `Grep`, `Glob`, `Bash`) and has
    /// no skills, plugins or user instructions. Absent is false.
    #[serde(default)]
    #[specta(optional, type = bool)]
    pub scout: Option<bool>,
    /// LC7: names of skills, plugins and MCP servers of the user's setup that this child needs
    /// beyond its Role's start. An unknown name fails the call.
    #[serde(default)]
    #[specta(optional, type = Extras)]
    pub extras: Option<Extras>,
    /// A8645e: what the parent wrote for the child's task, kept on the child's row as given.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional, type = Pin)]
    pub pin: Option<Pin>,
}

/// A8645e: the facts a parent's task for a child depends on, copied word for word from the
/// parent's moo card, and the approved draft's link. roundup carries it and builds none.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Type, JsonSchema)]
pub struct Pin {
    pub facts: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional, type = String)]
    pub draft: Option<String>,
}

impl Pin {
    /// A8645h: the most characters (Unicode scalar values) the facts and the draft hold together.
    pub const MAX_CHARS: usize = 8_000;

    /// The characters the facts and the draft hold together.
    pub fn chars(&self) -> usize {
        self.facts
            .iter()
            .chain(&self.draft)
            .map(|text| text.chars().count())
            .sum()
    }
}

/// A8646a: a parent's verdict on one pin fact of a child's report.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Type, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum PinCheckKind {
    Held,
    Drifted,
    Clashed,
}

/// A8646a: the latest verdict on pin fact number `fact` (1-based). `note` is one or two lines,
/// present for `drifted` and `clashed`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Type, JsonSchema)]
pub struct PinCheck {
    pub fact: u32,
    pub kind: PinCheckKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional, type = String)]
    pub note: Option<String>,
    /// A8654a: set on a `held` that replaced a `drifted`: that drift is fixed. Absent unless true.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional, type = bool)]
    pub fixed: Option<bool>,
}

/// A8646a: `agent.checkReport`, a parent's verdicts on the pin facts of child `agent`'s report.
/// Any subset of the facts may be named. `drifted` sends the child one note.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Type, JsonSchema)]
pub struct CheckReportParams {
    pub agent: String,
    pub verdicts: Vec<PinCheck>,
}

/// HU8: the Worktree an `agent.spawn` asks for.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Type, JsonSchema)]
pub struct SpawnWorktree {
    pub branch: String,
}

/// DCL9: what a Subagent is for. A Job owns one bounded outcome and ends with a report; a Consult
/// answers questions and rests when idle; a Mode (A7494a) is an Agent with a saved first prompt
/// that nests under its starter and asks the user.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Type, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum SpawnRole {
    Job,
    Consult,
    Mode,
}

impl SpawnRole {
    /// The stored and wire spelling.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Job => "job",
            Self::Consult => "consult",
            Self::Mode => "mode",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, Type, JsonSchema)]
pub struct CreateWorkstreamParams {
    /// A5765e: only the target user connection may supply source attribution.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "StartAttribution::deserialize_present"
    )]
    #[specta(optional, type = StartAttribution)]
    #[schemars(skip)]
    pub start_attribution: Option<StartAttribution>,
    pub name: String,
    pub parent: Option<String>,
    /// O3: the Door's order.
    #[serde(default)]
    #[specta(optional, type = Order)]
    pub order: Option<Order>,
}

/// A user-created Mode: a root Agent whose first prompt is saved for later restarts.
#[derive(Clone, Debug, Serialize, Deserialize, Type, JsonSchema)]
pub struct CreateModeParams {
    /// A5765e: only the target user connection may supply source attribution.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "StartAttribution::deserialize_present"
    )]
    #[specta(optional, type = StartAttribution)]
    #[schemars(skip)]
    pub start_attribution: Option<StartAttribution>,
    pub name: String,
    pub prompt: String,
}

/// LC7: names by kind. As a call's parameter, the extras to add; as the result of `agent.extras`,
/// the names that exist.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Type, JsonSchema)]
pub struct Extras {
    #[serde(default)]
    pub skills: Vec<String>,
    #[serde(default)]
    pub plugins: Vec<String>,
    #[serde(default)]
    pub mcp: Vec<String>,
}

/// LC8: add `extras` to a running child, which is relaunched with `--resume`.
#[derive(Clone, Debug, Serialize, Deserialize, Type, JsonSchema)]
pub struct ExtrasAddParams {
    pub id: String,
    pub extras: Extras,
}

/// A36: `rail.startDoor`, with the Door's own Model and Effort when the caller sets them.
#[derive(Clone, Debug, Serialize, Deserialize, Type, JsonSchema)]
pub struct StartDoorParams {
    /// A5765: exact first prompt for a fresh Door; omission retains the normal order.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional, type = String)]
    #[schemars(skip)]
    pub prompt: Option<String>,
    /// U4590: initial PTY columns; absent keeps the hostless 80-column default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional, type = u16)]
    pub cols: Option<u16>,
    /// U4590: initial PTY rows; absent keeps the hostless 24-row default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional, type = u16)]
    pub rows: Option<u16>,

    /// U3801: only the user selects permissions for this launch; omission keeps vendor defaults.
    #[serde(
        default,
        rename = "permissionMode",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(optional, type = PermissionMode)]
    #[schemars(skip)]
    pub permission_mode: Option<PermissionMode>,
    /// U3802: an opaque engine id from `models.list`; omission keeps the current Adapter.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional, type = String)]
    pub engine: Option<String>,

    pub id: String,
    #[serde(default)]
    #[specta(optional, type = String)]
    pub model: Option<String>,
    #[serde(default)]
    #[specta(optional, type = String)]
    pub effort: Option<String>,
}

/// U3801: the user's permission choice for one normal launch. YOLO ignores it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Type, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum PermissionMode {
    Default,
    AcceptEdits,
    Plan,
    Auto,
}

/// A5765e: descriptive source identity captured at creation; never a target-local Actor or authority.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Type, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StartAttribution {
    pub project: String,
    pub agent: String,
    pub project_name: String,
    pub agent_name: String,
}

impl StartAttribution {
    // Explicit null is input too: reject it rather than treating it as omission.
    pub(super) fn deserialize_present<'de, D: serde::Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Option<Self>, D::Error> {
        Self::deserialize(deserializer).map(Some)
    }
}

/// H7200a: a settled Work order and the Pad holding the builder's detail; the Agent that sends it
/// is the one handed off.
#[derive(Clone, Debug, Serialize, Deserialize, Type, JsonSchema)]
pub struct HandoffParams {
    /// The settled Work order: title, ask, done, limits.
    pub order: Order,
    /// The name of the Pad the builder reads for the detail the order leaves out.
    pub pad: String,
}

/// PU2, PU4: the exited Agent `id` to start afresh from its pickup note, or every such Agent
/// under `scope`, a Workstream's id or `"project"`.
#[derive(Clone, Debug, Serialize, Deserialize, Type, JsonSchema)]
pub struct PickUpParams {
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub scope: Option<String>,
}

/// PU4: an Agent a scope's pickup could not start, and why.
#[derive(Clone, Debug, Serialize, Deserialize, Type, JsonSchema)]
pub struct PickUpFailure {
    pub id: String,
    pub error: String,
}

/// PU4: what one pickup of a scope started and what failed.
#[derive(Clone, Debug, Serialize, Deserialize, Type, JsonSchema)]
pub struct PickedUp {
    pub started: Vec<super::RailNode>,
    pub failed: Vec<PickUpFailure>,
}

/// PU2 answers with the one Agent started, PU4 with the scope's outcome.
#[derive(Clone, Debug, Serialize, Deserialize, Type, JsonSchema)]
#[serde(untagged)]
pub enum PickUpResult {
    One(Box<super::RailNode>),
    Many(PickedUp),
}

/// PU3: the Workstream's id, or `"project"`, whose live Agents write their notes and stop.
#[derive(Clone, Debug, Serialize, Deserialize, Type, JsonSchema)]
pub struct CallItADayParams {
    pub scope: String,
}

/// PU3: the Agents the call asked for their notes.
#[derive(Clone, Debug, Serialize, Deserialize, Type, JsonSchema)]
pub struct CalledItADay {
    pub asked: Vec<String>,
}

/// PU3: the Agents a call it a day stopped once their notes were written, and those that wrote
/// none in time and keep running.
#[derive(Clone, Debug, Serialize, Deserialize, Type, JsonSchema)]
pub struct DayEnded {
    pub stopped: Vec<String>,
    pub kept: Vec<String>,
}

/// A4452c: a user-requested fresh Mode Agent run. Retries retain `request`.
#[derive(Clone, Debug, Serialize, Deserialize, Type, JsonSchema)]
pub struct ModeRestartParams {
    pub id: String,
    pub request: crate::Text<128, { crate::text::NONEMPTY }>,
    /// U3801: the user's current App choice; omission preserves the Agent's selected choice.
    #[serde(
        default,
        rename = "permissionMode",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(optional, type = PermissionMode)]
    #[schemars(skip)]
    pub permission_mode: Option<PermissionMode>,
    /// U3802: the App's current engine choice; omission keeps the Agent's Adapter.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional, type = String)]
    pub engine: Option<String>,
    /// A36: use the Agent's saved Model when present, then this App default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional, type = String)]
    pub model: Option<String>,
}
