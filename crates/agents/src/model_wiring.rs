use super::*;

impl Agents {
    /// A36, M12: check a call's Model and Effort and settle the pair `role` starts on: the call's
    /// own, else the Project's. An Agent's call may not set an Effort.
    pub(super) fn choose(
        &self,
        actor: &Actor,
        role: Role,
        model: Option<String>,
        effort: Option<String>,
    ) -> Result<LaunchFacts, RpcError> {
        models::check_listed(model.as_deref(), effort.as_deref())?;
        let project = self.project_models()?;
        if actor.kind == ActorKind::Agent {
            models::check_agents_choice(effort.as_deref())?;
        }
        Ok(models::resolve(&project, role, model, effort))
    }

    /// CC2: `choose` for an `agent.spawn`, then the default pair for a Builder child (`lean`).
    pub(super) fn choose_child(
        &self,
        actor: &Actor,
        launch: &mut contracts::agent::LaunchParams,
        lean: Option<&claude_code::Lean>,
    ) -> Result<LaunchFacts, RpcError> {
        let pair = self.choose(
            actor,
            Role::Agent,
            launch.model.take(),
            launch.effort.take(),
        )?;
        let scout = lean.is_some_and(|lean| lean.scout);
        Ok(models::with_defaults(
            pair,
            Role::Agent,
            lean.is_some(),
            scout,
        ))
    }

    pub(super) fn project_models(&self) -> Result<ProjectModels, RpcError> {
        let roles: Vec<&str> = Role::ALL.iter().map(|role| role.id()).collect();
        Ok(self.shared.rail().get_models(&roles)?)
    }

    /// A37: change the Model and Effort of node `id`. A live Agent is stopped and resumed once on
    /// the new pair; any other only stores it.
    pub(super) async fn set_model(
        &self,
        ctx: &Ctx,
        SetModelParams {
            id,
            model,
            effort,
            confirmed,
        }: SetModelParams,
    ) -> Result<RailNode, RpcError> {
        if ctx.actor.kind != ActorKind::User {
            return Err(RpcError::forbidden(
                "only the user changes an Agent's model: it spends the user's usage",
            ));
        }
        if !confirmed {
            return Err(RpcError::new(
                code::INVALID_PARAMS,
                "confirmed must be true: the Agent re-reads its conversation on the new model",
            ));
        }
        let id = id.as_str();
        models::check_listed(model.as_deref(), effort.as_deref())?;
        let kind = self.shared.rail().node(crate::rail::agent_id(id)?)?.kind();
        let role = match kind {
            NodeKind::Workstream => Role::Door,
            NodeKind::Agent => Role::Agent,
            NodeKind::Group => return Err(RpcError::conflict("a Group has no model")),
            NodeKind::Extension => return Err(RpcError::conflict("an Extension has no model")),
        };
        let pair = models::resolve(&self.project_models()?, role, model, effort);
        let parked = self.shared.node(id)?;
        if (&parked.model(), &parked.effort()) == (&pair.model, &pair.effort) {
            return Ok(parked);
        }
        let live = parked.channel().is_some();
        if live
            && !self
                .shared
                .rail()
                .has_conversation(crate::rail::agent_id(id)?)?
        {
            return Err(RpcError::conflict(format!(
                "{id} has no saved conversation yet to resume on the new model"
            )));
        }
        if live {
            self.shared.stop(ctx.actor.clone(), id).await?;
        }
        self.shared.rail().set_pair(
            crate::rail::agent_id(id)?,
            pair.model.as_deref(),
            pair.effort.as_deref(),
        )?;
        if live {
            let bound = match kind {
                NodeKind::Workstream => START_DOOR_ACK_BOUND,
                _ => RESUME_ACK_BOUND,
            };
            self.resume_saved(
                ctx,
                id,
                bound,
                self.launcher.selected_permission_mode(id),
                (80, 24),
            )
            .await?;
        }
        ctx.emit(EventData::RailChanged);
        self.shared.node(id)
    }
}
