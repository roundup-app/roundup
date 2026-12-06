//! Links (LK1–LK3, `scenarios/rup-ext.md`): `link.read` returns the object a `roundup://` URL names.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use specta::Type;

use crate::agent::{Digest, NodeKind, RailNode};
use crate::deliverable::{Deliverable, Resolution};
use crate::pad::Pad;
use crate::terminal::Screen;
use crate::todo::Todo;
use crate::workstream::ClearKind;

/// LK1: `roundup://<kind>/<id>?project=<key>`, `id` and `key` percent-encoded.
#[must_use]
pub fn object_link(kind: &str, id: &str, key: &str) -> String {
    use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};
    const UNRESERVED: &AsciiSet = &NON_ALPHANUMERIC
        .remove(b'-')
        .remove(b'_')
        .remove(b'.')
        .remove(b'~');
    format!(
        "roundup://{kind}/{}?project={}",
        utf8_percent_encode(id, UNRESERVED),
        utf8_percent_encode(key, UNRESERVED)
    )
}

/// LK1: the link to `node` of the Project whose key is `key`, `id` and `key` percent-encoded;
/// `None` for a Group, which has none. `link.read` serves an Agent under `agent` and a Workstream
/// under `workstream`.
#[must_use]
pub fn node_link(key: &str, node: &RailNode) -> Option<String> {
    let kind = match node.kind() {
        NodeKind::Agent => "agent",
        NodeKind::Workstream => "workstream",
        NodeKind::Group | NodeKind::Extension => return None,
    };
    Some(object_link(kind, &node.id, key))
}

/// `roundup://<kind>/<id>?project=<key>`, `<kind>` one of `pad`, `walk` (a Pad's name, read as the Pad), `todo`, `agent`, `workstream`, `terminal`, `deliverable`, `restore` (a clear's operation key).
#[derive(Clone, Debug, Serialize, Deserialize, Type, JsonSchema)]
pub struct LinkUrl {
    pub url: String,
}

/// LK4: a Pad heading as the Pad writes it and the text under it.
#[derive(Clone, Debug, Serialize, Deserialize, Type, JsonSchema)]
pub struct Section {
    pub heading: String,
    pub text: String,
}

/// LK2: the object's content now, composed from the method that reads that kind. A Door's
/// `digest` is `null` for an Agent that is no Door. DV6 publication links resolve the recorded
/// revision or explicit current external target, rather than the mutable authoring source.
#[derive(Clone, Debug, Serialize, Deserialize, Type, JsonSchema)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum LinkContent {
    Deliverable {
        record: Deliverable,
        resolution: Resolution,
    },
    Pad {
        id: String,
        pad: Pad,
        /// LK4: the section a `#<heading>` link names; absent for a link to the whole Pad.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional, type = Section)]
        section: Option<Section>,
    },
    Todo {
        id: String,
        todo: Todo,
    },
    Agent {
        id: String,
        node: RailNode,
        digest: Option<Digest>,
    },
    Workstream {
        id: String,
        node: RailNode,
        children: Vec<String>,
    },
    Terminal {
        id: String,
        screen: Screen,
    },
    /// SCL8683: a clear's items, `id` the clear's operation key, `project` the key its removals are restored under.
    Restore {
        id: String,
        project: String,
        items: Vec<RestoreItem>,
    },
}

/// SCL8683: one item a clear removed, `operation` the key that restores it and `restorable` false once it is restored or gone.
#[derive(Clone, Debug, Serialize, Deserialize, Type, JsonSchema)]
pub struct RestoreItem {
    pub kind: ClearKind,
    pub id: String,
    pub name: String,
    pub operation: String,
    pub restorable: bool,
}

/// U5239e: the user's shortcut overrides, one press per action name, written to the file at an absolute `path`.
#[derive(Clone, Debug, Serialize, Deserialize, Type, JsonSchema)]
pub struct ShortcutFileExport {
    pub path: String,
    pub keys: std::collections::BTreeMap<String, String>,
}
