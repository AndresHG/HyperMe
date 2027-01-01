//! T-3 AC-9 of docs/plans/2026-12-10-test-system.md: the fake MCP server's answer for each
//! recorded Google tool has the committed live shape, so no test leans on a key the live
//! server no longer sends (audit fault 21). Offline, on every pull request.

#[path = "../examples/support/shapes.rs"]
mod shapes;

use serde_json::{Value, json};

fn committed(tool: &str) -> Value {
    let path = format!(
        "{}/tests/fixtures/live-shapes/{tool}.json",
        env!("CARGO_MANIFEST_DIR")
    );
    serde_json::from_str(&std::fs::read_to_string(&path).expect(&path)).expect(&path)
}

/// AC-9: each fake answer matches its committed shape, and every committed shape has a fake.
#[test]
fn fake_shapes_match_live() {
    for tool in hyperme_standin::google::TOOLS {
        let found = shapes::differences(
            &committed(tool),
            &shapes::shape(&hyperme_standin::google::answer(tool)),
        );
        assert!(found.is_empty(), "{tool}: {found:?}");
    }
    let dir = format!("{}/tests/fixtures/live-shapes", env!("CARGO_MANIFEST_DIR"));
    let mut files: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter_map(|name| name.strip_suffix(".json").map(str::to_owned))
        .collect();
    files.sort();
    let mut tools: Vec<String> = hyperme_standin::google::TOOLS
        .iter()
        .map(|t| t.to_string())
        .collect();
    tools.sort();
    assert_eq!(files, tools);
}

/// AC-8: a shape keeps key names and types, never a value, and each item of a list; written down, the
/// items are one.
#[test]
fn ac8_a_shape_has_key_names_and_types_only() {
    let answer = json!({"threads": [{"id": "planted-id", "n": 3}, {"id": "x", "ok": true}],
                        "next": null});
    let shape = shapes::shape(&answer);
    assert_eq!(
        shape,
        json!({"threads": [{"id": "string", "n": "number"}, {"id": "string", "ok": "boolean"}],
               "next": "null"})
    );
    assert!(!shape.to_string().contains("planted-id"));
    let more = json!({"threads": [], "count": "number"});
    assert_eq!(
        shapes::merged([shape, more]),
        json!({"threads": [{"id": "string", "n": "number", "ok": "boolean"}],
               "next": "null", "count": "number"})
    );
}

/// AC-8: one good item of a list hides neither a key that another lacks nor another type.
#[test]
fn ac8_each_item_of_a_list_is_compared() {
    let committed = json!({"items": [{"id": "string", "n?": "number"}]});
    let answer = json!({"items": [{"id": "a", "n": 1}, {"n": 2}, {"id": "b", "n": "two"}]});
    assert_eq!(
        shapes::differences(&committed, &shapes::shape(&answer)),
        vec!["items[].id: missing", "items[].n: string, committed number"]
    );
}

/// AC-8: a new key, a missing required key and another type are each a difference;
/// an optional key may be missing, an empty list is fine, `any` and `|` allow more.
#[test]
fn ac8_differences_are_new_keys_missing_keys_and_types() {
    let committed = json!({"id": "string", "note?": "string", "date": "string|number",
                           "raw": "any", "items": [{"k": "string"}]});
    let same = json!({"id": "string", "date": "number", "raw": {"a": "string"},
                      "items": []});
    assert_eq!(shapes::differences(&committed, &same), Vec::<String>::new());
    let other = json!({"id": "number", "extra": "string", "date": "boolean",
                       "raw": "null", "items": [{"k": "string", "z": "string"}]});
    let mut found = shapes::differences(&committed, &other);
    found.sort();
    assert_eq!(
        found,
        vec![
            "date: boolean, committed string|number",
            "extra: string, not in the committed shape",
            "id: number, committed string",
            "items[].z: string, not in the committed shape",
        ]
    );
    assert_eq!(
        shapes::differences(
            &committed,
            &json!({"date": "string", "raw": "null", "items": []})
        ),
        vec!["id: missing"]
    );
}
