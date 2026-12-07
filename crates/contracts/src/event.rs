use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use specta::Type;

use crate::common::Actor;
use crate::{agent, message, pad, project, terminal, todo, workstream};

/// Pushed to subscribers as a JSON-RPC notification: `{"method":"event","params":<Event>}`.
#[derive(Clone, Debug, Serialize, Deserialize, Type, JsonSchema)]
#[serde(tag = "name", content = "data")]
pub enum EventData {
    #[serde(rename = "workstream.updated")]
    WorkstreamUpdated(workstream::AutoParams),
    #[serde(rename = "ask.changed")]
    AskChanged { ask: Box<crate::ask::Ask> },
    #[serde(rename = "terminal.title")]
    TerminalTitle(terminal::TitleEvent),
    #[serde(rename = "terminal.status")]
    TerminalStatus(terminal::TerminalStatusEvent),
    #[serde(rename = "terminal.exited")]
    TerminalExited(terminal::ExitedEvent),
    /// A Terminal with an owner opened, closed or was forgotten (X11, X12): read `terminal.list`.
    #[serde(rename = "terminal.changed")]
    TerminalChanged,
    /// PH2, PH8, PH9: a phone signed in or out, opened or closed an Agent's Terminal, or a node's No
    /// phone access changed: read `phone.list`, `phone.looking` and `phone.hidden`.
    #[serde(rename = "phone.changed")]
    PhoneChanged,
    /// B53: the Daemon answered a Show request; the App selects the Terminal's owner so the user sees it.
    #[serde(rename = "terminal.shown")]
    TerminalShown(terminal::TerminalId),
    #[serde(rename = "todo.created")]
    TodoCreated(Box<todo::Todo>),
    #[serde(rename = "todo.updated")]
    TodoUpdated(Box<todo::Todo>),
    /// Data restoration only: consumers must not replay creation or external effects.
    #[serde(rename = "todo.restored")]
    TodoRestored(Box<todo::Todo>),
    #[serde(rename = "todo.unblocked")]
    TodoUnblocked(todo::TodoId),
    #[serde(rename = "todo.deleted")]
    TodoDeleted(todo::TodoId),
    /// T20: a comment was added to the Todo; read `todo.comments`.
    #[serde(rename = "todo.commented")]
    TodoCommented(todo::TodoId),
    /// T23: the Todo's comments were marked read.
    #[serde(rename = "todo.commentsRead")]
    TodoCommentsRead(todo::TodoId),
    /// T27: a ref was added to the Todo; read `todo.refs`.
    #[serde(rename = "todo.refAdded")]
    TodoRefAdded(todo::TodoId),
    /// T27: a ref was removed from the Todo.
    #[serde(rename = "todo.refRemoved")]
    TodoRefRemoved(todo::TodoId),
    /// T7708b: the Daemon read the Todo's linked pull request.
    #[serde(rename = "todo.prChecked")]
    TodoPrChecked(todo::PrCheck),
    /// PU3: a call it a day finished: read `stopped` and `kept`.
    #[serde(rename = "agent.callItADay")]
    AgentCallItADay(Box<agent::DayEnded>),
    #[serde(rename = "pad.changed")]
    PadChanged(pad::PadName),
    /// Accepted name change; the original incarnation remains authoritative.
    #[serde(rename = "pad.renamed")]
    PadRenamed {
        incarnation: String,
        name: String,
        previous_name: String,
    },
    #[serde(rename = "pad.deleted")]
    PadDeleted(pad::PadName),
    #[serde(rename = "message.sent")]
    MessageSent(Box<message::Message>),
    #[serde(rename = "message.delivered")]
    MessageDelivered(Box<message::Message>),
    #[serde(rename = "message.dropped")]
    MessageDropped(Box<message::Message>),
    #[serde(rename = "route.changed")]
    RouteChanged(message::Route),
    #[serde(rename = "agent.status")]
    AgentStatus(Box<agent::StatusEvent>),
    #[serde(rename = "agent.channel")]
    AgentChannel(agent::ChannelEvent),
    #[serde(rename = "agent.stray")]
    AgentStray(agent::StrayEvent),
    #[serde(rename = "agent.toolCall")]
    AgentToolCall(Box<agent::ToolCallEvent>),
    /// LH4: the Agent's link set changed; read `agent.links`.
    #[serde(rename = "agent.links")]
    AgentLinks(Box<crate::links::LinksEvent>),
    /// OC8788a: the Agent's Worktree state changed; the Daemon holds it, so the App never asks on a timer.
    #[serde(rename = "agent.worktreeState")]
    AgentWorktreeState(Box<agent::WorktreeStateEvent>),
    /// OC8788e: the Agent's printed commands changed; the Daemon reads the record on from its last byte, so the App never asks per frame.
    #[serde(rename = "agent.printedCommands")]
    AgentPrintedCommands(Box<agent::PrintedCommandsEvent>),
    /// LH20: what the Agent made for the user changed; read `agent.made`.
    #[serde(rename = "agent.made")]
    AgentMade(agent::NodeId),
    /// RE9023: the Agent's memory, CPU or disk moved; read `project.resources`.
    #[serde(rename = "agent.resourcesChanged")]
    AgentResourcesChanged(agent::NodeId),
    /// U504: a matched completed turn, independent of Kind or final text contents.
    #[serde(rename = "agent.completed")]
    AgentCompleted(Completion),
    /// U504: a new publication committed; retries, moves and removals never emit this fact.
    #[serde(rename = "deliverable.published")]
    DeliverablePublished {
        record: Box<crate::deliverable::Deliverable>,
        /// None for a user publication or when no authoritative maker turn was observed.
        completion: Option<Completion>,
    },
    /// Publication metadata committed; read `deliverable.list`.
    /// Older stored invalidations carry no historical publication evidence.
    #[serde(rename = "deliverable.changed")]
    DeliverableChanged,
    #[serde(rename = "rail.changed")]
    RailChanged,
    /// RT8881b: derived values moved on these rows (a Workstream's state, a Door's reach); each is the row as `rail.tree` presents it, so a client applies it and reads nothing.
    #[serde(rename = "rail.nodesChanged")]
    RailNodesChanged(Vec<agent::RailNode>),
    /// A2741a: the exact destination and name committed under the Rail mutation lock.
    /// RF8741a: a removal's stop or delete failed after its reply; the rows are back on the Rail.
    /// `text` is one line the App shows beside them.
    #[serde(rename = "rail.removalFailed")]
    RailRemovalFailed {
        operation: String,
        ids: Vec<String>,
        text: String,
        /// RM9142a: the step that failed and its error, per failed Agent; the App shows it only in a details line.
        causes: Vec<RemovalCause>,
    },
    /// AF1, AF2: an Agent's draft report was saved (`draft` set) or discarded (`draft` absent).
    #[serde(rename = "feedback.drafted")]
    FeedbackDrafted {
        agent: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        draft: Option<crate::feedback::Draft>,
    },
    #[serde(rename = "rail.renamed")]
    RailRenamed { id: String, name: String },
    #[serde(rename = "project.requested")]
    ProjectRequested(project::Requested),
    /// A3195: the Queue or the Project's cap changed; read `workstream.queue`.
    #[serde(rename = "workstream.queueChanged")]
    WorkstreamQueueChanged,
    /// UA7: the User actions changed (a load, reload or removal); read `action.userList`.
    #[serde(rename = "action.userChanged")]
    ActionUserChanged,
    /// UA2, UA6, UA8: an Extension failed; the App shows one Toast.
    #[serde(rename = "extension.problem")]
    ExtensionProblem(crate::action::ExtensionProblem),
    /// EP8: an Extension's panel is a new render; read `panel.read`. Nothing is raised: no Toast,
    /// badge, count or Inbox row.
    #[serde(rename = "panel.changed")]
    PanelChanged { dir: String, render: String },
    /// MC40, MC41: the Config's look or keys changed; read `config.read`.
    #[serde(rename = "config.changed")]
    ConfigChanged,
    /// MC40, MC41: a Config file was refused; the App shows one Toast.
    #[serde(rename = "config.problem")]
    ConfigProblem(crate::config::ConfigProblem),
}

#[derive(Clone, Debug, Serialize, Deserialize, Type, JsonSchema)]
pub struct Event {
    /// The Event number: set on every saved Event (D10).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional, type = specta_typescript::Number)]
    pub seq: Option<u64>,
    pub actor: Actor,
    #[serde(flatten)]
    pub data: EventData,
}

/// U504: authoritative turn identity, shared by completion and publication evidence.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Type, JsonSchema)]
pub struct Completion {
    pub maker: String,
    pub attempt: String,
    pub turn: String,
}

/// RM9142a: the step of a removal that failed after its reply.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Type, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum RemovalStep {
    Stop,
    Save,
    Delete,
}

/// RM9142a: why one Agent's removal failed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Type, JsonSchema)]
pub struct RemovalCause {
    pub id: String,
    pub step: RemovalStep,
    pub message: String,
}
