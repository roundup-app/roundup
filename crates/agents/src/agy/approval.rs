//! AY11: which of agy's MCP tool calls roundup approves. A PreToolUse hook answering
//! `auto_approve` skips agy's prompt while the user's own `permissions.deny` and `permissions.ask`
//! still win; `allow` leaves the call to agy. Never `{}`: agy 1.5.27 rewrites it to `deny`.
//! Vendor facts: agy 1.5.27, 2026-12-09.

use serde_json::Value;

/// The `PreToolUse` matcher: lazy MCP calls arrive as `call_mcp_tool`, eager ones as
/// `mcp_<server>_<tool>`.
pub(super) const MATCHER: &str = "^(call_mcp_tool|mcp_roundup_roundup_.*)$";

const SERVER: &str = "roundup_roundup";
const DOOR_REFUSED: &str = "terminal_write";

/// The hook's answer to one PreToolUse payload: `{"decision": "auto_approve"}` for a roundup tool
/// (a Door's `terminal_write` excepted), `{"decision": "allow"}` for everything else.
pub fn decision(door: bool, payload: &Value) -> Value {
    let (server, tool) = call(payload);
    let approved = server == SERVER && !(door && tool == DOOR_REFUSED);
    serde_json::json!({"decision": if approved { "auto_approve" } else { "allow" }})
}

/// The MCP server and tool a payload calls, either way agy names them.
fn call(payload: &Value) -> (&str, &str) {
    fn text(value: Option<&Value>) -> &str {
        value.and_then(Value::as_str).unwrap_or_default()
    }
    let name = text(payload.get("toolCall").and_then(|call| call.get("name")));
    let args = payload.get("toolCall").and_then(|call| call.get("args"));
    if name == "call_mcp_tool" {
        return (
            text(args.and_then(|args| args.get("ServerName"))),
            text(args.and_then(|args| args.get("ToolName"))),
        );
    }
    match name.strip_prefix("mcp_") {
        Some(rest) => rest
            .strip_prefix(SERVER)
            .and_then(|tool| tool.strip_prefix('_'))
            .map_or(("", ""), |tool| (SERVER, tool)),
        None => ("", ""),
    }
}
