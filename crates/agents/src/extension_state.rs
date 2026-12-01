//! HU9: an Extension's on or off and its setting values in this Project, kept in the Rail.
use super::*;
use std::collections::BTreeMap;

impl Agents {
    /// Whether the Extension in folder `dir` is on in this Project, and the values this Project set.
    pub fn extension_state(&self, dir: &str) -> Result<(bool, BTreeMap<String, Value>), RpcError> {
        let rail = self.shared.rail();
        Ok((
            rail.get_extension_on(dir)?,
            rail.get_extension_settings(dir)?,
        ))
    }

    /// HU72: binds the skills of the Extensions that are on, which each Agent's start receives.
    pub fn bind_extension_skills(&self, skills: claude_code::ExtensionSkills) {
        self.launcher.bind_extension_skills(skills);
    }

    pub fn set_extension_on(&self, dir: &str, on: bool) -> Result<(), RpcError> {
        Ok(self.shared.rail().set_extension_on(dir, on)?)
    }

    pub fn set_extension_setting(
        &self,
        dir: &str,
        name: &str,
        value: &Value,
    ) -> Result<(), RpcError> {
        Ok(self.shared.rail().set_extension_setting(dir, name, value)?)
    }
}
