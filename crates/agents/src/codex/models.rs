//! CA1: the Models and Efforts this Adapter offers: a built-in list, read from no process.

/// `(id, label)`: the Engine's own identity.
pub(crate) fn engine() -> (&'static str, &'static str) {
    ("codex", "Codex")
}

const MODELS: [(&str, &str); 2] = [("gpt-5-codex", "GPT-5 Codex"), ("gpt-5", "GPT-5")];

/// The values of Codex's `model_reasoning_effort` setting.
const EFFORTS: [(&str, &str); 4] = [
    ("minimal", "Minimal"),
    ("low", "Low"),
    ("medium", "Medium"),
    ("high", "High"),
];

pub(crate) fn models() -> &'static [(&'static str, &'static str)] {
    &MODELS
}

pub(crate) fn efforts() -> &'static [(&'static str, &'static str)] {
    &EFFORTS
}
