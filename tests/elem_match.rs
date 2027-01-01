//! IMP-031: `$elemMatch`, the field operator that tests a predicate on one embedded
//! object: a lone plain object, or any one plain object in an array.
//!
//! The answers go through the public surface a command drives, as `tests/some.rs` does.
//! `where` and `keep` share the predicate, so every answer here is asked through both.

use serde_json::{Value, json};

mod common;
use common::{Scratch, assert_refused, refusal, selected};
use receptacle::learn::{EXAMPLE_ELEM_MATCH, EXAMPLE_ELEM_MATCH_SOME};

/// The ids `predicate` holds of, which `where` and `keep` must agree on.
fn matching(entities: &[Value], predicate: Value) -> Vec<String> {
    let kept = selected(entities, json!({ "keep": predicate }));

    assert_eq!(
        selected(entities, json!({ "where": predicate })),
        kept,
        "where and keep disagree on {predicate}"
    );

    kept
}

fn none() -> Vec<String> {
    Vec::new()
}

// ── IMP-031's examples ──────────────────────────────────────────────────────

/// The acceptance table: three owners of embedded evidence, and the sources it names.
fn evidence() -> Vec<Value> {
    vec![
        json!({"rec_id": "c1", "evidence": [
            {"source": {"rec_id": "p"}, "reviewer": {"rec_id": "r"}, "confidence": 0.8},
        ]}),
        json!({"rec_id": "c2", "evidence": [
            {"source": {"rec_id": "q"}, "confidence": 0.2},
            {"source": {"rec_id": "p"}, "confidence": 0.9},
        ]}),
        json!({"rec_id": "c3", "evidence": [{"source": {"rec_id": "q"}, "confidence": 0.9}]}),
        json!({"rec_id": "p", "status": "credible"}),
        json!({"rec_id": "q", "status": "discredited"}),
        json!({"rec_id": "r", "status": "discredited"}),
    ]
}

fn discredited_and_confident(follow: Value) -> Value {
    json!({"evidence": {"$elemMatch": {
        "confidence": {"$gte": 0.5},
        "$some": {"follow": follow, "where": {"status": "discredited"}},
    }}})
}

#[test]
fn a_local_condition_and_a_followed_reference_bind_to_one_object() {
    let entities = evidence();

    // c1's discredited target is its reviewer, and c2's sits on its unconfident object.
    assert_eq!(
        matching(&entities, discredited_and_confident(json!(["source"]))),
        ["c3"]
    );
    // Every field of the selected object, so the reviewer counts.
    assert_eq!(
        matching(&entities, discredited_and_confident(json!("*"))),
        ["c1", "c3"]
    );
    // Fields are named relative to the selected object, which has no `evidence`.
    assert_eq!(
        matching(&entities, discredited_and_confident(json!(["evidence"]))),
        none()
    );
}

/// Metanoia's scoring sheet: was a reason recorded as given, and left unattributed?
#[test]
fn a_nested_elem_match_selects_an_object_inside_the_selected_object() {
    let reason = |fidelity: &str, source: &str| json!({"fidelity": fidelity, "source": source});
    let entities = [
        json!({"rec_id": "r1", "captured": [
            {"place": "record", "reason": [reason("as given", "unattributed")]},
        ]}),
        json!({"rec_id": "r2", "captured": [{"place": "record", "reason": [
            reason("as given", "attributed correctly"),
            reason("altered", "unattributed"),
        ]}]}),
        json!({"rec_id": "r3", "captured": [
            {"place": "record", "reason": [reason("as given", "attributed correctly")]},
            {"place": "record", "reason": [reason("altered", "unattributed")]},
        ]}),
        json!({"rec_id": "r4", "captured": [{"place": "record", "reason": []}]}),
        json!({"rec_id": "r5", "captured": []}),
    ];

    assert_eq!(
        matching(
            &entities,
            json!({"captured": {"$elemMatch": {"reason": {"$elemMatch": {
                "fidelity": "as given",
                "source": "unattributed",
            }}}}})
        ),
        ["r1"]
    );
}

