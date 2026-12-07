//! AY1: the Models this Adapter offers: what `agy models` lists, else a built-in one.

/// `(id, label)`: the Engine's own identity.
pub(crate) fn engine() -> (&'static str, &'static str) {
    ("agy", "Antigravity")
}

/// `(id, label)`: stands in until a read names others, and when none can be read.
const BUILTIN: [(&str, &str); 1] = [("gemini-4-hydrogen-high", "Gemini 4 Hydrogen (High)")];

#[cfg(not(any(test, feature = "test-support")))]
static LISTING: crate::model_listing::Listing = crate::model_listing::Listing::new();

/// AY1: the Models offered. Never reads the vendor on the caller's path: the first call starts
/// the one background read, and a call before it ends sees the built-in list.
pub(crate) fn models() -> Vec<(String, String)> {
    #[cfg(not(any(test, feature = "test-support")))]
    if let Some(read) = LISTING.discovered(super::launch::env_bin, parse) {
        return read;
    }
    BUILTIN
        .iter()
        .map(|&(id, label)| (id.to_owned(), label.to_owned()))
        .collect()
}

/// AY1: each `<id><TAB><label>` line of `agy models`' output, once; a banner (`Fetching…`), a
/// blank or a line without a tab is dropped. `None` when it names nothing, so the built-in list
/// stays in force.
#[cfg_attr(any(test, feature = "test-support"), allow(dead_code))]
pub(super) fn parse(output: &str) -> Option<Vec<(String, String)>> {
    let mut models: Vec<(String, String)> = Vec::new();
    for line in output.lines() {
        let Some((id, label)) = line.split_once('\t') else {
            continue;
        };
        let (id, label) = (id.trim(), label.trim());
        let listed = !id.is_empty() && !label.is_empty() && !id.contains(char::is_whitespace);
        if listed && !models.iter().any(|(own, _)| own == id) {
            models.push((id.to_owned(), label.to_owned()));
        }
    }
    (!models.is_empty()).then_some(models)
}
