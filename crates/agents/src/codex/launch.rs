//! CA2: what an Agent's Codex is started with: `--cd <cwd>`, `-c` overrides for the Model, the
//! Effort and the `roundup` MCP server, and the opening prompt as the final positional. The
//! user's login stays in the vendor's own home: nothing is set, copied or read there.

use crate::id::AgentId;
use crate::launch_files::{path_with, resolve};
use rpc::{RpcError, code};
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::Path;

const BIN_VARIABLE: &str = "ROUNDUP_CODEX_BIN";

/// One launch of an Agent's Codex.
#[derive(Clone, Copy)]
pub(crate) struct Request<'a> {
    pub id: &'a str,
    pub cwd: &'a Path,
    /// The opening prompt, when one is owed.
    pub prompt: Option<&'a str>,
    pub model: Option<&'a str>,
    pub effort: Option<&'a str>,
    /// M2219: whether the `roundup` MCP server is configured.
    pub mcp: bool,
    pub rup: &'a Path,
    /// This launch would continue a saved conversation.
    pub resume: bool,
    pub machine: Option<&'a str>,
}

/// `ROUNDUP_CODEX_BIN`, else `codex`; a variable set to nothing counts as unset.
pub(super) fn bin(var: impl Fn(&str) -> Option<OsString>) -> OsString {
    var(BIN_VARIABLE)
        .filter(|bin| !bin.is_empty())
        .unwrap_or_else(|| "codex".into())
}

/// CA2: the argv and environment of one launch.
pub(crate) fn launch(
    request: &Request<'_>,
) -> Result<(Vec<String>, BTreeMap<String, String>), RpcError> {
    launch_with(|name| std::env::var_os(name), request)
}

pub(super) fn launch_with(
    var: impl Fn(&str) -> Option<OsString>,
    request: &Request<'_>,
) -> Result<(Vec<String>, BTreeMap<String, String>), RpcError> {
    let invalid = |message: String| RpcError::new(code::INVALID_PARAMS, message);
    if let Some(machine) = request.machine {
        return Err(RpcError::conflict(format!(
            "the Codex Adapter cannot start on machine {machine}: its login and rup are this Mac's own"
        )));
    }
    if request.resume {
        return Err(RpcError::conflict(
            "the Codex Adapter has no saved-conversation resume yet",
        ));
    }
    let id = AgentId::parse(request.id)
        .ok_or_else(|| invalid(format!("{:?} is not a node id", request.id)))?;
    let program = resolve(&bin(&var), var("PATH").as_ref(), "Codex", BIN_VARIABLE)?;
    let cwd = request
        .cwd
        .canonicalize()
        .map_err(|err| invalid(format!("cwd {} is unusable: {err}", request.cwd.display())))?;
    if !cwd.is_dir() {
        return Err(invalid(format!("cwd {} is not a folder", cwd.display())));
    }
    let rup_dir = request
        .rup
        .parent()
        .filter(|dir| request.rup.is_absolute() && dir.is_absolute())
        .ok_or_else(|| {
            RpcError::internal(format!(
                "rup is not at an absolute path: {}",
                request.rup.display()
            ))
        })?;
    let mut argv = vec![
        program.to_string_lossy().into_owned(),
        "--cd".to_owned(),
        cwd.to_string_lossy().into_owned(),
    ];
    let mut set = |setting: String| argv.extend(["-c".to_owned(), setting]);
    if let Some(model) = request.model {
        set(format!("model={model}"));
    }
    if let Some(effort) = request.effort {
        set(format!("model_reasoning_effort={effort}"));
    }
    if request.mcp {
        // A value is TOML, and a JSON string or array of strings is one.
        let text = |value: &str| serde_json::to_string(value).unwrap_or_default();
        set(format!(
            "mcp_servers.roundup.command={}",
            text(&request.rup.to_string_lossy())
        ));
        set(format!(
            "mcp_servers.roundup.args=[{}, {}]",
            text("mcp"),
            text(&id.to_string())
        ));
    }
    if let Some(prompt) = request.prompt {
        // `--` keeps a prompt that starts with a dash from reading as a flag.
        argv.extend(["--".to_owned(), prompt.to_owned()]);
    }
    let mut env = BTreeMap::from([
        ("ROUNDUP_AGENT_ID".to_owned(), id.to_string()),
        ("ROUNDUP_AGENT".to_owned(), id.to_string()),
        ("PATH".to_owned(), path_with(rup_dir, var("PATH"))),
    ]);
    // AMG7: the guard marks an Agent's processes by its Daemon's socket, set or default.
    if let Ok(socket) = rpc::socket_path() {
        env.insert(
            "RUPD_SOCKET".to_owned(),
            socket.to_string_lossy().into_owned(),
        );
    }
    Ok((argv, env))
}
