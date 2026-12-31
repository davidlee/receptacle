//! IMP-028: `$some`, the clause that asks whether an entity has a neighbour, and
//! whether one satisfies a predicate of its own (DEC-059).
//!
//! The answers go through the public surface a command drives, as
//! `tests/predicates.rs` does. The interview fixture's questions without an answer are
//! `tests/fixture.rs`'s.

use std::collections::BTreeSet;

use proptest::prelude::*;
use receptacle::select::select;
use receptacle::spec;
use serde_json::{Value, json};

mod common;
use common::{Scratch, assert_refused, parse, store};

/// The ids `specification` selects from `entities`, in result order.
fn selected(entities: &[Value], specification: Value) -> Vec<String> {
    let store = store(entities);
    let specification = parse(specification);

    select(&store, &specification)
        .expect("a filter is not a sort failure")
        .ids
        .iter()
        .map(|id| id.as_str().to_owned())
        .collect()
}

fn matching(entities: &[Value], predicate: Value) -> Vec<String> {
    selected(entities, json!({ "where": predicate }))
}

fn refusal(predicate: Value) -> String {
    spec::parse(&json!({ "where": predicate }))
        .expect_err("the predicate should have been refused")
        .to_string()
}

/// A decision justified by an answer that derives from a discredited source, one whose
/// source is sound, and a question nothing answers.
fn argument() -> Vec<Value> {
    vec![
        json!({"rec_id": "a-bad", "type": "answer", "answers": {"rec_id": "q-old"}, "derived-from": {"rec_id": "s-bad"}}),
        json!({"rec_id": "a-good", "type": "answer", "answers": {"rec_id": "q-old"}, "derived-from": {"rec_id": "s-good"}}),
        json!({"rec_id": "d-bad", "type": "decision", "justified-by": [{"rec_id": "a-good"}, {"rec_id": "a-bad"}]}),
        json!({"rec_id": "d-good", "type": "decision", "justified-by": {"rec_id": "a-good"}}),
        json!({"rec_id": "q-new", "type": "question"}),
        json!({"rec_id": "q-old", "type": "question"}),
        json!({"rec_id": "s-bad", "status": "discredited"}),
        json!({"rec_id": "s-good", "status": "sound"}),
    ]
}

#[test]
fn some_holds_of_an_entity_with_a_neighbour_in_the_named_direction() {
    let entities = argument();

    for (clause, expected) in [
        (json!({"backlinks": ["answers"]}), vec!["q-old"]),
        (json!({"follow": ["answers"]}), vec!["a-bad", "a-good"]),
        (
            json!({"follow": ["answers", "justified-by"]}),
            vec!["a-bad", "a-good", "d-bad", "d-good"],
        ),
        (
            json!({"backlinks": "*"}),
            vec!["a-bad", "a-good", "q-old", "s-bad", "s-good"],
        ),
    ] {
        assert_eq!(
            matching(&entities, json!({ "$some": clause })),
            expected,
            "{clause}"
        );
    }

    assert_eq!(
        matching(
            &entities,
            json!({"type": "question", "$not": {"$some": {"backlinks": ["answers"]}}})
        ),
        ["q-new"]
    );
}

#[test]
fn where_narrows_which_neighbours_count() {
    let entities = argument();

    assert_eq!(
        matching(
            &entities,
            json!({"$some": {"follow": ["derived-from"], "where": {"status": "sound"}}})
        ),
        ["a-good"]
    );
    assert_eq!(
        matching(
            &entities,
            json!({"$some": {"backlinks": ["justified-by"], "where": {"rec_id": "d-bad"}}})
        ),
        ["a-bad", "a-good"]
    );
}

#[test]
fn a_nested_clause_follows_a_different_relation_per_hop() {
    let discredited = json!({"$some": {
        "follow": ["justified-by"],
        "where": {"$some": {"follow": ["derived-from"], "where": {"status": "discredited"}}},
    }});

    assert_eq!(matching(&argument(), discredited), ["d-bad"]);
}

/// A dangling reference has nothing to test; `$refers` is the test that ignores whether
/// its target is stored.
#[test]
fn a_dangling_reference_is_not_a_neighbour() {
    let entities = [
        json!({"rec_id": "a", "about": {"rec_id": "gone"}}),
        json!({"rec_id": "b", "about": {"rec_id": "a"}}),
    ];

    assert_eq!(
        matching(&entities, json!({"$some": {"follow": ["about"]}})),
        ["b"]
    );
    assert_eq!(
        matching(&entities, json!({"about": {"$refers": "gone"}})),
        ["a"]
    );
}

