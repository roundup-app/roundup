//! HU61: the `rup` commands an Extension's manifest declares, as rows of its actions.

use contracts::action::ActionRow;

use super::{Host, declared_rows, manifest::Manifest};
use serde_json::Value;

/// The rows `register` declared with the manifest's commands on them, and the causes of every
/// declaration that is not one.
pub(super) fn declared(actions: &[Value], manifest: &Manifest) -> (Vec<ActionRow>, Vec<String>) {
    let (mut rows, mut causes) = declared_rows(actions);
    causes.extend(attach(&mut rows, manifest));
    (rows, causes)
}

/// HU61: each manifest command is the row of the action `<extension>.<command>`, with the
/// command's summary and arguments; a command whose action `register` did not declare is a cause.
fn attach(rows: &mut [ActionRow], manifest: &Manifest) -> Vec<String> {
    let mut causes = Vec::new();
    for command in &manifest.commands {
        let name = format!("{}.{}", manifest.name, command.name);
        match rows.iter_mut().find(|row| row.name == name) {
            Some(row) => {
                row.summary = Some(command.summary.clone());
                row.args.clone_from(&command.args);
            }
            None => causes.push(format!(
                "command {}: register declared no action {name}",
                command.name
            )),
        }
    }
    causes
}

impl Host {
    /// HU61: `name` is a listed action that an Extension's manifest declares as a `rup` command.
    pub(crate) fn is_command(&self, name: &str) -> bool {
        let state = self.state.lock();
        state
            .listed
            .iter()
            .any(|(row, _)| row.name == name && row.summary.is_some())
    }
}
