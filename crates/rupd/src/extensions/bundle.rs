//! HU29: the Extensions that come with roundup load beside the owner's own.

use std::collections::BTreeMap;
use std::path::PathBuf;

use super::{Host, manifest};

impl Host {
    /// Also loads the Extensions in `folder`, which take a name over the owner's own, and runs
    /// each with `node` when given (the App's sidecar node) instead of the one on `PATH`.
    pub(crate) fn bundle(&mut self, folder: PathBuf, node: Option<PathBuf>) {
        self.bundled = Some(folder);
        if let Some(node) = node {
            self.node = node.into_os_string();
        }
    }

    /// Each Extension folder to load, by name, with what changes when it is saved.
    pub(super) fn discover(&self) -> BTreeMap<String, (PathBuf, String)> {
        let mut folders = BTreeMap::new();
        for root in self.bundled.iter().chain([&self.dir]) {
            for entry in std::fs::read_dir(root).into_iter().flatten().flatten() {
                let folder = entry.path();
                let name = entry.file_name().to_string_lossy().into_owned();
                if !name.starts_with('.')
                    && let Some(print) = manifest::fingerprint(&folder)
                {
                    folders.entry(name).or_insert((folder, print));
                }
            }
        }
        folders
    }
}