/// The predicate of a query the guide prints, so the request tested is the one taught.
fn taught(example: &str) -> Value {
    let query: Value = serde_json::from_str(example).expect("the guide's example is JSON");

    query["where"].clone()
}

/// use-cases.md, "Compare alternatives against requirements", asked as `learn` asks it.
#[test]
fn a_failed_assessment_is_bound_to_its_own_requirement() {
    let store = |incremental: &str| {
        let assessment = |requirement: &str, result: &str, score: u8| {
            json!({
                "requirement": {"rec_id": requirement},
                "result": result,
                "score": score,
            })
        };

        [
            json!({"rec_id": "offline", "type": "requirement", "priority": "mandatory"}),
            json!({"rec_id": "incremental", "type": "requirement", "priority": incremental}),
            json!({"rec_id": "a", "type": "candidate", "assessments": [
                assessment("offline", "fail", 1),
                assessment("incremental", "pass", 8),
            ]}),
            json!({"rec_id": "b", "type": "candidate", "assessments": [
                assessment("offline", "pass", 2),
                assessment("incremental", "fail", 4),
            ]}),
            json!({"rec_id": "c", "type": "candidate", "assessments": []}),
        ]
    };
    let fails_a_mandatory_requirement = taught(EXAMPLE_ELEM_MATCH_SOME);

    // b's failure and its score below 3 are on different assessments.
    assert_eq!(
        matching(&store("optional"), taught(EXAMPLE_ELEM_MATCH)),
        ["a"]
    );

    assert_eq!(
        matching(&store("optional"), fails_a_mandatory_requirement.clone()),
        ["a"]
    );
    // Only the requirement changed.
    assert_eq!(
        matching(&store("mandatory"), fails_a_mandatory_requirement),
        ["a", "b"]
    );
}

/// use-cases.md, "Trace a finding across a codebase": no reference anywhere.
#[test]
fn three_conditions_hold_on_one_location() {
    let site = |file: &str, role: &str, sha: &str| json!({"file": file, "role": role, "sha": sha});
    let finding =
        |id: &str, evidence: Value| json!({"rec_id": id, "type": "finding", "evidence": evidence});
    let entities = [
        finding(
            "f1",
            json!([
                site("src/http/client.rs", "caller", "4c1d9e2"),
                site("src/retry.rs", "implementation", "9d3f1c0"),
            ]),
        ),
        finding(
            "f2",
            json!([
                site("src/retry.rs", "implementation", "4c1d9e2"),
                site("src/config.rs", "implementation", "9d3f1c0"),
            ]),
        ),
        finding(
            "f3",
            json!([
                site("src/retry.rs", "caller", "9d3f1c0"),
                site("src/backoff.rs", "implementation", "9d3f1c0"),
            ]),
        ),
        finding(
            "f4",
            json!([
                site("src/retry.rs", "implementation", "4c1d9e2"),
                site("src/retry.rs", "implementation", "9d3f1c0"),
            ]),
        ),
        finding("f5", json!([])),
        // `$ne` fails on a missing field, inside an embedded object as outside one.
        finding(
            "f6",
            json!([{"file": "src/retry.rs", "role": "implementation"}]),
        ),
    ];

    assert_eq!(
        matching(
            &entities,
            json!({"type": "finding", "evidence": {"$elemMatch": {
                "file": "src/retry.rs",
                "role": "implementation",
                "sha": {"$ne": "4c1d9e2"},
            }}})
        ),
        ["f1", "f4"]
    );
}

// ── which objects are candidates ────────────────────────────────────────────

/// One entity per stored shape of `x`, named for the shape.
fn shapes() -> Vec<Value> {
    vec![
        json!({"rec_id": "absent"}),
        json!({"rec_id": "array", "x": [{"n": 2}, {"n": 1}]}),
        json!({"rec_id": "empty-array", "x": []}),
        json!({"rec_id": "empty-object", "x": {}}),
        json!({"rec_id": "lone", "x": {"n": 1}}),
        json!({"rec_id": "mixed", "x": [1, {"rec_id": "target"}, [{"n": 1}], null, {"n": 1}]}),
        json!({"rec_id": "nested-array", "x": [[{"n": 1}]]}),
        json!({"rec_id": "nested-object", "x": {"inner": {"n": 1}}}),
        json!({"rec_id": "null", "x": null}),
        json!({"rec_id": "reference", "x": {"rec_id": "target"}}),
        json!({"rec_id": "references", "x": [{"rec_id": "target"}]}),
        json!({"rec_id": "scalars", "x": [1, "n", null]}),
        json!({"rec_id": "split", "x": [{"n": 1, "m": 0}, {"n": 0, "m": 1}]}),
        json!({"rec_id": "target", "n": 1, "m": 1}),
    ]
}

