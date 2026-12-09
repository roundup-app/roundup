//! A8666a: the asks of the last moo card a Stop's reply carries that lists any.

use contracts::agent::CardAsk;
use serde_json::Value;

/// The asks of the last ```` ```card ```` block of `text` that holds an `asks` key; `None` when no
/// block does, or when that block's `asks` is no list (logged once). A block that does not parse is skipped.
pub(crate) fn read(text: &str) -> Option<Vec<CardAsk>> {
    let mut found = None;
    let mut open: Option<Vec<&str>> = None;
    for line in text.lines() {
        match (&mut open, line.trim()) {
            (None, "```card") => open = Some(Vec::new()),
            (Some(body), "```") => {
                let card = serde_json::from_str::<Value>(&body.join("\n"));
                open = None;
                match card {
                    Ok(card) if card.get("asks").is_some() => found = Some(card),
                    Ok(_) => {}
                    Err(error) => log::warn!("agents: a moo card does not parse: {error}"),
                }
            }
            (Some(body), _) => body.push(line),
            (None, _) => {}
        }
    }
    let card = found?;
    let Some(list) = card.get("asks").and_then(Value::as_array) else {
        log::warn!("agents: a moo card's asks are not a list; keeping the last list");
        return None;
    };
    Some(list.iter().filter_map(ask).collect())
}

fn ask(entry: &Value) -> Option<CardAsk> {
    let text = |key: &str| {
        entry
            .get(key)
            .and_then(Value::as_str)
            .filter(|text| !text.is_empty())
            .map(str::to_owned)
    };
    Some(CardAsk {
        ask: text("said").or_else(|| text("ask"))?,
        where_: text("where"),
        proof: text("proof"),
    })
}
