//! EP3: every frame between rupd and an Extension, and the `Panel`. One definition writes the JSON
//! schemas under `contracts/generated/extension/` (`schemas`) and, through specta, the App's
//! catalogue types. The interface only grows: `tests/ext_accretion.rs` holds it to the snapshots in
//! `contracts/extension/history/`.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use specta::Type;
use std::collections::BTreeMap;

/// The most characters a `health` note holds.
pub const MAX_NOTE: u32 = 80;

/// The most characters a label, heading or text of a component holds.
pub const MAX_LABEL: u32 = 200;

/// The element kinds roundup draws, as `hello.components` names them.
pub const COMPONENTS: [&str; 18] = [
    "stack",
    "heading",
    "text",
    "row",
    "chip",
    "button",
    "input",
    "wait-row",
    "step-track",
    "decision-head",
    "fact-row",
    "value-chip",
    "choice-row",
    "error-excerpt",
    "action-bar",
    "history-fold",
    "sentence",
    "statechart",
];

/// EPC8068a: the most characters an `error-excerpt`'s full text holds.
pub const MAX_EXCERPT: u32 = 4000;

/// EPC8068a: the most steps a `step-track` holds, and the most run outcomes a `history-fold` strips.
pub const MAX_STEPS: u32 = 12;
pub const MAX_OUTCOMES: u32 = 40;

/// EP25: the most states and arrows a `statechart` holds.
pub const MAX_CHART_STATES: u32 = 40;
pub const MAX_CHART_ARROWS: u32 = 160;

/// EPC8068a: the runs a `history-fold` lists by name; the rest are its `earlier` count.
pub const MAX_RECENT: u32 = 3;

/// What an Extension declares it uses (`uses`) and roundup states it offers (`hello`).
#[derive(
    Clone,
    Copy,
    Debug,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    Serialize,
    Deserialize,
    Type,
    JsonSchema,
)]
pub enum Capability {
    #[serde(rename = "panel")]
    Panel,
    #[serde(rename = "service")]
    Service,
    #[serde(rename = "agents.place")]
    AgentsPlace,
    #[serde(rename = "agents.settings")]
    AgentsSettings,
    /// EP19, EP21: an Ask the owner sent to the Extension's Mode.
    #[serde(rename = "asks")]
    Asks,
    /// HU3: a Todo's owner may be the Extension's own stdio Actor, which holds it on a lease.
    #[serde(rename = "todos.own")]
    TodosOwn,
    /// HU26: `github.prCreate`, `github.branchRules` and `github.prAutoMerge`, through the owner's `gh`.
    #[serde(rename = "github")]
    Github,
    /// HU13: `$.ci.start` and `$.ci.stop`, which start, answer and cancel a Todo's CI run through the owner's `gh`.
    #[serde(rename = "ci")]
    Ci,
}

/// EP5: what one Extension folder asked (`uses`), what the Daemon granted it and what waits for the owner.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Type, JsonSchema)]
pub struct ExtensionCapabilities {
    pub dir: String,
    pub name: String,
    pub asked: Vec<Capability>,
    pub granted: Vec<Capability>,
    pub waiting: Vec<Capability>,
    /// It declares settings, so its page has the switch that grants its set; no alert asks for it.
    pub switch: bool,
}

/// `extension.approve`'s params: what the owner's prompt showed, which must still be what the
/// folder's manifest says.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Type, JsonSchema)]
pub struct ApproveParams {
    pub dir: String,
    pub name: String,
    pub uses: Vec<Capability>,
}

/// HU61: one entry of a manifest's `commands`: `rup <extension> <name>` runs the action
/// `<extension>.<name>` with these arguments.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Type, JsonSchema)]
pub struct CommandDecl {
    pub name: String,
    pub summary: String,
    #[serde(default)]
    pub args: Vec<crate::action::ActionArg>,
}

/// HU9: the type of a setting an Extension's manifest declares.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Type, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum SettingKind {
    Bool,
    Count,
    Choice,
    Text,
}

/// HU9: one entry of a manifest's `settings`: its default is of its `type`, and a `choice` lists
/// the values it takes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Type, JsonSchema)]
pub struct SettingDecl {
    pub name: String,
    pub label: String,
    #[serde(rename = "type")]
    pub kind: SettingKind,
    #[specta(type = specta_typescript::Unknown)]
    pub default: Value,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional)]
    pub choices: Option<Vec<String>>,
    /// The row applies only while another setting has this value; its stored value is kept
    /// while it does not.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional)]
    pub when: Option<SettingWhen>,
}

