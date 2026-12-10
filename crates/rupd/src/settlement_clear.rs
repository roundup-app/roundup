//! SCL8673: a settled Workstream's Door names the children it thinks are finished in one call; the
//! Daemon checks each against the rule and removes the ones that meet it as the user's own
//! restorable removal, so `rail.restore`, `todo.restore` and `pad.restore` bring them back.

use std::collections::HashSet;

use contracts::agent::NodeKind;
use contracts::deliverable::PublishedTarget;
use contracts::workstream::{
    ClearFinished, ClearFinishedParams, ClearItem, ClearKind, ClearRefusal,
};
use contracts::{Actor, ActorKind};
use rpc::{RpcError, code};
use serde_json::json;

use crate::rewind::belongs;
use crate::{Conn, Daemon};

fn item(kind: ClearKind, id: impl ToString, name: &str, reason: Option<ClearRefusal>) -> ClearItem {
    ClearItem {
        kind,
        id: id.to_string(),
        name: name.to_owned(),
        reason,
    }
}

/// The count line of the Door's summary: a kind with none is left out.
fn summary(cleared: &[ClearItem], restore: &str) -> String {
    let counts: Vec<String> = [
        (ClearKind::Agent, "Agent"),
        (ClearKind::Todo, "Todo"),
        (ClearKind::Pad, "Pad"),
    ]
    .into_iter()
    .filter_map(|(kind, word)| {
        let n = cleared.iter().filter(|c| c.kind == kind).count();
        (n > 0).then(|| format!("{n} {word}{}", if n == 1 { "" } else { "s" }))
    })
    .collect();
    if counts.is_empty() {
        "Cleared nothing.".to_owned()
    } else {
        format!("Cleared {}. Restore: {restore}", counts.join(", "))
    }
}

