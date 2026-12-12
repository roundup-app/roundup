use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use specta::Type;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Type, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum ActorKind {
    User,
    Agent,
    Ext,
    /// SH1: an accepted person on another Mac. `id` is their GitHub login, lower case.
    Guest,
}

/// Who makes a call. `parent` is the Agent that started it, if any; a Guest's `parent` names the Guest's own Agent when one made the call.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Type, JsonSchema)]
pub struct Actor {
    pub kind: ActorKind,
    pub id: String,
    pub parent: Option<String>,
}

/// An owner input: an explicit Actor, or `me`, an exact Rail name, `name:<Rail name>` or a canonical Agent id.
/// The Daemon resolves it before dispatch; stored owners are always Actors.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Type, JsonSchema)]
#[serde(untagged)]
pub enum Owner {
    Actor(Actor),
    Agent(String),
}

impl Owner {
    /// Stores refuse unresolved selectors rather than persisting a name as an identity.
    pub fn into_actor(self) -> Result<Actor, crate::Error> {
        match self {
            Self::Actor(actor) => Ok(actor),
            Self::Agent(_) => Err(crate::Error::UnresolvedOwner),
        }
    }
}

impl Actor {
    pub fn user() -> Self {
        Self {
            kind: ActorKind::User,
            id: "you".into(),
            parent: None,
        }
    }

    /// The Daemon itself, for events no client call caused.
    pub fn daemon() -> Self {
        Self {
            kind: ActorKind::Ext,
            id: "rupd".into(),
            parent: None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Type, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    Error,
    NeedsYou,
    Blocked,
    Working,
    Idle,
    Done,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Type, JsonSchema)]
pub struct Status {
    pub kind: Kind,
    pub label: String,
    /// Milliseconds since the Unix epoch.
    #[specta(type = specta_typescript::Number)]
    pub since: i64,
    /// U3566c: a canonical nonnegative decimal counting the Agent's published finishes (direct
    /// `working` to `idle` or `done` transitions); `"0"` for a Workstream aggregate.
    pub finished: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Type, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum Verb {
    Read,
    Wrote,
}

/// One logged read or write of a Todo, Pad or Agent order. `item` is `todo:<id>`, `pad:<name>` or `agent:<id>`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Type, JsonSchema)]
pub struct Touch {
    pub actor: Actor,
    pub verb: Verb,
    pub item: String,
    #[specta(type = specta_typescript::Number)]
    pub at: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize, Type, JsonSchema)]
pub struct IdentifyParams {
    pub actor: Actor,
}

/// `app.attest`'s params: the secret the Daemon wrote to the App that started it (EP1).
#[derive(Clone, Debug, Serialize, Deserialize, Type, JsonSchema)]
pub struct AttestParams {
    pub secret: String,
}

/// `events.subscribe`'s answer: the highest Event number saved when it was accepted, 0 for an empty log (I9).
#[derive(Clone, Debug, Serialize, Deserialize, Type, JsonSchema)]
pub struct SubscribeResult {
    #[specta(type = specta_typescript::Number)]
    pub head: u64,
}

/// `events.subscribe`: with `after`, replay every saved Event numbered above it, then stream live (D11).
#[derive(Clone, Debug, Default, Serialize, Deserialize, Type, JsonSchema)]
pub struct SubscribeParams {
    #[serde(default)]
    #[specta(optional, type = specta_typescript::Number)]
    pub after: Option<u64>,
    /// Replay every kept Event, decided atomically with appends. Cannot be combined with `after`.
    #[serde(default)]
    #[specta(optional)]
    pub kept: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, Type, JsonSchema)]
pub struct HistoryParams {
    pub item: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, Type, JsonSchema)]
pub struct TouchedParams {
    pub actor_id: String,
}

/// The existing daemon.ping reply; its literal true marker never changes the wire boolean.
#[derive(Serialize, Deserialize, Type, JsonSchema)]
pub struct Ping {
    #[specta(type = Pong)]
    pub pong: bool,
    pub pid: u32,
    pub project: String,
    #[serde(rename = "projectKey")]
    pub project_key: String,
    pub contract: ContractFingerprint,
}

/// What a `daemon.busy` row counts: an RPC method, a periodic pass, or (FC8936a) the CPU of the threads of one kind (`runtime`, `watcher`, `blocking`) and of waited children (`child`), or one child process kind (`spawn`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Type, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum BusyKind {
    Method,
    Pass,
    Spawn,
    Runtime,
    Watcher,
    Blocking,
    Child,
}

/// One row of `daemon.busy`: what a method or pass did since the Daemon started. `wall_ms` is wall-clock
/// time from entry to return, waits included; `cpu_ms` is the CPU the call used, the CPU of the threads
/// that ran it plus that of the children it waited for.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Type, JsonSchema)]
pub struct BusyRow {
    pub name: String,
    pub kind: BusyKind,
    #[specta(type = specta_typescript::Number)]
    pub calls: u64,
    pub wall_ms: f64,
    pub cpu_ms: f64,
}

#[derive(Serialize, Deserialize, Type, JsonSchema)]
pub struct ContractFingerprint {
    pub fingerprint: String,
}

struct Pong;
impl Type for Pong {
    fn definition(_: &mut specta::Types) -> specta::datatype::DataType {
        specta::datatype::DataType::Reference(specta_typescript::define("true"))
    }
}

/// Structured JSON-RPC error data a caller acts on: Event replay recovery, or a link another Project owns.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Type, JsonSchema)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum RpcErrorData {
    EventsExpired {
        /// The oldest Event number the authoritative log still retains.
        #[specta(type = specta_typescript::Number)]
        oldest: u64,
    },
    /// `link.read` names an object of another Project; the Daemon of the link's Project answers it.
    OtherProject,
    /// A failed cross-Project launch retained its row and Worktree; inspect it before retrying.
    StartFailed {
        path: String,
        id: String,
        cause: String,
    },
    UndoParent {
        id: String,
        name: String,
    },
    UndoIdentity {
        id: String,
        name: String,
    },
    UndoPadName {
        name: String,
    },
}
