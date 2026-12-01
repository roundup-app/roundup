//! A36, A37, M12: which Model and Effort an Agent starts on. The lists are the Adapter's; here an
//! id is opaque (P4).

use contracts::project::{Choice, ModelList, ProjectModels};
use rpc::{RpcError, code};

use crate::claude_code::{self, LaunchFacts, Permission, Role};

fn choices(table: &[(&str, &str)]) -> Vec<Choice> {
    table
        .iter()
        .map(|&(id, label)| Choice {
            id: id.to_owned(),
            label: label.to_owned(),
        })
        .collect()
}

/// `models.list`: what the Adapter offers.
pub fn list() -> ModelList {
    ModelList {
        engines: choices(claude_code::engines()),
        models: choices(claude_code::models()),
        efforts: choices(claude_code::efforts()),
    }
}

fn invalid(message: String) -> RpcError {
    RpcError::new(code::INVALID_PARAMS, message)
}

/// An id the Adapter does not list is `INVALID_PARAMS` naming it.
pub fn check_listed(model: Option<&str>, effort: Option<&str>) -> Result<(), RpcError> {
    let ModelList {
        models, efforts, ..
    } = list();
    for (what, id, listed) in [("model", model, models), ("effort", effort, efforts)] {
        if let Some(id) = id
            && !listed.iter().any(|choice| choice.id == id)
        {
            return Err(invalid(format!(
                "{what} {id:?} is not one the Adapter lists"
            )));
        }
    }
    Ok(())
}

/// M12: an Agent's call may not set an Effort; only the user does. Its `model` is checked as any
/// call's is, against the Adapter's list.
pub fn check_agents_choice(effort: Option<&str>) -> Result<(), RpcError> {
    if effort.is_some() {
        return Err(invalid("only the user sets an effort: omit effort".into()));
    }
    Ok(())
}

/// `project.setModels`: every role is a known Role once, and every id is one the Adapter lists.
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
        check_listed(entry.model.as_deref(), entry.effort.as_deref())?;
    }
    Ok(())
}

/// M2219: whether Agents launch with the roundup MCP server: the Daemon's `ROUNDUP_MCP=off` turns it
/// off for every Project, and any other value, or none, leaves the Project's own value in force.
pub fn mcp_on(env: Option<&std::ffi::OsStr>, project: bool) -> bool {
    project && env != Some(std::ffi::OsStr::new("off"))
}

/// A36: for each of Model and Effort, the call's own, else the Project's for `role`, else none.
pub fn resolve(
    project: &ProjectModels,
    role: Role,
    model: Option<String>,
    effort: Option<String>,
) -> LaunchFacts {
    let own = project.roles.iter().find(|entry| entry.role == role.id());
    LaunchFacts {
        naming_guide: None,
        permission: Permission::Inherit,
        model: model.or_else(|| own.and_then(|entry| entry.model.clone())),
        effort: effort.or_else(|| own.and_then(|entry| entry.effort.clone())),
        mcp_off: false,
        lean: None,
        start_settings: None,
    }
}

/// CC2: the one list of what a Role starts on when neither the call nor the Project sets it. Only a
/// Builder (a Subagent a Door or an Agent starts that is not a scout) has a row; the rest keep none.
pub const DEFAULTS: [(Role, &str, &str); 1] = [(Role::Agent, "sonnet", "medium")];

/// CC2: fill each half of `pair` the call and the Project left unset with the Role's default. A
/// Builder only: a scout, a user-started Agent, a Door and a Readback keep none.
pub fn with_defaults(mut pair: LaunchFacts, role: Role, child: bool, scout: bool) -> LaunchFacts {
    if !child || scout {
        return pair;
    }
    if let Some(&(_, model, effort)) = DEFAULTS.iter().find(|row| row.0 == role) {
        pair.model.get_or_insert_with(|| model.to_owned());
        pair.effort.get_or_insert_with(|| effort.to_owned());
    }
    pair
}

/// U3802: refuse unsupported launch engines before allocating an Agent or starting a program.
pub fn check_engine(engine: Option<&str>) -> Result<(), RpcError> {
    if let Some(id) = engine
        && !list().engines.iter().any(|choice| choice.id == id)
    {
        return Err(invalid(format!(
            "engine {id:?} is not one the Adapter lists"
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
                model: Some("haiku".into()),
                effort: Some("low".into()),
            }],
        }
    }

    #[test]
    fn a_call_sets_each_half_apart() {
        let pair = resolve(&project(), Role::Agent, Some("opus".into()), None);
        assert_eq!(pair.model.as_deref(), Some("opus"));
        assert_eq!(pair.effort.as_deref(), Some("low"));
    }

    #[test]
    fn cc2_a_role_with_no_project_row_gets_its_default_model() {
        let builder = |pair| with_defaults(pair, Role::Agent, true, false);
        let unset = builder(LaunchFacts::default());
        assert_eq!(unset.model.as_deref(), Some("sonnet"));
        assert!(unset.effort.is_some());
        assert_eq!(
            with_defaults(LaunchFacts::default(), Role::Agent, true, true),
            LaunchFacts::default()
        );
        let listed = list();
        for (_, model, effort) in DEFAULTS {
            assert!(listed.models.iter().any(|c| c.id == model));
            assert!(listed.efforts.iter().any(|c| c.id == effort));
        }
    }

    #[test]
    fn cc2_a_project_row_beats_the_default() {
        let pair = resolve(&project(), Role::Agent, None, None);
        let pair = with_defaults(pair, Role::Agent, true, false);
        assert_eq!(pair.model.as_deref(), Some("haiku"));
        assert_eq!(pair.effort.as_deref(), Some("low"));
        let call = resolve(&project(), Role::Agent, Some("opus".into()), None);
        assert_eq!(
            with_defaults(call, Role::Agent, true, false)
                .model
                .as_deref(),
            Some("opus")
        );
    }

    #[test]
    fn a_role_never_set_resolves_to_none() {
        assert_eq!(
            resolve(&project(), Role::Door, None, None),
            LaunchFacts::default()
        );
    }
}
