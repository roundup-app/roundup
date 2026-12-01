//! MC77: the ssh target herdr-core lists for each Machine, which ssh dials instead of the listed name.

use std::collections::BTreeMap;
use std::sync::Mutex;

static LISTED: Mutex<BTreeMap<String, String>> = Mutex::new(BTreeMap::new());

/// `name` is listed with `target`; a Machine listed under its own target needs no pair.
pub fn record(name: &str, target: &str) {
    let mut listed = LISTED.lock().unwrap_or_else(|e| e.into_inner());
    if name == target {
        listed.remove(name);
    } else {
        listed.insert(name.to_owned(), target.to_owned());
    }
}

/// The host ssh dials for the listed Machine `name`: its target, else the name itself.
pub fn resolve(name: &str) -> String {
    let listed = LISTED.lock().unwrap_or_else(|e| e.into_inner());
    listed.get(name).cloned().unwrap_or_else(|| name.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mc77_a_machine_added_by_alias_is_dialled_by_that_name() {
        record("mc77alias", "mc77alias");
        assert_eq!(resolve("mc77alias"), "mc77alias");
    }
}
