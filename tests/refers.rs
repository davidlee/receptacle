//! ISS-007: `$refers`, the operator that asks whether a field holds a reference to
//! an id, whatever shape the field stores it in.
//!
//! The answers go through the public surface a command drives, as
//! `tests/predicates.rs` does. The short form's `--refers` is `tests/dsl.rs`'s.

use serde_json::{Value, json};
use smut::select::select;
use smut::spec;

mod common;
use common::{parse, store};

/// One entity per shape a reference field takes, and the near misses.
fn shapes() -> Vec<Value> {
    vec![
        json!({"smut_id": "absent"}),
        json!({"smut_id": "array", "basis": [{"smut_id": "y"}, {"smut_id": "x"}]}),
        json!({"smut_id": "nested", "basis": {"notes": [{"source": {"smut_id": "x"}, "page": 4}]}}),
        json!({"smut_id": "object", "basis": {"smut_id": "x"}}),
        json!({"smut_id": "other", "basis": {"smut_id": "y"}}),
        json!({"smut_id": "other-field", "about": {"smut_id": "x"}}),
        json!({"smut_id": "text", "basis": "x"}),
    ]
}

/// The ids `filter` selects from [`shapes`], in `smut_id` order. `x` and `y` are not
/// stored, so every match here is also a match on a dangling reference.
fn selected(filter: Value) -> Vec<String> {
    let store = store(&shapes());
    let specification = parse(json!({ "where": filter }));

    select(&store, &specification)
        .expect("a filter is not a sort failure")
        .ids
        .iter()
        .map(|id| id.as_str().to_owned())
        .collect()
}

fn refusal(condition: Value) -> String {
    spec::parse(&json!({"where": {"basis": condition}}))
        .expect_err("the condition should have been refused")
        .to_string()
}

#[test]
fn refers_matches_a_reference_in_every_stored_shape_and_nothing_else() {
    assert_eq!(
        selected(json!({"basis": {"$refers": "x"}})),
        ["array", "nested", "object"],
        "one object, an array member and a nested reference all refer; text does not"
    );
}

#[test]
fn refers_to_a_list_means_any_of_them() {
    assert_eq!(
        selected(json!({"basis": {"$refers": ["y", "z"]}})),
        ["array", "other"]
    );
}

#[test]
fn a_negated_refers_holds_of_an_entity_without_the_field() {
    assert_eq!(
        selected(json!({"$not": {"basis": {"$refers": "x"}}})),
        ["absent", "other", "other-field", "text"]
    );
}

#[test]
fn an_operand_that_is_not_an_id_or_ids_is_refused() {
    for operand in [
        json!(1),
        json!(null),
        json!(""),
        json!({"smut_id": "x"}),
        json!(["x", 1]),
        json!(["x", ""]),
    ] {
        assert_eq!(
            refusal(json!({"$refers": operand})),
            refusal(json!({"$refers": true})),
            "{operand}"
        );
    }

    let sentence = refusal(json!({"$refers": true}));

    assert!(
        sentence.contains("$refers") && sentence.contains("an id or an array of ids"),
        "{sentence}"
    );
}

#[test]
fn a_refers_that_cannot_hold_is_refused() {
    for (condition, reason) in [
        (json!({"$refers": []}), "$refers is given an empty list"),
        (
            json!({"$eq": "x", "$refers": "x"}),
            "$refers is not satisfied by the $eq value",
        ),
        // Not an entity node, so no stored field equals it: refused, not a panic.
        (
            json!({"$eq": {"smut_id": 1}, "$refers": "x"}),
            "$refers is not satisfied by the $eq value",
        ),
        (
            json!({"$in": ["x", {"smut_id": "y"}], "$refers": "x"}),
            "$refers is not satisfied by any value $in lists",
        ),
    ] {
        assert_eq!(
            refusal(condition.clone()),
            format!("field basis cannot be satisfied: {reason}"),
            "{condition}"
        );
    }

    spec::parse(&json!({"where": {"basis": {"$eq": {"smut_id": "x"}, "$refers": "x"}}}))
        .expect("a pinned reference can satisfy `$refers`");
}
