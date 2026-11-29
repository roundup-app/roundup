//! HU11a: the two calls `rupd --ci` makes on the Extension host.


use contracts::extension::Capability;
use serde_json::Value;

use super::{Host, manifest};

impl Host {
    /// HU11a: approves the Extension at `folder` for what a CI payload granted, and no more. The
    /// approval holds only when every capability the manifest asks for is granted; otherwise the
    /// Extension is left with none, as an unapproved one is (EP5).
    pub(crate) fn grant_for_ci(
        &self,
        folder: &std::path::Path,
        grants: &[Capability],
    ) -> Result<(), String> {
        let (_, manifest) = manifest::read(folder)?;
        let name = folder.file_name().unwrap_or_default().to_string_lossy();
        if manifest.uses.iter().all(|asked| grants.contains(asked)) {
            self.approvals
                .lock()
                .record(&name, &manifest.name, &manifest.uses)
                .map_err(|err| err.to_string())?;
        }
        Ok(())
    }

    /// HU11a: runs the action `name` of the Extension in `folder` once with `args`, which a listed
    /// User action cannot carry. `None` while that Extension is not loaded and live.
    pub(crate) async fn run_for_ci(
        &self,
        folder: &str,
        name: &str,
        args: Value,
    ) -> Option<Result<(), String>> {
        let child = self.state.lock().loaded.get(folder)?.live.clone()?;
        Some(match child.run(name, args, self.timeout).await {
            Some(Ok(ran)) => ran.failure.map_or(Ok(()), Err),
            Some(Err(())) => Err("no answer in time".into()),
            None => Err("its process exited".into()),
        })
    }
}
