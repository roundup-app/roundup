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
}

/// A Pad the step reads, with the Revision the Mac read.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Type, JsonSchema)]
pub struct CiPad {
    pub name: String,
    pub text: String,
    #[specta(type = specta_typescript::Number)]
    pub revision: u64,
}

/// The Extension a run loads: its folder, and the capabilities the user's approval granted it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Type, JsonSchema)]
pub struct CiExtension {
    pub folder: String,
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
}
