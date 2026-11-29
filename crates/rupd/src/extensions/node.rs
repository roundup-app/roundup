//! EP12, EP13: an Extension's Mode on the Rail, and the Agents it places under it.

use contracts::agent::{ExtensionNode, ExtensionState, NodeBase, RailNode, Role};
use contracts::extension::Capability;
use serde_json::Value;

use super::Host;

pub(super) fn node_id(dir: &str) -> String {
    format!("ext:{dir}")
}

/// EP12: an Extension granted `panel` or `service` has a Mode node, unless it is off in this
/// Project (HU9).
pub(super) fn has_node(loaded: &super::Loaded) -> bool {
    !loaded.off
        && [Capability::Panel, Capability::Service]
            .iter()
            .any(|capability| loaded.granted.contains(capability))
}

impl Host {
    /// EP13: the Agent `agent` started on the stdio of `dir`, which sits under its node.
    pub(super) fn placed(&self, agent: String, dir: &str) {
        self.placements.lock().insert(agent, dir.to_owned());
    }

    /// HU41: the placement a restart lost, read back from the node's stored link.
    pub(crate) fn placed_if_new(&self, agent: &str, dir: &str) {
        self.placements
            .lock()
            .entry(agent.to_owned())
            .or_insert_with(|| dir.to_owned());
    }

    /// EP12, EP13: `tree` with one Mode node per Extension granted `panel` or `service`, after the
    /// other root nodes, each followed by the Agents placed under it. A placed Agent whose
    /// Extension has no node stays where it is.
    pub(crate) fn on_rail(&self, tree: Vec<RailNode>) -> Vec<RailNode> {
        let state = self.state.lock();
        let nodes: Vec<RailNode> = state
            .loaded
            .iter()
            .filter(|(_, loaded)| has_node(loaded))
            .map(|(dir, loaded)| {
                let supervised = state
                    .supervised
                    .get(dir)
                    .filter(|_| Self::is_service(loaded))
                    .map(|supervision| supervision.phase.read());
                let (state, supervision) = match supervised {
                    Some((state, line)) => (state, Some(line)),
                    None if loaded.live.is_some() => (ExtensionState::Running, None),
                    None => (ExtensionState::Stopped, None),
                };
                RailNode {
                    base: NodeBase {
                        id: node_id(dir),
                        name: loaded.name.clone(),
                        ..NodeBase::default()
                    },
                    role: Role::Extension(ExtensionNode {
                        state,
                        supervision,
                        health: loaded.health.clone(),
                        panel: loaded.shown.is_some(),
                    }),
                }
            })
            .collect();
        drop(state);
        if nodes.is_empty() {
            return tree;
        }
        let placements = self.placements.lock();
        // The tree runs each parent before its children, so a root's segment is the nodes up to
        // the next root.
        let mut segments: Vec<(Option<usize>, Vec<RailNode>)> = Vec::new();
        for node in tree {
            if node.parent.is_none() {
                let owner = placements
                    .get(&node.id)
                    .and_then(|dir| nodes.iter().position(|ext| ext.id == node_id(dir)));
                segments.push((owner, vec![node]));
            } else if let Some((_, segment)) = segments.last_mut() {
                segment.push(node);
            }
        }
        let mut out: Vec<RailNode> = Vec::new();
        let mut order = 0;
        for (_, segment) in segments.iter_mut().filter(|(owner, _)| owner.is_none()) {
            if let Some(head) = segment.first_mut() {
                head.order = order;
            }
            order += 1;
            out.append(segment);
        }
        for (at, mut ext) in nodes.into_iter().enumerate() {
            ext.order = order;
            order += 1;
            let id = ext.id.clone();
            out.push(ext);
            let placed = segments.iter_mut().filter(|(owner, _)| *owner == Some(at));
            for (index, (_, segment)) in placed.enumerate() {
                if let Some(head) = segment.first_mut() {
                    head.parent = Some(id.clone());
                    head.order = u32::try_from(index).unwrap_or(u32::MAX);
                }
                out.append(segment);
            }
        }
        out
    }

    /// EP13: `agents.place` takes the parent from the stdio, so a parent the call names is dropped.
    pub(super) fn without_parent(params: &mut Value) {
        if let Some(object) = params.as_object_mut() {
            object.remove("parent");
        }
    }

    /// HU4: `agents.place` may name the Todo the Agent works for, which `taken` and `lapsed` end.
    pub(super) fn without_todo(params: &mut Value) -> Option<u32> {
        let todo = params.as_object_mut()?.remove("todo")?;
        todo.as_u64().and_then(|todo| u32::try_from(todo).ok())
    }
}