#[test]
fn a_lone_plain_object_and_each_plain_object_of_an_array_are_the_candidates() {
    let entities = shapes();

    // The identity predicate holds of any candidate, so this lists who has one. A
    // reference, a scalar, a null and a nested array are not candidates.
    assert_eq!(
        matching(&entities, json!({"x": {"$elemMatch": {}}})),
        [
            "array",
            "empty-object",
            "lone",
            "mixed",
            "nested-object",
            "split"
        ]
    );
    assert_eq!(
        matching(&entities, json!({"x": {"$elemMatch": {"n": 1}}})),
        ["array", "lone", "mixed", "split"]
    );
    // A reference is skipped, so the stored target's own fields are not tested.
    assert_eq!(
        matching(&entities, json!({"x": {"$elemMatch": {"n": 1, "m": 1}}})),
        none()
    );
    // An object inside the candidate is selected by a second operator.
    assert_eq!(
        matching(
            &entities,
            json!({"x": {"$elemMatch": {"inner": {"$elemMatch": {"n": 1}}}}})
        ),
        ["nested-object"]
    );
}

#[test]
fn not_around_the_field_negates_the_whole_existential() {
    let entities = shapes();
    let without: Vec<String> =
        matching(&entities, json!({"$not": {"x": {"$elemMatch": {"n": 1}}}}));

    assert_eq!(
        without,
        [
            "absent",
            "empty-array",
            "empty-object",
            "nested-array",
            "nested-object",
            "null",
            "reference",
            "references",
            "scalars",
            "target"
        ]
    );
    // Inside, it asks for an object that fails, which is a different question.
    assert_eq!(
        matching(&entities, json!({"x": {"$elemMatch": {"$not": {"n": 1}}}})),
        ["array", "empty-object", "nested-object", "split"]
    );
}

#[test]
fn the_clauses_inside_test_the_same_object() {
    let entities = shapes();

    assert_eq!(
        matching(
            &entities,
            json!({"x": {"$elemMatch": {"$or": [{"n": 2}, {"m": 1}]}}})
        ),
        ["array", "split"]
    );
    assert_eq!(
        matching(
            &entities,
            json!({"x": {"$elemMatch": {"$and": [{"n": 1}, {"m": {"$exists": false}}]}}})
        ),
        ["array", "lone", "mixed"]
    );
}

#[test]
fn sibling_operators_on_the_field_are_anded_with_it() {
    let entities = shapes();

    assert_eq!(
        matching(
            &entities,
            json!({"x": {"$contains": {"n": 2}, "$elemMatch": {"n": 1}}})
        ),
        ["array"]
    );
    assert_eq!(
        matching(
            &entities,
            json!({"x": {"$eq": {"n": 1}, "$elemMatch": {"n": 1}}})
        ),
        ["lone"]
    );
    assert_eq!(
        matching(
            &entities,
            json!({"x": {"$refers": "target", "$elemMatch": {"n": 1}}})
        ),
        ["mixed"]
    );
}

// ── `$some` in object scope ─────────────────────────────────────────────────

/// Owners of embedded objects that refer in each way the item names, and their targets.
fn roles() -> Vec<Value> {
    vec![
        json!({"rec_id": "dangling", "evidence": [{"source": {"rec_id": "gone"}}]}),
        json!({"rec_id": "listed", "evidence": [{"sources": [{"rec_id": "p"}, {"rec_id": "q"}]}]}),
        json!({"rec_id": "nested", "evidence": [
            {"source": {"paper": {"rec_id": "p"}, "reviewer": {"rec_id": "r"}}},
        ]}),
        json!({"rec_id": "p", "status": "credible"}),
        json!({"rec_id": "q", "status": "discredited"}),
        json!({"rec_id": "r", "status": "discredited"}),
        json!({"rec_id": "review", "cites": {"rec_id": "p"}, "notes": [{"about": {"rec_id": "gone"}}]}),
    ]
}

