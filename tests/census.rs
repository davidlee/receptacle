//! IDE-003: `receptacle census`, which reports the names a store uses (DEC-060).
//!
//! The interview fixture's census is `tests/fixture.rs`'s.

use serde_json::{Value, json};

mod common;
use common::{Scratch, hand_built, receptacle, stored};

/// The census of a store holding `entities`.
fn census(entities: Value) -> Value {
    let ran = receptacle(&stored(entities), &["census"]);
    assert_eq!(ran.code, 0, "{}", ran.stderr);
    ran.assert_one_json_line("census");

    ran.json()
}

/// The census's `values` for a store whose entities hold `field` as each of `held`.
fn values_of(field: &str, held: &[Value]) -> Value {
    let entities: Vec<Value> = held.iter().map(|value| json!({ field: value })).collect();

    census(json!(entities))["values"].clone()
}

#[test]
fn a_census_counts_types_with_their_fields_largest_first_then_by_name() {
    let reply = census(json!([
        {"rec_id": "1", "type": "b", "title": "x y"},
        {"rec_id": "2", "type": "a", "note": null},
        {"rec_id": "3", "type": "c", "title": "x y"},
        {"rec_id": "4", "type": "c", "body": {"title": 1}},
    ]));

    assert_eq!(reply["entities"], 4);
    assert_eq!(
        reply["types"],
        json!([
            {"type": "c", "count": 2, "fields": {"body": 1, "title": 1, "type": 2}},
            {"type": "a", "count": 1, "fields": {"note": 1, "type": 1}},
            {"type": "b", "count": 1, "fields": {"title": 1, "type": 1}},
        ])
    );
}

#[test]
fn an_absent_type_and_one_that_is_not_a_string_count_under_null() {
    let reply = census(json!([
        {"rec_id": "none", "about": {"rec_id": "number"}},
        {"rec_id": "number", "type": 3, "about": {"rec_id": "note"}},
        {"rec_id": "note", "type": "note", "about": {"rec_id": "none"}},
        {"rec_id": "list", "type": ["note"], "cites": {"rec_id": "gone"}},
    ]));

    assert_eq!(
        reply["types"],
        json!([
            {"type": null, "count": 3, "fields": {"about": 2, "cites": 1, "type": 2}},
            {"type": "note", "count": 1, "fields": {"about": 1, "type": 1}},
        ])
    );
    assert_eq!(
        reply["relations"],
        json!({"about": {"note": {"null": 1}, "null": {"note": 1, "null": 1}}})
    );
    assert_eq!(
        reply["dangling"],
        json!([{"source": null, "field": "cites", "count": 1}])
    );
}

/// A JSON key cannot be null, so under `relations` the two share a key.
#[test]
fn a_type_named_null_adds_to_the_untyped_relations() {
    let reply = census(json!([
        {"rec_id": "a", "about": {"rec_id": "b"}},
        {"rec_id": "b", "type": "null", "about": {"rec_id": "a"}},
    ]));

    assert_eq!(reply["relations"], json!({"about": {"null": {"null": 2}}}));
    assert_eq!(reply["types"].as_array().map(Vec::len), Some(2));
}

#[test]
fn every_reference_counts_under_the_top_level_field_that_holds_it() {
    let reply = census(json!([
        {"rec_id": "q1", "type": "question"},
        {"rec_id": "q2", "type": "question"},
        {
            "rec_id": "a",
            "type": "answer",
            "answers": [{"rec_id": "q1"}, {"rec_id": "q2"}, {"rec_id": "q1"}],
            "evidence": [{"source": {"rec_id": "q1"}, "confidence": 0.8}],
        },
    ]));

    assert_eq!(
        reply["relations"],
        json!({
            "answers": {"answer": {"question": 3}},
            "evidence": {"answer": {"question": 1}},
        })
    );
    assert_eq!(reply["dangling"], json!([]));
}

