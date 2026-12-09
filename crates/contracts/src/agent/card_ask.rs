//! A8666a: one of the user's asks that an Agent's moo card lists.
use super::*;

/// A Card ask: the user's words, where it is and its proof when it has one, as the card holds them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Type, JsonSchema)]
pub struct CardAsk {
    pub ask: String,
    #[serde(default, rename = "where", skip_serializing_if = "Option::is_none")]
    #[specta(optional, type = String)]
    pub where_: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional, type = String)]
    pub proof: Option<String>,
}
