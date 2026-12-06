use super::*;
use std::collections::BTreeMap;

/// C5459c: a `Text<N>` field adds `maxLength` to the input schema; nothing else of it may change.
fn without_max_length(value: &mut Value) {
    match value {
        Value::Object(map) => {
            map.remove("maxLength");
            map.values_mut().for_each(without_max_length);
        }
        Value::Array(items) => items.iter_mut().for_each(without_max_length),
        _ => {}
    }
}

#[test]
fn c4_declarations_preserve_mcp_policy() {
    // Captured from main 09f5f6611, plus D11's `kept` and U7287's report `confidence` and `caveats` and PW2's `walk` link kind and T21's For Agents fold and P7499a's Pad `visibility` and ST1's `settings` and HU8's `worktree` and IA8643f's `worktree` fate on `rail.remove` and A8645e's `pin` and SCL8683's `restore` link kind and RWM1b's `fresh` on `agent.worktreeState`: descriptions, names, schemas, reshaping, injection and role sets.
    let before: Value = serde_json::from_str(include_str!("fixtures/c4-before.json")).unwrap();
    let rows: BTreeMap<_, _> = commands(true)
        .into_iter()
        .map(|offer| {
            let mut params = offer.params(
                "fixture-agent",
                Some(JsonObject::from_iter([
                    ("id".into(), "supplied-id".into()),
                    ("reader".into(), "supplied-reader".into()),
                ])),
            );
            if params.get("operation").is_some() {
                // P9a, T6a: the key `rup` made is random; the row pins that it made one.
                params["operation"] = "made".into();
            }
            let mut row = serde_json::json!({
                    "tool": offer.tool, "params": params,
                    "takes_params": offer.input != Input::None && offer.input != Input::OwnId,
                    "own_id": matches!(offer.input, Input::OwnId | Input::ArgumentsWithOwnId),
                    "own_reader": offer.input == Input::ArgumentsWithOwnReader,
                    "waits_for_user": offer.delivery == Delivery::WaitsForUser,
                    "door_only": offer.audience == Audience::DoorOnly,
                    "stream": offer.delivery == Delivery::Stream,
            });
            without_max_length(&mut row["tool"]["inputSchema"]);
            (offer.method, row)
        })
        .collect();
    for (method, expected) in before["commands"].as_object().unwrap() {
        assert_eq!(rows.get(method.as_str()), Some(expected), "{method}");
    }
    for (role, list) in [("agents", tools(false)), ("doors", door_tools())] {
        // Pin the base methods' entire role sets without making additions update this record.
        let mut methods: Vec<_> = list
            .iter()
            .map(|offer| offer.method)
            .filter(|method| before["commands"].get(*method).is_some())
            .collect();
        methods.sort_unstable();
        assert_eq!(serde_json::to_value(methods).unwrap(), before[role]);
    }
}

#[test]
fn a5168a_only_a_door_is_offered_the_tools() {
    let names = |door| -> Vec<String> {
        tools(door)
            .into_iter()
            .map(|offer| offer.tool.name.to_string())
            .filter(|name| name.starts_with("github_"))
            .collect()
    };
    assert!(names(false).is_empty());
    assert_eq!(names(true).len(), 5);
}

#[test]
fn ia8643f_the_mcp_remove_tool_takes_a_worktree_fate() {
    let offer = commands(true)
        .into_iter()
        .find(|offer| offer.method == "rail.remove")
        .unwrap();
    let schema = Value::Object((*offer.tool.input_schema).clone());
    assert!(schema["properties"]["worktree"].is_object());
    let fates: Vec<_> = schema["$defs"]["WorktreeFate"]["oneOf"]
        .as_array()
        .unwrap()
        .iter()
        .map(|fate| fate["const"].as_str().unwrap())
        .collect();
    assert_eq!(fates, ["discard", "keep"]);
    for fate in ["discard", "keep"] {
        let params = offer.params(
            "fixture-agent",
            Some(JsonObject::from_iter([
                ("id".into(), "supplied-id".into()),
                ("worktree".into(), fate.into()),
            ])),
        );
        assert_eq!(params["worktree"], fate);
    }
}