impl Daemon {
    pub(crate) async fn workstream_clear_finished(
        &self,
        conn: &mut Conn,
        p: ClearFinishedParams,
    ) -> Result<ClearFinished, RpcError> {
        let ClearFinishedParams {
            id,
            agents,
            todos,
            pads,
        } = p;
        let reader = self.reader();
        let nodes = reader.rail().await?;
        let door = nodes
            .iter()
            .find(|n| n.id == id && n.kind() == NodeKind::Workstream)
            .ok_or_else(|| RpcError::not_found(&id))?;
        if conn.actor.kind != ActorKind::Agent || conn.actor.id != door.id {
            return Err(RpcError::forbidden(
                "only the Door of a Workstream clears its finished work",
            ));
        }
        if agents.is_empty() && todos.is_empty() && pads.is_empty() {
            return Err(RpcError::new(
                code::INVALID_PARAMS,
                "name at least one child to clear",
            ));
        }
        let open_jobs: HashSet<String> = {
            let messages = self
                .sender
                .get()
                .ok_or_else(|| RpcError::internal("Messages are not open"))?;
            self.agents
                .open_jobs(|agent| {
                    Ok(messages
                        .result_reports(agent)?
                        .into_iter()
                        .map(|report| report.attempt)
                        .collect())
                })?
                .into_iter()
                .map(|job| job.id)
                .collect()
        };
        let mut user = conn.clone();
        user.actor = Actor::user();
        let published = Box::pin(self.route(&mut user, "deliverable.list", json!({}))).await?;
        let published: Vec<contracts::deliverable::Deliverable> = rpc::params(published)?;

        let mut cleared = Vec::new();
        let mut refused = Vec::new();
        let mut seen = HashSet::new();

        let mut clear_agents = Vec::new();
        for wanted in agents.iter().filter(|w| seen.insert(w.to_string())) {
            let node = nodes
                .iter()
                .find(|n| n.id == *wanted)
                .or_else(|| nodes.iter().find(|n| n.name == *wanted))
                .ok_or_else(|| RpcError::not_found(wanted))?;
            let named = |reason| item(ClearKind::Agent, &node.id, &node.name, reason);
            if node.kind() != NodeKind::Agent || !belongs(&nodes, node, &door.id) {
                refused.push(named(Some(ClearRefusal::NotInWorkstream)));
                continue;
            }
            let reason = if open_jobs.contains(&node.id) {
                Some(ClearRefusal::NotFinished)
            } else {
                self.agents.clear_refusal(node).await?
            };
            match reason {
                Some(reason) => refused.push(named(Some(reason))),
                None => {
                    clear_agents.push(node.id.clone());
                    cleared.push(named(None));
                }
            }
        }

        let all_todos: Vec<contracts::todo::TodoRow> = reader
            .call(
                "todo",
                "todo.list",
                serde_json::Value::Null,
                Actor::daemon(),
            )
            .await?;
        let open = |t: &&contracts::todo::TodoRow| !t.done;
        let mut clear_todos = Vec::new();
        let mut seen_todos = HashSet::new();
        for wanted in todos.iter().filter(|w| seen_todos.insert(**w)) {
            let todo = all_todos
                .iter()
                .find(|t| t.id == *wanted)
                .ok_or_else(|| RpcError::not_found(format!("todo {wanted}")))?;
            let named = |reason| item(ClearKind::Todo, todo.id, &todo.title, reason);
            let reason = if todo.home.as_deref() != Some(&door.id) {
                Some(ClearRefusal::NotInWorkstream)
            } else if !todo.done {
                Some(ClearRefusal::OpenTodo)
            } else if all_todos
                .iter()
                .filter(open)
                .any(|t| t.blockers.contains(&todo.id))
            {
                Some(ClearRefusal::BlockerOfOpenTodo)
            } else {
                None
            };
            match reason {
                Some(reason) => refused.push(named(Some(reason))),
                None => {
                    clear_todos.push(todo.id);
                    cleared.push(named(None));
                }
            }
        }

        let messages: Vec<contracts::message::Message> = reader
            .call("message", "message.list", json!({}), Actor::user())
            .await?;
        let all_pads: Vec<contracts::pad::PadRow> = reader
            .call("pad", "pad.list", serde_json::Value::Null, Actor::daemon())
            .await?;
        let settled_at = messages
            .iter()
            .filter(|m| m.to == door.id && m.body.starts_with("[settled]"))
            .map(|m| m.at)
            .max();
        let mut clear_pads = Vec::new();
        let mut seen_pads = HashSet::new();
        for wanted in pads.iter().filter(|w| seen_pads.insert(w.to_string())) {
            let pad = all_pads
                .iter()
                .find(|pad| pad.name == *wanted)
                .ok_or_else(|| RpcError::not_found(format!("pad {wanted}")))?;
            let named = |reason| item(ClearKind::Pad, &pad.name, &pad.name, reason);
            let link = contracts::link::object_link("pad", &pad.name, &self.project_key);
            let link = link.split('?').next().unwrap_or_default().to_owned();
            let reason = if pad.home.as_deref() != Some(&door.id) {
                Some(ClearRefusal::NotInWorkstream)
            } else if all_todos.iter().filter(open).any(|t| {
                t.refs.iter().any(|r| {
                    pads::reference::parse(r)
                        .is_ok_and(|r| r.project == self.project_key && r.name == pad.name)
                })
            }) {
                Some(ClearRefusal::LinkedByOpenTodo)
            } else if messages
                .iter()
                .filter(|m| settled_at.is_none_or(|at| m.at > at))
                .any(|m| m.body.contains(&link))
            {
                Some(ClearRefusal::ShownMessage)
            } else if published.iter().any(|d| {
                matches!(&d.target, PublishedTarget::Pad { name, incarnation, .. }
                    if *name == pad.name && *incarnation == pad.incarnation)
            }) {
                Some(ClearRefusal::Deliverable)
            } else {
                None
            };
            match reason {
                Some(reason) => refused.push(named(Some(reason))),
                None => {
                    clear_pads.push(pad.name.clone());
                    cleared.push(named(None));
                }
            }
        }

        let key = format!("clear-{}-{}", door.id, provenance::now_ms());
        if !clear_todos.is_empty() {
            Box::pin(self.route(
                &mut user,
                "todo.delete",
                json!({"operation": format!("{key}-todos"), "ids": clear_todos}),
            ))
            .await?;
        }
        if !clear_pads.is_empty() {
            let (path, operation, pads) = (
                self.data_dir.join("project.db"),
                key.clone(),
                clear_pads.len(),
            );
            crate::data::blocking(path, move |db| {
                crate::data::write_clear_pads(db, &operation, pads)
            })
            .await
            .map_err(RpcError::internal)?;
        }
        for (at, name) in clear_pads.iter().enumerate() {
            Box::pin(self.route(
                &mut user,
                "pad.delete",
                json!({"name": name, "operation": format!("{key}-pad-{at}")}),
            ))
            .await?;
        }
        let mut owners = Vec::new();
        if !clear_agents.is_empty() {
            let caller = Actor::user();
            let retention = format!("{key}-agents");
            let selected = clear_agents.clone();
            let (_, moved) = self
                .agents
                .clear_reversible(
                    Actor::user(),
                    clear_agents,
                    &retention.clone(),
                    move |db, removal| {
                        todos::Todos::retain_workstream_in(db, &caller, &retention, &[])?;
                        let moved = todos::Todos::remove_owners_in(
                            db,
                            &Actor::daemon(),
                            &retention,
                            &selected,
                        )?;
                        let first = selected
                            .first()
                            .ok_or_else(|| RpcError::internal("clear without an Agent"))?;
                        crate::removal::removal_touch(
                            db,
                            &caller,
                            first,
                            Some(&retention),
                            removal,
                        )?;
                        Ok(moved)
                    },
                )
                .await?;
            owners = moved;
        }
        self.publish_removal(Vec::new(), owners)?;
        let restore = contracts::link::object_link("restore", &key, &self.project_key);
        Ok(ClearFinished {
            summary: summary(&cleared, &restore),
            cleared,
            refused,
            operation: key,
        })
    }
}