/// HU9: the value of another setting that a setting's row waits for.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Type, JsonSchema)]
pub struct SettingWhen {
    pub setting: String,
    #[specta(type = specta_typescript::Unknown)]
    pub equals: Value,
}

/// HU9: a declared setting with the value this Project holds for it (the default until set).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Type, JsonSchema)]
pub struct SettingValue {
    #[serde(flatten)]
    pub decl: SettingDecl,
    #[specta(type = specta_typescript::Unknown)]
    pub value: Value,
}

/// HU9: `extension.settings`' params.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Type, JsonSchema)]
pub struct SettingsRead {
    pub dir: String,
}

/// HU9: an Extension's on or off in this Project, and its settings there.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Type, JsonSchema)]
pub struct ExtensionSettings {
    pub dir: String,
    pub on: bool,
    /// The one line its manifest gives for what it does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional)]
    pub description: Option<String>,
    /// EP5: what its manifest asks that the Mac's record does not yet grant.
    pub waiting: Vec<Capability>,
    pub settings: Vec<SettingValue>,
}

/// HU9: `extension.setSetting`'s params.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Type, JsonSchema)]
pub struct SetSettingParams {
    pub dir: String,
    pub name: String,
    #[specta(type = specta_typescript::Unknown)]
    pub value: Value,
}

/// HU9: `extension.setOn`'s params.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Type, JsonSchema)]
pub struct SetOnParams {
    pub dir: String,
    pub on: bool,
}

/// HU9: what `extension.setOn` leaves for the owner: the capabilities still waiting for the
/// approval (EP5), which the App asks about once; empty when the approval holds.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Type, JsonSchema)]
pub struct SetOnResult {
    pub waiting: Vec<Capability>,
}

/// EP9: what the App sends when the owner presses a button: the render it drew, the element and
/// the values of the panel's inputs. The action and its arguments are never the App's to send.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Type, JsonSchema)]
pub struct PanelClick {
    pub render: String,
    pub element: String,
    #[serde(default)]
    #[specta(type = BTreeMap<String, specta_typescript::Unknown>)]
    pub inputs: Value,
}

/// EP14: the Extension folder `extension.restart`, `extension.stop` and `extension.start` act on.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Type, JsonSchema)]
pub struct SupervisionParams {
    pub dir: String,
}

/// EP8: what the App reads to draw one Extension's panel.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Type, JsonSchema)]
pub struct PanelRead {
    pub dir: String,
}

/// EP8: the panel an Extension shows now, if any, and its latest `health` note.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Type, JsonSchema)]
pub struct CurrentPanel {
    pub dir: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional)]
    pub render: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional)]
    pub panel: Option<Panel>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional)]
    pub health: Option<String>,
}

/// How a chip reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Type, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Tone {
    Neutral,
    Waiting,
    Fault,
    /// EP24: landed, drawn green.
    Pass,
    /// EP24: waiting for no one, drawn grey.
    Quiet,
}

/// EPC8068b: the closed, add-only list of icons a panel names; roundup draws each one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Type, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum Icon {
    ScanEye,
    ListChecks,
    FileDiff,
    MessageSquareText,
    Scale,
    SquareTerminal,
    File,
    TriangleAlert,
    Gauge,
    History,
    MessageCircleQuestion,
    Split,
    Search,
    FlaskConical,
    CircleCheck,
    CircleX,
    Contrast,
    RotateCcw,
    MessageSquareDiff,
    SquarePen,
    SquareStop,
    GitPullRequest,
    Wrench,
    /// EP24
    LoaderCircle,
    /// EP24
    Clock,
    /// EP24
    Hourglass,
}

/// EPC8068a: how a fact or a run ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Type, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Glyph {
    Pass,
    Fail,
    Partial,
    None,
}

/// EPC8068a: how a value or a step reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Type, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Shade {
    Text,
    Amber,
    Red,
}

/// EPC8068a: the run that settled a `choice-row`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Type, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Settling {
    Find,
    Spike,
}