#[test]
fn a_reference_to_nothing_stored_is_dangling_and_not_a_relation() {
    let reply = census(json!([
        {"rec_id": "a", "type": "finding", "about": [{"rec_id": "b"}, {"rec_id": "gone"}]},
        {"rec_id": "b", "type": "finding", "about": {"rec_id": "gone"}, "cites": {"rec_id": "lost"}},
    ]));

    assert_eq!(
        reply["relations"],
        json!({"about": {"finding": {"finding": 1}}})
    );
    assert_eq!(
        reply["dangling"],
        json!([
            {"source": "finding", "field": "about", "count": 2},
            {"source": "finding", "field": "cites", "count": 1},
        ])
    );
}

#[test]
fn a_fields_values_are_listed_from_two_uses_each_on_average() {
    let [open, done, held] = ["open", "done", "held"].map(|value| json!(value));

    // Four uses of two values, one of them used once.
    assert_eq!(
        values_of(
            "status",
            &[open.clone(), open.clone(), open.clone(), done.clone()]
        ),
        json!({"status": {"done": 1, "open": 3}})
    );
    // Five uses of three.
    assert_eq!(
        values_of("status", &[open.clone(), open.clone(), open, done, held]),
        json!({})
    );
}

#[test]
fn the_items_of_an_array_are_values_and_what_they_nest_is_not() {
    assert_eq!(
        values_of(
            "tags",
            &[
                json!(["ui", "ui", ["deep"], {"deep": "deep"}, 7]),
                json!("api"),
                json!(["api", null, true]),
            ]
        ),
        json!({"tags": {"api": 2, "ui": 2}})
    );
}

/// The two words and the empty string neither appear nor count toward the average.
#[test]
fn only_a_nonempty_string_without_whitespace_is_a_value() {
    assert_eq!(
        values_of(
            "status",
            &[
                json!("open"),
                json!("open"),
                json!(""),
                json!("in progress"),
                json!("tab\tbed"),
                json!("no\u{a0}break"),
            ]
        ),
        json!({"status": {"open": 2}})
    );
}

/// A type is in `types`, and entities of one batch share both their times, which are
/// one word each.
#[test]
fn type_and_the_fields_receptacle_writes_are_not_values() {
    let reply = census(json!([{"type": "note"}, {"type": "note"}]));

    assert_eq!(reply["values"], json!({}));
    assert_eq!(
        reply["types"],
        json!([{"type": "note", "count": 2, "fields": {"type": 2}}])
    );
}

#[test]
fn a_census_reads_past_the_default_result_limit() {
    let entities: Vec<Value> = (0..101).map(|n| json!({ "n": n })).collect();

    assert_eq!(census(json!(entities))["entities"], 101);
}

#[test]
fn an_empty_store_answers_zeros_and_empty_members() {
    let ran = receptacle(&hand_built(json!([])), &["census"]);

    assert_eq!(ran.code, 0, "{}", ran.stderr);
    assert_eq!(
        ran.stdout,
        "{\"dangling\":[],\"entities\":0,\"relations\":{},\"types\":[],\"values\":{}}\n"
    );
}

#[test]
fn a_census_of_an_absent_store_exits_one_and_creates_nothing() {
    let scratch = Scratch::new();
    let ran = receptacle(&scratch, &["census"]);

    assert_eq!(ran.code, 1, "{}", ran.stderr);
    assert_eq!(ran.stdout, "");
    assert!(ran.stderr.contains("no store"), "{}", ran.stderr);
    assert!(!scratch.has_store());
}

#[test]
fn a_census_refuses_arguments() {
    let scratch = stored(json!({"rec_id": "a"}));

    for argument in ["{}", "a", "--limit=5"] {
        let ran = receptacle(&scratch, &["census", argument]);

        assert_eq!(ran.code, 2, "{argument}: {}", ran.stderr);
        assert_eq!(ran.stdout, "", "{argument}");
        assert!(
            ran.stderr.contains(argument.trim_end_matches("=5")),
            "{}",
            ran.stderr
        );
    }
}