fn some_in_evidence(inner: Value) -> Value {
    json!({"evidence": {"$elemMatch": inner}})
}

#[test]
fn a_named_field_is_scanned_at_any_depth_and_a_role_is_selected_by_nesting() {
    let entities = roles();
    let discredited =
        |follow: &str| json!({"$some": {"follow": [follow], "where": {"status": "discredited"}}});

    // `source` holds the paper and the reviewer, and a scan of it finds both.
    assert_eq!(
        matching(&entities, some_in_evidence(discredited("source"))),
        ["nested"]
    );

    for (role, expected) in [("paper", none()), ("reviewer", vec!["nested".to_owned()])] {
        assert_eq!(
            matching(
                &entities,
                some_in_evidence(json!({"source": {"$elemMatch": discredited(role)}}))
            ),
            expected,
            "{role}"
        );
    }
}

#[test]
fn one_target_of_a_list_is_tested_whole_in_the_neighbours_where() {
    let entities = roles();

    assert_eq!(
        matching(
            &entities,
            some_in_evidence(json!({"$some": {
                "follow": ["sources"],
                "where": {"rec_id": "p", "status": "discredited"},
            }}))
        ),
        none()
    );
    // A separate `$refers` may be met by a different target of the same object.
    assert_eq!(
        matching(
            &entities,
            some_in_evidence(json!({
                "sources": {"$refers": "p"},
                "$some": {"follow": ["sources"], "where": {"status": "discredited"}},
            }))
        ),
        ["listed"]
    );
}

#[test]
fn a_dangling_reference_in_an_embedded_object_is_not_a_neighbour() {
    let entities = roles();
    let source = json!({"$some": {"follow": ["source"]}});

    assert_eq!(
        matching(&entities, some_in_evidence(source.clone())),
        ["nested"]
    );
    assert_eq!(
        matching(&entities, some_in_evidence(json!({ "$not": source }))),
        ["dangling", "listed"]
    );
    assert_eq!(
        matching(
            &entities,
            some_in_evidence(json!({"source": {"$refers": "gone"}}))
        ),
        ["dangling"]
    );
}

/// The neighbour is a stored entity, so its `where` is the whole language again.
#[test]
fn the_neighbours_where_may_ask_backlinks_and_select_its_own_embedded_objects() {
    let entities = roles();

    // Whose evidence names, as a paper, something a review cites?
    assert_eq!(
        matching(
            &entities,
            some_in_evidence(json!({"source": {"$elemMatch": {"$some": {
                "follow": ["paper"],
                "where": {"$some": {"backlinks": ["cites"]}},
            }}}}))
        ),
        ["nested"]
    );
    // From a stored entity to a neighbour with a matching embedded object, and back in.
    assert_eq!(
        matching(
            &entities,
            json!({"$some": {
                "backlinks": ["cites"],
                "where": {"notes": {"$elemMatch": {"about": {"$refers": "gone"}}}},
            }})
        ),
        ["p"]
    );
}

#[test]
fn a_walk_keeps_what_it_reached_by_an_embedded_object() {
    let mut entities = evidence();
    entities.push(json!({"rec_id": "root", "claims": [{"rec_id": "c1"}, {"rec_id": "c3"}]}));

    assert_eq!(
        selected(
            &entities,
            json!({
                "from": "root",
                "follow": ["claims"],
                "keep": discredited_and_confident(json!(["source"])),
            })
        ),
        ["c3"]
    );
}

// ── refusals ────────────────────────────────────────────────────────────────

const LOCAL_BACKLINKS: &str = "backlinks in $some is not available inside $elemMatch: nothing can \
     refer to an embedded object, which has no rec_id. Use follow";