/// What a button does when the user presses it: the Extension's action `name` with `args`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Type, JsonSchema)]
pub struct PanelAction {
    #[schemars(length(max = 200))]
    pub name: String,
    #[serde(default)]
    #[specta(type = BTreeMap<String, specta_typescript::Unknown>)]
    pub args: Value,
    /// EP20: the press opens the Ask bar on the item and sends nothing; `name` is then `ask`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional)]
    pub ask: Option<AskAction>,
    /// HU7: the press answers the open question of `todo` with `choice` through the App's `todo.answer` and sends nothing; `name` is then `answer`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional)]
    pub answer: Option<AnswerAction>,
    /// HU105: the press opens the Agent's view through the App and sends nothing; `name` is then `open`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional)]
    pub open: Option<OpenAction>,
}

/// EP24: one part of a `sentence`: its `text`, in `tone` when it has one, and, with `link`, a press that
/// chooses the `wait-row` that id names.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Type, JsonSchema)]
pub struct SentencePart {
    #[schemars(length(max = 200))]
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional)]
    pub tone: Option<Shade>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional)]
    pub link: Option<String>,
}

/// EP25: one state of a `statechart`: its label, how many times the run entered it, and what pressing it does.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Type, JsonSchema)]
pub struct ChartState {
    #[schemars(length(max = 200))]
    pub id: String,
    #[schemars(length(max = 200))]
    pub label: String,
    pub visits: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional)]
    pub open: Option<OpenAction>,
}

/// EP25: one arrow of a `statechart`, and whether the run took it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Type, JsonSchema)]
pub struct ChartArrow {
    #[schemars(length(max = 200))]
    pub from: String,
    #[schemars(length(max = 200))]
    pub to: String,
    pub taken: bool,
}

/// EP25: how a `statechart`'s current state reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Type, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum ChartTone {
    Accent,
    Amber,
    Red,
}

/// HU105: the Agent an open action shows.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Type, JsonSchema)]
pub struct OpenAction {
    #[schemars(length(max = 200))]
    pub agent: String,
}

/// HU7: the Todo and the choice an answer action answers with.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Type, JsonSchema)]
pub struct AnswerAction {
    pub todo: u32,
    #[schemars(length(max = 200))]
    pub choice: String,
}

/// EP20: the item an ask action opens the Ask bar on.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Type, JsonSchema)]
pub struct AskAction {
    #[schemars(length(max = 200))]
    pub item: String,
}

