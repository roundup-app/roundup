//! PH9: the nodes marked No phone access, kept across restarts.

use std::collections::{BTreeSet, HashMap};
use std::io;
use std::path::{Path, PathBuf};

use contracts::agent::RailNode;
use parking_lot::Mutex;

pub(crate) struct Flags {
    path: PathBuf,
    nodes: Mutex<BTreeSet<String>>,
}

impl Flags {
    /// The flags kept in `path`, one node id a line; none when it has not been written.
    pub(crate) fn open(path: &Path) -> Self {
        let nodes = std::fs::read_to_string(path)
            .map(|text| text.lines().map(str::to_owned).collect())
            .unwrap_or_default();
        Self {
            path: path.to_owned(),
            nodes: Mutex::new(nodes),
        }
    }

    pub(crate) fn list(&self) -> Vec<String> {
        self.nodes.lock().iter().cloned().collect()
    }

    /// Flags or clears `node`; the file is written before the flag counts.
    pub(crate) fn set(&self, node: &str, on: bool) -> io::Result<()> {
        let mut nodes = self.nodes.lock();
        let mut next = nodes.clone();
        if on {
            next.insert(node.to_owned());
        } else {
            next.remove(node);
        }
        if next == *nodes {
            return Ok(());
        }
        if let Some(dir) = self.path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let text: String = next.iter().map(|id| format!("{id}\n")).collect();
        let part = self.path.with_extension("part");
        std::fs::write(&part, text)?;
        std::fs::rename(&part, &self.path)?;
        *nodes = next;
        Ok(())
    }

    /// Whether `id`, or a node it sits under, is flagged.
    pub(crate) fn covers(&self, tree: &[RailNode], id: &str) -> bool {
        let nodes = self.nodes.lock();
        if nodes.is_empty() {
            return false;
        }
        let parents: HashMap<&str, Option<&str>> = tree
            .iter()
            .map(|node| (node.id.as_str(), node.parent.as_deref()))
            .collect();
        let mut at = Some(id);
        // A parent chain longer than the tree is a cycle.
        for _ in 0..=tree.len() {
            let Some(current) = at else { return false };
            if nodes.contains(current) {
                return true;
            }
            at = parents.get(current).copied().flatten();
        }
        false
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.nodes.lock().is_empty()
    }
}
