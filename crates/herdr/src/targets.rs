//! MC77: herdr-core lists a Machine under a name that can differ from the ssh target it was added
//! with (`box.example.test` is listed as `box`), and only the target reaches it. Every ssh roundup
//! runs to a Machine takes its host from here.
use std::collections::BTreeMap;
use std::sync::{LazyLock, Mutex, MutexGuard, PoisonError};

use crate::Machine;

static TARGETS: LazyLock<Mutex<BTreeMap<String, String>>> = LazyLock::new(Mutex::default);

fn table() -> MutexGuard<'static, BTreeMap<String, String>> {
    TARGETS.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The host `ssh` is given for the Machine listed as `name`: its target when one is known, else
/// `name`, which is how a Machine added by a Host alias is reached.
pub fn ssh_host(name: &str) -> String {
    table()
        .get(name)
        .cloned()
        .unwrap_or_else(|| name.to_owned())
}

/// The name herdr-core lists a Machine under when it is added by `target`: the target's host,
/// without its user and domain.
fn listed_as(target: &str) -> &str {
    let host = target.rsplit_once('@').map_or(target, |(_, host)| host);
    host.split('.').next().unwrap_or(host)
}

/// A Machine was added by `target`; the core lists it under the target's host.
pub fn added(target: &str) {
    let name = listed_as(target);
    if name != target && !name.is_empty() {
        table()
            .entry(name.to_owned())
            .or_insert_with(|| target.to_owned());
    }
}

/// The core's list: a Machine that names its own `target` is dialled by it.
pub(crate) fn listed(machines: &[Machine]) {
    let mut table = table();
    for m in machines {
        if let Some(target) = m.rest.get("target").and_then(|t| t.as_str()) {
            table.insert(m.name.clone(), target.to_owned());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mc77_terminal_connection_reaches_a_machine_by_its_target() {
        added("me@t1-box.example.test");
        let args = crate::conn::ssh_args("t1-box");
        assert!(args.contains(&"me@t1-box.example.test".to_owned()));
        assert!(!args.contains(&"t1-box".to_owned()));
    }

    #[test]
    fn mc77_a_machine_that_lists_its_target_is_dialled_by_it() {
        let machine = |name: &str, target: &str| Machine {
            name: name.to_owned(),
            rest: serde_json::json!({"target": target})
                .as_object()
                .cloned()
                .unwrap_or_default(),
        };
        listed(&[machine("t2-box", "t2-box.example.test")]);
        assert_eq!(ssh_host("t2-box"), "t2-box.example.test");
    }

    #[test]
    fn mc77_a_machine_added_by_alias_is_dialled_by_that_name() {
        added("t1-alias");
        assert!(crate::conn::ssh_args("t1-alias").contains(&"t1-alias".to_owned()));
    }
}
