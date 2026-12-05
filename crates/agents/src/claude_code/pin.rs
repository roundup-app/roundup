//! A8645a: the pin a saved transcript holds, from its newest complete card and the words the user
//! typed in the turns that changed the card's facts.

use std::path::Path;

use contracts::agent::PinPart;
use serde_json::Value;

use super::Launcher;
use super::conversation::{assistant_text, at, card_objects};

/// The most characters of the user's words a pin keeps.
const CAP: usize = 4000;

impl Launcher {
    /// The pin of Agent conversation `id`; `None` when it is unreadable or holds no complete card.
    pub fn read_pin(&self, cwd: &Path, id: &str) -> Option<PinPart> {
        let bytes = self.record_conversation(cwd, id).ok()?;
        pin_of(&String::from_utf8_lossy(&bytes))
    }
}

/// What the user typed in a record: a prompt's text, or `None` for anything else.
fn typed(record: &Value) -> Option<String> {
    if *at(record, "type") != "user"
        || *at(record, "isMeta") == true
        || *at(record, "isSidechain") == true
        || !at(record, "toolUseResult").is_null()
    {
        return None;
    }
    let content = at(at(record, "message"), "content");
    let text = match content.as_array() {
        None => content.as_str()?.to_owned(),
        Some(blocks) if blocks.iter().all(|block| *at(block, "type") == "text") => blocks
            .iter()
            .filter_map(|block| at(block, "text").as_str())
            .collect::<Vec<_>>()
            .join("\n"),
        Some(_) => return None,
    };
    (!text.trim().is_empty()).then_some(text)
}

/// The answers the user gave to a question the Agent asked.
fn answers(record: &Value) -> impl Iterator<Item = String> + '_ {
    at(at(record, "toolUseResult"), "answers")
        .as_object()
        .into_iter()
        .flat_map(|answers| answers.values())
        .filter_map(|answer| answer.as_str())
        .filter(|answer| !answer.trim().is_empty())
        .map(str::to_owned)
}

/// `words` within `CAP` characters: whole entries from the oldest end go first, then characters of
/// the oldest one left. The second is how many characters were cut.
fn capped(mut words: Vec<String>) -> (Vec<String>, u64) {
    let total: usize = words.iter().map(|word| word.chars().count()).sum();
    let mut excess = total.saturating_sub(CAP);
    let cut = excess as u64;
    let mut whole = 0;
    for word in &words {
        let len = word.chars().count();
        if len > excess {
            break;
        }
        excess -= len;
        whole += 1;
    }
    words.drain(..whole);
    if excess > 0
        && let Some(first) = words.first_mut()
    {
        *first = first.chars().skip(excess).collect();
    }
    (words, cut)
}

/// The pin of the transcript `text`, one JSON record per line.
fn pin_of(text: &str) -> Option<PinPart> {
    let mut facts: Vec<String> = Vec::new();
    let mut draft = None;
    let mut card = false;
    let mut settled = facts.clone();
    let mut turn: Vec<String> = Vec::new();
    let mut kept: Vec<String> = Vec::new();
    for record in text
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
    {
        if let Some(words) = typed(&record) {
            if facts != settled {
                kept.append(&mut turn);
                settled.clone_from(&facts);
            }
            turn = vec![words];
        } else if *at(&record, "type") == "user" {
            turn.extend(answers(&record));
        } else if *at(&record, "type") == "assistant" {
            for fields in card_objects(&assistant_text(at(&record, "message"))).ok()? {
                card = true;
                if let Some(list) = fields.get("facts").and_then(Value::as_array) {
                    facts = list
                        .iter()
                        .filter_map(Value::as_str)
                        .filter(|fact| !fact.trim().is_empty())
                        .map(str::to_owned)
                        .collect();
                }
                if let Some(value) = fields
                    .get("draft")
                    .and_then(Value::as_str)
                    .filter(|value| !value.trim().is_empty())
                {
                    draft = Some(value.to_owned());
                }
            }
        }
    }
    if facts != settled {
        kept.append(&mut turn);
    }
    let (words, cut) = capped(kept);
    (card && !(facts.is_empty() && draft.is_none() && words.is_empty())).then_some(PinPart {
        facts,
        draft,
        words,
        cut,
    })
}