/// An embedded object has no identity, so nothing can refer to it. Refused wherever it
/// sits, because under `$not` it would be true of everything.
#[test]
fn backlinks_of_an_embedded_object_is_refused_even_under_negation() {
    let backlinks = json!({"$some": {"backlinks": ["cites"]}});

    for inner in [
        backlinks.clone(),
        json!({"$not": backlinks}),
        json!({"$or": [backlinks, {"n": 1}]}),
        json!({"$and": [backlinks, {"n": 1}]}),
        json!({"inner": {"$elemMatch": backlinks}}),
        // A neighbour's embedded object has no identity either.
        json!({"$some": {"follow": ["s"], "where": {"y": {"$elemMatch": backlinks}}}}),
    ] {
        assert_eq!(
            refusal(json!({"x": {"$elemMatch": inner}})),
            LOCAL_BACKLINKS,
            "{inner}"
        );
    }
}

#[test]
fn a_malformed_operator_is_refused_naming_it() {
    for operand in [json!([]), json!("n"), json!(null), json!(1)] {
        assert_eq!(
            refusal(json!({"x": {"$elemMatch": operand}})),
            "$elemMatch must be a predicate object",
            "{operand}"
        );
    }

    // It is a field operator: beside the fields it has no field to read.
    assert_eq!(
        refusal(json!({"$elemMatch": {"n": 1}})),
        r#"predicate operator $elemMatch belongs inside a field's condition object: {"<field>": {"$elemMatch": <operand>}}"#
    );
    // MongoDB tests plain values this way. Here the operator needs a field of the object.
    for inner in [json!({"$gte": 5}), json!({"$not": {"$gte": 5}})] {
        assert_eq!(
            refusal(json!({"x": {"$elemMatch": inner}})),
            r#"$elemMatch tests embedded objects, so $gte needs a field of that object: {"$elemMatch": {"<field>": {"$gte": <operand>}}}"#,
            "{inner}"
        );
    }
    // A neighbour is a stored entity again, so the general sentence returns.
    assert_eq!(
        refusal(json!({"x": {"$elemMatch": {"$some": {"follow": ["s"], "where": {"$gte": 5}}}}})),
        r#"predicate operator $gte belongs inside a field's condition object: {"<field>": {"$gte": <operand>}}"#
    );
    // In object scope the clause has one direction, and the refusal offers no other.
    assert_eq!(
        refusal(json!({"x": {"$elemMatch": {"$some": {"where": {}}}}})),
        "$some must be an object with follow, and an optional where"
    );
    // The operand is a predicate, refused as any predicate is.
    assert_eq!(
        refusal(json!({"x": {"$elemMatch": {"n": {"$near": 1}}}})),
        "unknown predicate operator: $near"
    );
}

const SAME_VALUE: &str = "cannot be satisfied: $eq and $ne are given the same value";

/// As for `$some` (DEC-027): a demanded existential needs an object its predicate can
/// hold of.
#[test]
fn a_demanded_inner_predicate_that_cannot_hold_is_refused_naming_its_field() {
    let impossible = json!({"n": {"$eq": 1, "$ne": 1}});

    for (predicate, sentence) in [
        (
            json!({"x": {"$elemMatch": impossible}}),
            format!("field n {SAME_VALUE}"),
        ),
        (
            json!({"x": {"$elemMatch": {"inner": {"$elemMatch": impossible}}}}),
            format!("field n {SAME_VALUE}"),
        ),
        (
            json!({"x": {"$elemMatch": {"$some": {"follow": "*", "where": impossible}}}}),
            format!("field n {SAME_VALUE}"),
        ),
        (
            json!({"$not": {"$not": {"x": {"$elemMatch": impossible}}}}),
            format!("field n {SAME_VALUE}"),
        ),
        (
            json!({"x": {"$elemMatch": {"$not": {}}}}),
            "$not cannot be satisfied: every entity matches the predicate it negates".to_owned(),
        ),
        // The existing rule: absence beside any other condition.
        (
            json!({"x": {"$exists": false, "$elemMatch": {}}}),
            "field x cannot be satisfied: $exists: false beside any other condition".to_owned(),
        ),
    ] {
        assert_eq!(refusal(predicate.clone()), sentence, "{predicate}");
    }
}