#[test]
fn an_entity_that_refers_to_itself_is_its_own_neighbour() {
    let entities = [
        json!({"rec_id": "a", "about": {"rec_id": "a"}, "type": "loop"}),
        json!({"rec_id": "b"}),
    ];

    for direction in ["follow", "backlinks"] {
        assert_eq!(
            matching(
                &entities,
                json!({"$some": {direction: ["about"], "where": {"type": "loop"}}})
            ),
            ["a"],
            "{direction}"
        );
    }
}

#[test]
fn a_reference_nested_in_a_field_counts_under_that_fields_name() {
    let entities = [
        json!({"rec_id": "claim", "evidence": [{"source": {"rec_id": "paper"}, "confidence": 0.8}]}),
        json!({"rec_id": "paper"}),
    ];

    assert_eq!(
        matching(&entities, json!({"$some": {"follow": ["evidence"]}})),
        ["claim"]
    );
    assert_eq!(
        matching(&entities, json!({"$some": {"backlinks": ["evidence"]}})),
        ["paper"]
    );
    assert_eq!(
        matching(&entities, json!({"$some": {"backlinks": ["source"]}})),
        Vec::<String>::new()
    );
}

/// `from` and `budget` bound the walk. Neither bounds where a neighbour may be.
#[test]
fn the_whole_store_is_searched_whatever_from_and_budget_say() {
    assert_eq!(
        selected(
            &argument(),
            json!({
                "from": ["q-new", "q-old"],
                "budget": 1,
                "where": {"$some": {"backlinks": ["answers"]}},
            })
        ),
        ["q-old"]
    );
}

#[test]
fn keep_tests_the_neighbours_of_what_a_walk_reached() {
    assert_eq!(
        selected(
            &argument(),
            json!({
                "from": "d-bad",
                "follow": ["justified-by"],
                "keep": {"$some": {"follow": ["derived-from"], "where": {"status": "discredited"}}},
            })
        ),
        ["a-bad"]
    );
}

/// Taught and not refused (DEC-059): a store with no answers yet is asked the same way.
#[test]
fn a_relation_no_entity_uses_matches_nothing_and_everything_under_not() {
    let entities = argument();
    let misspelled = json!({"$some": {"backlinks": ["anwsers"]}});

    assert!(matching(&entities, misspelled.clone()).is_empty());
    assert_eq!(
        matching(&entities, json!({ "$not": misspelled })).len(),
        entities.len()
    );
}

#[test]
fn a_malformed_clause_is_refused_naming_the_member() {
    const SHAPE: &str =
        "$some must be an object with exactly one of follow and backlinks, and an optional where";
    const FIELDS: &str = "must be `*` or an array of top-level field names";
    const NAMED: &str = "must be `*` or an array naming at least one field";

    for (operand, sentence) in [
        (json!([]), SHAPE.to_owned()),
        (json!({}), SHAPE.to_owned()),
        (json!({"where": {}}), SHAPE.to_owned()),
        (json!({"follow": "*", "backlinks": "*"}), SHAPE.to_owned()),
        (json!({"follow": []}), format!("follow in $some {NAMED}")),
        (
            json!({"backlinks": []}),
            format!("backlinks in $some {NAMED}"),
        ),
        (
            json!({"follow": "about"}),
            format!("follow in $some {FIELDS}"),
        ),
        (
            json!({"backlinks": [1]}),
            format!("backlinks in $some {FIELDS}"),
        ),
        (
            json!({"follow": "*", "where": []}),
            "where in $some must be a predicate object".to_owned(),
        ),
        (
            json!({"follow": "*", "depth": 2}),
            "unknown $some member: depth".to_owned(),
        ),
    ] {
        assert_eq!(refusal(json!({ "$some": operand })), sentence, "{operand}");
    }

    // Inside a condition object the clause is misplaced, and the refusal shows its place.
    assert_eq!(
        refusal(json!({"about": {"$some": {"follow": "*"}}})),
        r#"predicate clause $some belongs beside the fields, not inside a field's condition object: {"$some": {"follow": ["<field>"]}}"#
    );
}

/// The refusal is the inner field's own, and reaches the caller through either key.
#[test]
fn an_inner_where_that_cannot_hold_is_refused_before_the_store_is_opened() {
    for key in ["where", "keep"] {
        assert_refused(
            &Scratch::new(),
            &[
                "query",
                &format!(
                    r#"{{"{key}":{{"$some":{{"follow":"*","where":{{"status":{{"$eq":"a","$ne":"a"}}}}}}}}}}"#
                ),
            ],
            "receptacle: field status cannot be satisfied: $eq and $ne are given the same value\n",
        );
    }
}

