//! A36, A37, M12: which Engine, Model and Effort an Agent starts on. The offers are each Engine's
//! Adapter's; here an id is opaque (P4).

use contracts::project::{Choice, EngineOffer, ModelList, ProjectModels};
use rpc::{RpcError, code};

use crate::claude_code::{self, Role};

fn choices(table: &[(&str, &str)]) -> Vec<Choice> {
    table
        .iter()
        .map(|&(id, label)| Choice {
            id: id.to_owned(),
            label: label.to_owned(),
        })
        .collect()
}

/// U3802: the Engine, Model and Effort one start uses. The Engine is always named: a call that
/// passes none names the Daemon's current Adapter.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Resolved {
    pub engine: String,
    pub model: Option<String>,
    pub effort: Option<String>,
}

/// U3802: the Engine of the Daemon's current Adapter: the first Engine `list()` offers, the one a
/// start naming no Engine runs.
pub fn current() -> String {
    list().engines[0].id.clone()
}

/// `models.list`: what each Engine's Adapter offers. The first Engine is the Daemon's current
/// Adapter, the one a start naming no Engine runs.
pub fn list() -> ModelList {
    let engines = vec![EngineOffer {
        id: claude_code::engines()[0].0.to_owned(),
        label: claude_code::engines()[0].1.to_owned(),
        models: choices(claude_code::models()),
        efforts: choices(claude_code::efforts()),
    }];
    ModelList { engines }
}

fn invalid(message: String) -> RpcError {
    RpcError::new(code::INVALID_PARAMS, message)
}

/// An id the named Engine's Adapter does not list is `INVALID_PARAMS` naming it. `engine: None`
/// is the Daemon's current Adapter.
pub fn check_listed(
    engine: Option<&str>,
    model: Option<&str>,
    effort: Option<&str>,
) -> Result<(), RpcError> {
    let engines = list().engines;
    let offer = match engine {
        Some(id) => engines
            .iter()
            .find(|offer| offer.id == id)
            .ok_or_else(|| invalid(format!("engine {id:?} is not one the Daemon lists")))?,
        None => &engines[0],
    };
    for (what, id, listed) in [
        ("model", model, &offer.models),
        ("effort", effort, &offer.efforts),
    ] {
        if let Some(id) = id
            && !listed.iter().any(|choice| choice.id == *id)
        {
            return Err(invalid(format!(
                "{what} {id:?} is not one the Engine lists"
            )));
        }
    }
    Ok(())
}

/// M12: an Agent's call may set neither an Effort nor an Engine; only the user does. Its `model`
/// is checked as any call's is, against the Engine's list.
pub fn check_agents_choice(effort: Option<&str>, engine: Option<&str>) -> Result<(), RpcError> {
    if effort.is_some() {
        return Err(invalid("only the user sets an effort: omit effort".into()));
    }
    if engine.is_some() {
        return Err(invalid("only the user sets an engine: omit engine".into()));
    }
    Ok(())
}

/// `project.setModels`: every role is a known Role once, and every id is one the Role's Engine
/// lists.
pub fn check_settings(settings: &ProjectModels) -> Result<(), RpcError> {
    let mut seen = Vec::new();
    for entry in &settings.roles {
        if !Role::ALL.iter().any(|role| role.id() == entry.role) {
            return Err(invalid(format!("{:?} is not a role", entry.role)));
        }
        if seen.contains(&entry.role.as_str()) {
            return Err(invalid(format!("role {:?} appears twice", entry.role)));
        }
        seen.push(entry.role.as_str());
        check_listed(
            entry.engine.as_deref(),
            entry.model.as_deref(),
            entry.effort.as_deref(),
        )?;
    }
    Ok(())
}

/// M2219: whether Agents launch with the roundup MCP server: the Daemon's `ROUNDUP_MCP=off` turns it
/// off for every Project, and any other value, or none, leaves the Project's own value in force.
pub fn mcp_on(env: Option<&std::ffi::OsStr>, project: bool) -> bool {
    project && env != Some(std::ffi::OsStr::new("off"))
}

/// A36, U3802: for each of Engine, Model and Effort, the call's own, else the Project's for `role`
/// when the Role's Engine is the start's Engine, else none. A Role never set is the Daemon's
/// current Adapter; a default set for one Engine never starts on another.
pub fn resolve(
    project: &ProjectModels,
    role: Role,
    engine: Option<String>,
    model: Option<String>,
    effort: Option<String>,
) -> Resolved {
    let engine = engine.unwrap_or_else(current);
    let own = project
        .roles
        .iter()
        .find(|entry| entry.role == role.id() && entry.engine.clone().unwrap_or_else(|| engine.clone()) == engine);
    Resolved {
        model: model.or_else(|| own.and_then(|entry| entry.model.clone())),
        effort: effort.or_else(|| own.and_then(|entry| entry.effort.clone())),
        engine,
    }
}

/// U3802: refuse unsupported launch engines before allocating an Agent or starting a program.
pub fn check_engine(engine: Option<&str>) -> Result<(), RpcError> {
    if let Some(id) = engine
        && !list().engines.iter().any(|offer| offer.id == id)
    {
        return Err(invalid(format!(
            "engine {id:?} is not one the Daemon lists"
        )));
    }
    Ok(())
}

/// U3801: an Agent cannot select broader launch permissions on the user's behalf.
pub fn check_permissions(
    actor: &contracts::Actor,
    mode: Option<contracts::agent::PermissionMode>,
) -> Result<(), RpcError> {
    if mode.is_some() && actor.kind != contracts::ActorKind::User {
        return Err(RpcError::forbidden(
            "only the user selects a permission mode",
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use contracts::project::RoleModels;

    use super::*;

    #[test]
    fn lc18_codex_and_pi_do_not_offer_computer_use() {
        // Only Claude Code is an Adapter engine, so a start naming another engine fails before
        // any extras resolve.
        for engine in ["codex", "pi"] {
            let err = check_engine(Some(engine)).unwrap_err();
            assert_eq!(err.code, code::INVALID_PARAMS);
        }
    }

    fn project() -> ProjectModels {
        ProjectModels {
            roles: vec![RoleModels {
                role: "subagent".into(),
                engine: Some("claude-code".into()),
                model: Some("haiku".into()),
                effort: Some("low".into()),
            }],
        }
    }

    #[test]
    fn a_call_sets_each_half_apart() {
        let pair = resolve(
            &project(),
            Role::Agent,
            Some("claude-code".into()),
            Some("opus".into()),
            None,
        );
        assert_eq!(pair.engine.as_str(), "claude-code");
        assert_eq!(pair.model.as_deref(), Some("opus"));
        assert_eq!(pair.effort.as_deref(), Some("low"));
    }

    #[test]
    fn a_role_never_set_resolves_to_the_current_adapter() {
        assert_eq!(
            resolve(&project(), Role::Door, None, None, None),
            Resolved {
                engine: "claude-code".into(),
                model: None,
                effort: None,
            }
        );
    }

    #[test]
    fn u3802_a_roles_default_does_not_transfer_across_engines() {
        let mut other = project();
        other.roles[0].engine = Some("codex".into());
        let pair = resolve(
            &other,
            Role::Agent,
            Some("claude-code".into()),
            None,
            None,
        );
        assert_eq!(pair.engine.as_str(), "claude-code");
        assert_eq!(pair.model, None);
        assert_eq!(pair.effort, None);
    }
}
