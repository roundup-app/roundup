//! PH1 to PH9: what Settings › Phone, the Rail's phone mark and No phone access read and do.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use specta::Type;

/// PH1: the switch "Answer from your phone".
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Type, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PhoneSwitch {
    pub on: bool,
}

/// PH2: what Add a phone shows.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Type, JsonSchema)]
pub struct PhoneAdd {
    /// The plain-HTTP address of the certificate, open for 2 minutes.
    pub certificate_url: String,
    /// The one-time Sign in code, good for 2 minutes.
    pub sign_in_code: String,
    /// The address the Sign in QR code holds: the page's HTTPS address and the code.
    pub sign_in_url: String,
    /// The certificate's SHA-256 fingerprint.
    pub fingerprint: String,
}

/// PH2, PH8: the Agent a phone has open.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Type, JsonSchema)]
pub struct PhoneOpen {
    /// The Agent's Rail id.
    pub agent: String,
    /// The Agent's Rail name.
    pub name: String,
}

/// PH2: one signed-in phone.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Type, JsonSchema)]
pub struct PhoneSession {
    pub id: u32,
    /// What the phone calls itself.
    pub name: String,
    pub open: Option<PhoneOpen>,
    /// Seconds since the phone was last seen.
    pub last_seen_secs: u32,
}

/// PH8: a phone that has an Agent's Terminal open.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Type, JsonSchema)]
pub struct PhoneLook {
    pub phone: u32,
    /// The phone's name, for the tooltip "Open on <phone>".
    pub name: String,
    /// The Agent's Rail id.
    pub agent: String,
}

/// PH2, PH8: names one signed-in phone, to sign it out or to disconnect it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Type, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PhoneId {
    pub id: u32,
}

/// PH9: No phone access on one node.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Type, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NoPhoneAccess {
    /// The node's Rail id.
    pub node: String,
    pub on: bool,
}