/// Any entity may lack a neighbour, so `$some` can always be false (DEC-027).
#[test]
fn a_some_that_must_not_hold_is_never_refused() {
    let entities = argument();

    for clause in [
        json!({"follow": "*", "where": {"status": {"$eq": "a", "$ne": "a"}}}),
        json!({"follow": "*", "where": {"$not": {}}}),
    ] {
        refusal(json!({ "$some": clause }));
        assert_eq!(
            matching(&entities, json!({"$not": {"$some": clause}})).len(),
            entities.len(),
            "{clause}"
        );
    }

    assert_eq!(
        matching(
            &entities,
            json!({"$not": {"$some": {"follow": "*", "where": {}}}})
        ),
        ["q-new", "q-old", "s-bad", "s-good"]
    );
}

// ── the clause against a check of every pair ────────────────────────────────

const FIELDS: [&str; 2] = ["f", "g"];

/// One reference: the entity that holds it, its field, and its target.
type Edge = (usize, usize, usize);

/// Four entities, `e0` to `e3`, holding `edges` in each stored shape. A target of 4
/// names an entity the store lacks.
fn graph(kinds: &[bool], edges: &[Edge]) -> Vec<Value> {
    kinds
        .iter()
        .enumerate()
        .map(|(source, kind)| {
            let mut entity = json!({"rec_id": format!("e{source}"), "k": kind});

            for (field, name) in FIELDS.iter().enumerate() {
                let targets: Vec<Value> = edges
                    .iter()
                    .filter(|edge| (edge.0, edge.1) == (source, field))
                    .map(|edge| json!({"rec_id": format!("e{}", edge.2)}))
                    .collect();

                match (targets.as_slice(), field) {
                    ([], _) => {}
                    ([one], 0) => entity[*name] = one.clone(),
                    (_, 0) => entity[*name] = json!(targets),
                    _ => entity[*name] = json!({"within": targets}),
                }
            }

            entity
        })
        .collect()
}

/// A predicate the pairwise check can read: whether `k` is true, or a clause.
#[derive(Clone, Debug)]
enum Asked {
    Kind,
    Not(Box<Asked>),
    Some {
        incoming: bool,
        fields: Option<BTreeSet<usize>>,
        r#where: Box<Asked>,
    },
}

impl Asked {
    fn json(&self) -> Value {
        match self {
            Asked::Kind => json!({"k": true}),
            Asked::Not(inner) => json!({"$not": inner.json()}),
            Asked::Some {
                incoming,
                fields,
                r#where,
            } => {
                let fields = match fields {
                    None => json!("*"),
                    Some(fields) => fields.iter().map(|field| FIELDS[*field]).collect(),
                };
                let direction = if *incoming { "backlinks" } else { "follow" };

                json!({"$some": {direction: fields, "where": r#where.json()}})
            }
        }
    }

    /// Decided from the edge list, entity by entity and pair by pair.
    fn holds(&self, entity: usize, kinds: &[bool], edges: &[Edge]) -> bool {
        match self {
            Asked::Kind => kinds[entity],
            Asked::Not(inner) => !inner.holds(entity, kinds, edges),
            Asked::Some {
                incoming,
                fields,
                r#where,
            } => (0..kinds.len()).any(|other| {
                let (source, target) = if *incoming {
                    (other, entity)
                } else {
                    (entity, other)
                };

                edges.iter().any(|edge| {
                    (edge.0, edge.2) == (source, target)
                        && fields
                            .as_ref()
                            .is_none_or(|fields| fields.contains(&edge.1))
                }) && r#where.holds(other, kinds, edges)
            }),
        }
    }
}

fn asked() -> impl Strategy<Value = Asked> {
    Just(Asked::Kind).prop_recursive(4, 8, 1, |inner| {
        let fields = prop::option::of(prop::collection::btree_set(0..FIELDS.len(), 1..3));

        prop_oneof![
            1 => inner.clone().prop_map(|inner| Asked::Not(Box::new(inner))),
            3 => (any::<bool>(), fields, inner).prop_map(|(incoming, fields, inner)| Asked::Some {
                incoming,
                fields,
                r#where: Box::new(inner),
            }),
        ]
    })
}

proptest! {
    #[test]
    fn some_agrees_with_a_check_of_every_pair(
        kinds in prop::collection::vec(any::<bool>(), 4),
        edges in prop::collection::vec((0..4usize, 0..FIELDS.len(), 0..5usize), 0..8),
        asked in asked(),
    ) {
        let expected: Vec<String> = (0..kinds.len())
            .filter(|entity| asked.holds(*entity, &kinds, &edges))
            .map(|entity| format!("e{entity}"))
            .collect();

        prop_assert_eq!(
            matching(&graph(&kinds, &edges), asked.json()),
            expected,
            "{}", asked.json()
        );
    }
}
