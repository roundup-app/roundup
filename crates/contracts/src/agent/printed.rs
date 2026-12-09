use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use specta::Type;

/// U7889a: the shell commands an Agent printed, in the order it printed them, each once.
#[derive(Clone, Debug, Serialize, Deserialize, Type, JsonSchema)]
pub struct PrintedCommands {
    pub commands: Vec<String>,
    /// TR8929e: when, in seconds since the Unix epoch, the Daemon read the record behind `commands`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional, type = specta_typescript::Number)]
    pub read_at: Option<u64>,
}

/// OC8788e: the printed commands of one Agent, sent when the list changes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Type, JsonSchema)]
pub struct PrintedCommandsEvent {
    pub id: String,
    pub commands: Vec<String>,
    /// TR8929e: as `PrintedCommands::read_at`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional, type = specta_typescript::Number)]
    pub read_at: Option<u64>,
}