/// One element of a `Panel`: plain text only, no markup, link or image. Children name other
/// elements by id.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Type, JsonSchema)]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Element {
    Stack {
        #[serde(default)]
        children: Vec<String>,
    },
    Heading {
        #[schemars(length(max = 200))]
        text: String,
        /// EP24: the line's ink; with one, the heading is drawn as the panel's first line.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional)]
        tone: Option<Shade>,
    },
    Text {
        #[schemars(length(max = 200))]
        text: String,
    },
    Row {
        #[schemars(length(max = 200))]
        title: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional)]
        #[schemars(length(max = 200))]
        since: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional)]
        chip: Option<String>,
        #[serde(default)]
        children: Vec<String>,
    },
    Chip {
        #[schemars(length(max = 200))]
        text: String,
        tone: Tone,
    },
    Button {
        #[schemars(length(max = 200))]
        label: String,
        action: PanelAction,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional)]
        icon: Option<Icon>,
    },
    Input {
        #[schemars(length(max = 200))]
        label: String,
        #[schemars(length(max = 200))]
        name: String,
    },
    /// EPC8068a: one wait of the list; its children are the open wait's detail.
    WaitRow {
        icon: Icon,
        #[schemars(length(max = 200))]
        title: String,
        #[serde(default)]
        children: Vec<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional)]
        selected: Option<bool>,
        /// EP24: the id of a `chip` drawn at the row's end.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional)]
        chip: Option<String>,
        /// EP24: how the row's icon reads.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional)]
        tone: Option<Tone>,
    },
    /// EP24: a line of parts, each plain text or a link that chooses a `wait-row`.
    Sentence {
        #[schemars(length(max = 200))]
        parts: Vec<SentencePart>,
    },
    /// EPC8068a: the steps of a run, where it stands and which passed.
    StepTrack {
        #[schemars(length(max = 12))]
        steps: Vec<String>,
        at: u32,
        #[serde(default)]
        passed: Vec<u32>,
        /// HU105: what pressing each step does, by step; a step with none is not pressed.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[specta(optional)]
        actions: Vec<Option<PanelAction>>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional)]
        tone: Option<Shade>,
        #[schemars(length(max = 200))]
        label: String,
    },
    /// EP25: a state machine drawn whole, the path a run took lit, and the one state it is in; the App lays it out.
    Statechart {
        #[schemars(length(max = 40))]
        states: Vec<ChartState>,
        #[schemars(length(max = 160))]
        arrows: Vec<ChartArrow>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional)]
        current: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional)]
        tone: Option<ChartTone>,
    },
    /// EPC8068a: the one question of a wait and, optionally, why it is asked.
    DecisionHead {
        #[schemars(length(max = 200))]
        question: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional)]
        #[schemars(length(max = 200))]
        reason: Option<String>,
    },
    /// EPC8068a: one fact of a wait.
    FactRow {
        icon: Icon,
        #[schemars(length(max = 200))]
        label: String,
        glyph: Glyph,
        #[schemars(length(max = 200))]
        value: String,
        #[serde(default)]
        mono: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional)]
        #[schemars(length(max = 200))]
        note: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional)]
        tone: Option<Shade>,
    },
    /// EPC8068a: a short value with a tone.
    ValueChip {
        #[schemars(length(max = 200))]
        text: String,
        tone: Shade,
    },
    /// EPC8068a: one choice, picked or settled by a run, and the option it beat.
    ChoiceRow {
        #[schemars(length(max = 200))]
        title: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional)]
        #[schemars(length(max = 200))]
        pick: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional)]
        run: Option<Settling>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional)]
        #[schemars(length(max = 200))]
        beat: Option<String>,
    },
    /// EPC8068a: an error's first line, how many lines are hidden and the full text.
    ErrorExcerpt {
        #[schemars(length(max = 200))]
        first: String,
        hidden: u32,
        #[schemars(length(max = 4000))]
        full: String,
    },
    /// EPC8068a: the buttons of a wait; `default` names the filled one among the children.
    ActionBar {
        default: String,
        children: Vec<String>,
    },
    /// EPC8068a: the runs behind one fold.
    HistoryFold {
        #[schemars(length(max = 200))]
        summary: String,
        #[schemars(length(max = 40))]
        outcomes: Vec<Glyph>,
        #[schemars(length(max = 3))]
        recent: Vec<String>,
        earlier: u32,
    },
}

/// A panel is data: a `root` element id and the `elements` by id, drawn by roundup's own components.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Type, JsonSchema)]
pub struct Panel {
    pub root: String,
    pub elements: BTreeMap<String, Element>,
}

/// Why roundup did not draw a panel.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Type, JsonSchema)]
pub struct Refused {
    pub code: String,
    pub cause: String,
}

/// An error the host answers a `call` with.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Type, JsonSchema)]
pub struct CallError {
    #[specta(type = specta_typescript::Number)]
    pub code: i64,
    pub message: String,
}

/// Why roundup stops an Extension.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Type, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum StopReason {
    User,
    Reload,
    Rupd,
}

/// Who pressed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Type, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum By {
    User,
}

/// Through what the press came.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Type, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Via {
    App,
}

/// A frame an Extension writes, one JSON line, `t` naming it. A reader ignores a `t` it does not know.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Type, JsonSchema)]
#[serde(tag = "t", rename_all = "camelCase")]
pub enum FromExtension {
    /// `register` finished: the declared actions.
    Registered {
        #[serde(default)]
        #[specta(type = Vec<BTreeMap<String, specta_typescript::Unknown>>)]
        actions: Vec<Value>,
    },
    /// A `$` call for the host to answer.
    Call {
        #[specta(type = specta_typescript::Number)]
        id: u64,
        path: String,
        #[serde(default)]
        #[specta(type = specta_typescript::Unknown)]
        params: Value,
    },
    /// One run's end.
    Result {
        #[specta(type = specta_typescript::Number)]
        id: u64,
        #[serde(default)]
        #[specta(type = specta_typescript::Unknown)]
        answer: Value,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional)]
        failure: Option<String>,
    },
    /// `register` threw.
    Failed {
        #[serde(default)]
        cause: String,
    },
    /// The panel to draw for Ask `ask`.
    Show { ask: u32, panel: Panel },
    /// A line of the Extension's own state.
    Health {
        #[schemars(length(max = 80))]
        note: String,
    },
}

