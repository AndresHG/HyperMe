//! Answer shapes: key names and JSON types, never a value (T-3 AC-8, AC-9 of
//! docs/plans/2026-12-10-test-system.md). Shared by `test_account.rs`'s `check` and by
//! `tests/fake_shapes.rs`.
//!
//! A shape is JSON: an object maps each key to the shape of its value, an array holds each different
//! shape of its items once (or nothing when empty), and anything else is its type name: `string`,
//! `number`, `boolean` or `null`. A committed shape may also say `any`, or join type names with
//! `|`, and a key ending in `?` may be missing.

use serde_json::{Map, Value};

/// `key` when it looks like the name of a field, else fixed words: an object may be keyed by data, such
/// as an address or an id, and a shape is printed and written down. In no committed shape, so still a
/// difference.
fn field_name(key: &str) -> &str {
    let named = key.len() <= 40
        && key.starts_with(|c: char| c.is_ascii_lowercase())
        && key.chars().all(|c| c.is_ascii_alphabetic());
    if named {
        key
    } else {
        "(a key that is no field name)"
    }
}

/// The shape of `value`.
pub fn shape(value: &Value) -> Value {
    match value {
        Value::Object(map) => Value::Object(
            map.iter()
                .map(|(key, value)| (field_name(key).to_owned(), shape(value)))
                .collect(),
        ),
        Value::Array(items) => {
            let mut shapes = Vec::new();
            for item in items.iter().map(shape) {
                if !shapes.contains(&item) {
                    shapes.push(item);
                }
            }
            Value::Array(shapes)
        }
        Value::String(_) => Value::from("string"),
        Value::Number(_) => Value::from("number"),
        Value::Bool(_) => Value::from("boolean"),
        Value::Null => Value::from("null"),
    }
}

/// Several live shapes of one answer as one, each list's items too, to be written down and never
/// compared: what one of them lacks, or has of another type, does not show in it.
pub fn merged(shapes: impl IntoIterator<Item = Value>) -> Value {
    let one = |shape| match shape {
        Value::Object(map) => {
            let keys = map.into_iter();
            Value::Object(keys.map(|(key, value)| (key, merged([value]))).collect())
        }
        Value::Array(items) if !items.is_empty() => Value::Array(vec![merged(items)]),
        other => other,
    };
    shapes
        .into_iter()
        .map(one)
        .reduce(merge)
        .unwrap_or(Value::Null)
}

/// Two shapes as one: objects take every key of both; other differences keep the first.
fn merge(a: Value, b: Value) -> Value {
    match (a, b) {
        (Value::Object(mut a), Value::Object(b)) => {
            for (key, value) in b {
                let merged = match a.remove(&key) {
                    Some(existing) => merge(existing, value),
                    None => value,
                };
                a.insert(key, merged);
            }
            Value::Object(a)
        }
        (Value::Array(a), Value::Array(b)) => {
            Value::Array(a.into_iter().chain(b).reduce(merge).into_iter().collect())
        }
        (a, _) => a,
    }
}

/// Where `live` (a shape) differs from `committed`: a key the committed shape does not list, a
/// key it requires that is missing, or another type. Each difference is a path of key names
/// and what differs there; never a value.
pub fn differences(committed: &Value, live: &Value) -> Vec<String> {
    let mut found = Vec::new();
    compare(committed, live, "", &mut found);
    found
}

fn type_name(shape: &Value) -> &'static str {
    match shape {
        Value::Object(_) => "object",
        Value::Array(_) => "array",
        Value::String(name) => match name.as_str() {
            "string" => "string",
            "number" => "number",
            "boolean" => "boolean",
            _ => "null",
        },
        _ => "null",
    }
}

fn compare(committed: &Value, live: &Value, path: &str, found: &mut Vec<String>) {
    let here = if path.is_empty() { "(top)" } else { path };
    match (committed, live) {
        (Value::String(allowed), _) => {
            let live_type = type_name(live);
            if allowed != "any" && !allowed.split('|').any(|t| t == live_type) {
                found.push(format!("{here}: {live_type}, committed {allowed}"));
            }
        }
        (Value::Object(want), Value::Object(have)) => compare_objects(want, have, path, found),
        (Value::Array(want), Value::Array(have)) => match want.first() {
            // Each item on its own, so that none hides what another lacks.
            Some(want) => {
                for have in have {
                    compare(want, have, &format!("{path}[]"), found);
                }
            }
            None if have.is_empty() => {}
            None => found.push(format!("{here}: items the committed shape has not")),
        },
        _ => found.push(format!(
            "{here}: {}, committed {}",
            type_name(live),
            type_name(committed)
        )),
    }
}

fn compare_objects(
    want: &Map<String, Value>,
    have: &Map<String, Value>,
    path: &str,
    found: &mut Vec<String>,
) {
    let join = |key: &str| {
        if path.is_empty() {
            key.to_owned()
        } else {
            format!("{path}.{key}")
        }
    };
    for (key, live) in have {
        match want.get(key).or_else(|| want.get(&format!("{key}?"))) {
            Some(committed) => compare(committed, live, &join(key), found),
            None => found.push(format!(
                "{}: {}, not in the committed shape",
                join(key),
                type_name(live)
            )),
        }
    }
    for key in want.keys() {
        if !key.ends_with('?') && !have.contains_key(key) {
            found.push(format!("{}: missing", join(key)));
        }
    }
}
