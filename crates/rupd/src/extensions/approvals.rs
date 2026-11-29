//! EP5: what the owner approved, kept per Extension folder beside the folder, never inside it.

use std::collections::BTreeMap;
use std::path::PathBuf;

use contracts::extension::Capability;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
struct Approved {
    name: String,
    uses: Vec<Capability>,
}

pub(super) struct Approvals {
    path: Option<PathBuf>,
    approved: BTreeMap<String, Approved>,
}

impl Approvals {
    /// The approvals saved at `path`; none when it is absent or unreadable, which grants nothing.
    pub(super) fn load(path: Option<PathBuf>) -> Self {
        let approved = path
            .as_ref()
            .and_then(|path| std::fs::read(path).ok())
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        Self { path, approved }
    }

    /// EP5: an approval holds while folder, name and the set asked all match.
    pub(super) fn holds(&self, folder: &str, name: &str, uses: &[Capability]) -> bool {
        self.approved
            .get(folder)
            .is_some_and(|approved| approved.name == name && approved.uses == uses)
    }

    /// `uses` is sorted and without repeats, as the manifest reader gives it.
    pub(super) fn record(
        &mut self,
        folder: &str,
        name: &str,
        uses: &[Capability],
    ) -> std::io::Result<()> {
        self.approved.insert(
            folder.to_owned(),
            Approved {
                name: name.to_owned(),
                uses: uses.to_vec(),
            },
        );
        let Some(path) = &self.path else {
            return Ok(());
        };
        let temp = path.with_extension("tmp");
        std::fs::write(&temp, serde_json::to_vec(&self.approved)?)?;
        std::fs::rename(&temp, path)
    }
}

/// EP5: the capabilities asked and not yet granted, the set the App's prompt shows.
pub(super) fn waiting(uses: &[Capability], granted: &[Capability]) -> Vec<Capability> {
    let asked = uses.iter().copied();
    asked
        .filter(|capability| !granted.contains(capability))
        .collect()
}