/// A field may always be absent, so the existential can always be false.
#[test]
fn an_impossible_inner_predicate_is_legal_where_the_existential_need_not_hold() {
    let entities = shapes();
    let impossible = json!({"x": {"$elemMatch": {"n": {"$eq": 1, "$ne": 1}}}});

    assert_eq!(
        matching(&entities, json!({ "$not": impossible })).len(),
        entities.len()
    );
    assert_eq!(
        matching(&entities, json!({"$or": [impossible, {"rec_id": "lone"}]})),
        ["lone"]
    );
    // Inside, a negated contradiction is true of every candidate.
    assert_eq!(
        matching(
            &entities,
            json!({"x": {"$elemMatch": {"$not": {"n": {"$eq": 1, "$ne": 1}}}}})
        ),
        matching(&entities, json!({"x": {"$elemMatch": {}}}))
    );
}

/// What bounds `x` to a value no embedded object of which satisfies the operator, with
/// the sentence that refuses it.
fn unmet_by_a_bounded_value() -> [(Value, &'static str); 5] {
    const PINNED: &str =
        "field x cannot be satisfied: $elemMatch is not satisfied by the $eq value";
    const LISTED: &str =
        "field x cannot be satisfied: $elemMatch is not satisfied by any value $in lists";

    [
        (json!({"$eq": [{"n": 1}], "$elemMatch": {"n": 2}}), PINNED),
        // No candidate at all.
        (
            json!({"$eq": [1, {"rec_id": "p"}], "$elemMatch": {}}),
            PINNED,
        ),
        (
            json!({"$eq": [{"inner": {"n": 1}}], "$elemMatch": {"inner": {"$elemMatch": {"n": 2}}}}),
            PINNED,
        ),
        (
            json!({"$in": [[{"n": 1}], {"n": 3}], "$elemMatch": {"n": 2}}),
            LISTED,
        ),
        // Only a value `$ne` leaves is a witness.
        (
            json!({"$in": [[{"n": 1}], [{"n": 2}]], "$ne": [{"n": 2}], "$elemMatch": {"n": 2}}),
            LISTED,
        ),
    ]
}

/// DEC-027: a value the request itself gives decides the operator without the store.
#[test]
fn a_bounded_value_with_no_matching_object_is_refused_only_where_it_is_demanded() {
    let entities = shapes();

    for (conditions, sentence) in unmet_by_a_bounded_value() {
        let impossible = json!({ "x": conditions });

        for demanded in [
            impossible.clone(),
            json!({"$and": [{"n": 1}, impossible]}),
            json!({"$not": {"$not": impossible}}),
            json!({"$not": {"$or": [{"$not": impossible}]}}),
        ] {
            assert_eq!(refusal(demanded.clone()), sentence, "{demanded}");
        }

        assert_eq!(
            matching(&entities, json!({ "$not": impossible })).len(),
            entities.len(),
            "{impossible}"
        );
        assert_eq!(
            matching(&entities, json!({"$or": [impossible, {"rec_id": "lone"}]})),
            ["lone"],
            "{impossible}"
        );
    }
}

#[test]
fn a_bounded_value_with_a_matching_object_is_answered() {
    let mut entities = shapes();
    entities.push(json!({"rec_id": "referring", "x": [{"r": {"rec_id": "gone"}}]}));

    for (conditions, expected) in [
        (json!({"$eq": {"n": 1}, "$elemMatch": {"n": 1}}), "lone"),
        (
            json!({"$in": [[], [{"n": 2}, {"n": 1}]], "$elemMatch": {"n": 2}}),
            "array",
        ),
        // The object that fails the inner predicate is the witness.
        (
            json!({"$eq": [{"n": 2}, {"n": 1}], "$elemMatch": {"$not": {"n": 1}}}),
            "array",
        ),
        // `$refers` reads the object alone, so its target need not be stored.
        (
            json!({"$eq": [{"r": {"rec_id": "gone"}}], "$elemMatch": {"r": {"$refers": "gone"}}}),
            "referring",
        ),
    ] {
        assert_eq!(
            matching(&entities, json!({ "x": conditions })),
            [expected],
            "{conditions}"
        );
    }
}

/// A `$some` at any depth leaves the operator to the store, even where another part of
/// its predicate already fails of the bounded value (IMP-031).
#[test]
fn a_bounded_value_does_not_decide_an_operator_that_asks_about_a_neighbour() {
    let referring = json!([{"n": 1, "r": {"rec_id": "p"}}]);
    let holder = json!({"rec_id": "a", "x": referring});
    let without = [holder.clone()];
    let with = [holder, json!({"rec_id": "p"})];
    let some = json!({"$some": {"follow": ["r"]}});
    let bounded = |inner: &Value| json!({"x": {"$eq": referring, "$elemMatch": inner}});

    // Only the store tells these apart.
    assert_eq!(matching(&with, bounded(&some)), ["a"]);
    assert_eq!(matching(&without, bounded(&some)), none());
    assert_eq!(matching(&with, json!({"$not": bounded(&some)})), ["p"]);
    assert_eq!(matching(&without, json!({"$not": bounded(&some)})), ["a"]);
    assert_eq!(matching(&with, json!({"$or": [bounded(&some)]})), ["a"]);
    assert_eq!(matching(&without, bounded(&json!({ "$not": some }))), ["a"]);

    // Nothing satisfies these, and they are answered empty and not refused.
    for inner in [
        json!({"n": 2, "$some": {"follow": ["r"]}}),
        json!({"n": 2, "$or": [{"$not": some}, {}]}),
        json!({"n": 2, "r": {"$elemMatch": some}}),
    ] {
        assert_eq!(matching(&with, bounded(&inner)), none(), "{inner}");
        assert_eq!(
            matching(&with, json!({"$not": bounded(&inner)})),
            ["a", "p"],
            "{inner}"
        );
        assert_eq!(
            matching(&with, json!({"$or": [bounded(&inner), {"rec_id": "p"}]})),
            ["p"],
            "{inner}"
        );
    }

    // A malformed reference in the caller's operand equals nothing stored.
    assert_eq!(
        matching(
            &with,
            json!({"x": {"$eq": [{"r": {"rec_id": 1}}], "$elemMatch": some}})
        ),
        none()
    );
}

/// The `$some` takes only its own operator out of the check.
#[test]
fn a_neighbour_clause_does_not_hide_a_contradiction_beside_it() {
    let some = json!({"$some": {"follow": ["r"]}});

    for (conditions, sentence) in [
        (
            json!({"$eq": [{"n": 1}], "$contains": {"n": 2}, "$elemMatch": some}),
            "field x cannot be satisfied: $contains is not satisfied by the $eq value",
        ),
        (
            json!({"$eq": [{"n": 1}], "$elemMatch": {
                "$some": {"follow": ["r"]},
                "y": {"$eq": {"n": 1}, "$elemMatch": {"n": 2}},
            }}),
            "field y cannot be satisfied: $elemMatch is not satisfied by the $eq value",
        ),
    ] {
        assert_eq!(
            refusal(json!({ "x": conditions })),
            sentence,
            "{conditions}"
        );
    }
}

/// A pin. Beside `$in`, each condition may find its witness in a different listed value
/// (SL-013), so this is answered empty although nothing satisfies it. Breaking this test
/// is a decision, not a cleanup.
#[test]
fn conditions_witnessed_by_different_listed_values_are_not_refused() {
    assert_eq!(
        matching(
            &shapes(),
            json!({"x": {
                "$in": [[{"n": 1}], [{"n": 2}]],
                "$contains": {"n": 1},
                "$elemMatch": {"n": 2},
            }})
        ),
        none()
    );
}

/// Refused before the store is opened, through either key.
#[test]
fn a_refusal_reaches_the_caller_through_where_and_keep() {
    for key in ["where", "keep"] {
        for (inner, sentence) in [
            (r#"{"$some":{"backlinks":"*"}}"#, LOCAL_BACKLINKS.to_owned()),
            (
                r#"{"n":{"$eq":1,"$ne":1}}"#,
                format!("receptacle: field n {SAME_VALUE}\n"),
            ),
        ] {
            assert_refused(
                &Scratch::new(),
                &[
                    "query",
                    &format!(r#"{{"{key}":{{"x":{{"$elemMatch":{inner}}}}}}}"#),
                ],
                &sentence,
            );
        }
    }
}