/// What a `todo` frame says (HU4).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Type, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum TodoEvent {
    /// The Extension became the Todo's owner.
    Owned,
    /// Its lease lapsed and the Todo went back to whoever made it owner.
    Lapsed,
    /// The user or an Agent made someone else the owner (HU4); never on its own `todo.ask`.
    Taken,
    /// The user answered its question (HU5); the frame's `answer` holds the answer.
    Answered,
    /// HU27: a CI step is ready to land and its pull request waits to be opened; the frame's `branch` names it.
    Ready,
    /// HU68: the last open blocker of a Todo the Extension owns is done.
    Unblocked,
}

/// HU27: a pushed branch whose pull request roundup opens. `title` and `body` are the landing
/// step's own summary of the change and quote no Todo thread.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Type, JsonSchema)]
pub struct ReadyChange {
    pub branch: String,
    pub base: String,
    pub title: String,
    pub body: String,
}

/// What an `agent` frame says (HU4b).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Type, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum AgentEvent {
    /// The Agent the Extension started ended.
    Ended,
    /// HU86: the Agent the Extension started finished its turn and waits; sent once per turn end.
    Idle,
}

/// How an Agent ended, in an `agent` frame (HU4b).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Type, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum AgentResult {
    Done,
    Error,
}

/// A frame roundup writes to an Extension. An Extension ignores a `t` it does not know.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Type, JsonSchema)]
#[serde(tag = "t", rename_all = "camelCase")]
pub enum ToExtension {
    /// What roundup offers, what this Extension is granted and the component kinds it draws.
    Hello {
        offers: Vec<Capability>,
        granted: Vec<Capability>,
        components: Vec<String>,
    },
    /// Run the action `name`.
    Run {
        #[specta(type = specta_typescript::Number)]
        id: u64,
        name: String,
        #[specta(type = BTreeMap<String, specta_typescript::Unknown>)]
        args: Value,
    },
    /// The answer of a `call`: `result`, or `error`.
    CallResult {
        #[specta(type = specta_typescript::Number)]
        id: u64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional, type = specta_typescript::Unknown)]
        result: Option<Value>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional)]
        error: Option<CallError>,
    },
    /// The answer of a `show`: `render`, or `refused`.
    Shown {
        ask: u32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional)]
        render: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional)]
        refused: Option<Refused>,
    },
    /// The user pressed a button of render `render`.
    Click {
        id: String,
        render: String,
        element: String,
        action: String,
        #[specta(type = BTreeMap<String, specta_typescript::Unknown>)]
        args: Value,
        #[specta(type = BTreeMap<String, specta_typescript::Unknown>)]
        inputs: Value,
        by: By,
        via: Via,
    },
    /// EP19: the owner's Ask to the Extension's Mode, sent only from the attested App.
    Ask {
        id: String,
        text: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional)]
        item: Option<String>,
        by: By,
        via: Via,
    },
    /// HU4: a Todo changed hands for an Extension granted `todos.own`. `hold` is the hold's id.
    Todo {
        id: u32,
        #[specta(type = specta_typescript::Number)]
        hold: u64,
        event: TodoEvent,
        /// HU5: the user's text or choice, on `answered` only.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional)]
        answer: Option<String>,
        /// HU27: the change to open a pull request for, on `ready` only.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional)]
        ready: Option<ReadyChange>,
    },
    /// HU4b: an Agent an Extension granted `todos.own` started ended.
    Agent {
        event: AgentEvent,
        agent: String,
        result: AgentResult,
    },
    /// The Extension ends.
    Stop { reason: StopReason },
}

/// The schemas of both directions, `(from_extension, to_extension)`, as
/// `contracts/generated/extension/{fromExtension,toExtension}.schema.json` hold them. Prose is
/// left out, so editing a doc comment is no change of the interface.
#[must_use]
pub fn schemas() -> (Value, Value) {
    fn bare(mut schema: Value) -> Value {
        fn strip(value: &mut Value) {
            match value {
                Value::Object(map) => {
                    if map.get("description").is_some_and(Value::is_string) {
                        map.remove("description");
                    }
                    map.values_mut().for_each(strip);
                }
                Value::Array(items) => items.iter_mut().for_each(strip),
                _ => {}
            }
        }
        strip(&mut schema);
        schema
    }
    (
        bare(schemars::schema_for!(FromExtension).to_value()),
        bare(schemars::schema_for!(ToExtension).to_value()),
    )
}
