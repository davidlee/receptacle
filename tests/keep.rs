//! `keep`: the predicate that filters what a walk reached (DEC-046, ISS-006).
//!
//! `where` decides which roots enter a walk and is pinned in `tests/predicates.rs`;
//! this file pins the other placement: after discovery, before `order` and
//! `limit`, with the roots subject to it and the walk's own account untouched.
//! The predicate language is one language, so only what depends on the key is
//! repeated here.

use receptacle::declare::Entities;
use receptacle::select::{envelope, select};
use serde_json::{Value, json};

mod common;
use common::{Ran, Scratch, hand_built, parse, receptacle, run, store};

/// The envelope `specification` answers with over `entities`.
fn answer(entities: &Entities, specification: Value) -> Value {
    let specification = parse(specification);

    envelope(&select(entities, &specification).expect("nothing here fails to sort"))
}

/// The ids an envelope returned, in result order.
fn ids(envelope: &Value) -> Vec<&str> {
    envelope["objects"]
        .as_array()
        .expect("an envelope of entities")
        .iter()
        .map(|entity| entity["rec_id"].as_str().expect("a stored identity"))
        .collect()
}

/// A chain `a -> b -> c -> d` in which only `b` fails `status: open`, and `d`
/// also names an entity the store does not hold.
fn chain() -> Entities {
    store(&[
        json!({"rec_id": "a", "status": "open", "next": {"rec_id": "b"}}),
        json!({"rec_id": "b", "status": "closed", "next": {"rec_id": "c"}}),
        json!({"rec_id": "c", "status": "open", "next": {"rec_id": "d"}}),
        json!({"rec_id": "d", "status": "open", "next": {"rec_id": "gone"}}),
    ])
}

// ── placement: after discovery, before order and limit ──────────────────────

#[test]
fn an_entity_that_fails_keep_is_walked_through_to_one_beyond_it() {
    let answered = answer(
        &chain(),
        json!({"from": "a", "follow": ["next"], "depth": 3, "keep": {"status": "open"}}),
    );

    assert_eq!(
        ids(&answered),
        ["a", "c", "d"],
        "`b` is dropped from the answer and still leads to `c`: {answered}"
    );
}

#[test]
fn a_root_is_subject_to_keep_and_is_not_missing_when_it_fails() {
    let answered = answer(
        &chain(),
        json!({"from": "b", "follow": ["next"], "keep": {"status": "open"}}),
    );

    assert_eq!(
        ids(&answered),
        ["c"],
        "the root started the walk: {answered}"
    );
    assert_eq!(
        answered["missing"],
        json!([]),
        "a dropped root was found, so it is not missing: {answered}"
    );
}

#[test]
fn where_and_keep_filter_the_two_ends_of_one_walk() {
    // `where` admits `b` alone as a root; `keep` then drops it from the answer. If
    // either key did the other's work, the answer would be empty or hold `b`.
    let answered = answer(
        &chain(),
        json!({"follow": ["next"], "where": {"status": "closed"}, "keep": {"status": "open"}}),
    );

    assert_eq!(ids(&answered), ["c"], "{answered}");
}

#[test]
fn limit_counts_kept_entities_in_sorted_order() {
    let request = |limit: u64| {
        json!({
            "from": "a",
            "follow": ["next"],
            "depth": 3,
            "keep": {"status": "open"},
            "order": [{"field": "rec_id", "direction": "desc"}],
            "limit": limit,
        })
    };

    // Four reached, three kept: a cap of three omits nothing.
    let whole = answer(&chain(), request(3));
    assert_eq!(ids(&whole), ["d", "c", "a"], "{whole}");
    assert_eq!(whole["truncated"], json!(false), "{whole}");

    let cut = answer(&chain(), request(2));
    assert_eq!(ids(&cut), ["d", "c"], "{cut}");
    assert_eq!(
        cut["truncation_reasons"],
        json!(["result_limit"]),
        "a kept row was omitted: {cut}"
    );
}

// ── provenance: the walk's account is not filtered ──────────────────────────

#[test]
fn depths_and_edges_describe_the_kept_and_the_rest_describes_the_walk() {
    let answered = answer(
        &chain(),
        json!({"from": "a", "follow": ["next"], "depth": 4, "keep": {"status": "open", "rec_id": {"$ne": "d"}}}),
    );

    assert_eq!(ids(&answered), ["a", "c"], "{answered}");
    assert_eq!(
        answered["traversal"]["depths"],
        json!({"a": 0, "c": 2}),
        "a kept entity keeps the depth the walk found it at: {answered}"
    );
    assert_eq!(
        answered["traversal"]["edges"],
        json!([]),
        "`a` and `c` are joined only through the dropped `b`: {answered}"
    );
    assert_eq!(
        answered["dangling"],
        json!([{"source": "d", "field": "next", "target": "gone"}]),
        "a dropped source still reports what the walk met: {answered}"
    );

    let bounded = answer(
        &chain(),
        json!({"from": "a", "follow": ["next"], "keep": {"status": "open"}}),
    );
    assert_eq!(ids(&bounded), ["a"], "{bounded}");
    assert_eq!(
        bounded["traversal"]["frontier"],
        json!(["b"]),
        "the frontier names an entity `keep` dropped: {bounded}"
    );
}

#[test]
fn an_exhausted_budget_is_reported_even_when_nothing_is_kept() {
    let answered = answer(
        &chain(),
        json!({"from": "a", "follow": ["next"], "depth": 3, "budget": 1, "keep": {"status": "none"}}),
    );

    assert_eq!(answered["objects"], json!([]), "{answered}");
    assert_eq!(answered["truncated"], json!(true), "{answered}");
    assert_eq!(
        answered["truncation_reasons"],
        json!(["traversal_budget"]),
        "an empty answer from a stopped walk is not a complete one: {answered}"
    );
}

// ── without a walk ──────────────────────────────────────────────────────────

#[test]
fn without_a_walk_keep_answers_what_where_answers() {
    let filtered = |key: &str| {
        answer(
            &chain(),
            json!({key: {"status": "open"}, "from": ["d", "b", "a", "nope"], "limit": 1}),
        )
    };

    assert_eq!(filtered("keep"), filtered("where"));
    assert_eq!(ids(&filtered("keep")), ["d"], "and it is not empty");
}

// ── the binary: one call in all four verbs, and the refusals ────────────────

/// ISS-006's case in small: a section with no `status`, holding two open tensions
/// and a settled one.
fn section() -> Scratch {
    let scratch = Scratch::new();
    let declared = run(
        &scratch,
        &["declare", "-"],
        Some(
            &json!([
                {"rec_id": "sec-tensions", "type": "section", "title": "Tensions"},
                {"rec_id": "t-1", "status": "open", "title": "One", "part-of": {"rec_id": "sec-tensions"}},
                {"rec_id": "t-2", "status": "settled", "title": "Two", "part-of": {"rec_id": "sec-tensions"}},
                {"rec_id": "t-3", "status": "open", "title": "Three", "part-of": {"rec_id": "sec-tensions"}},
            ])
            .to_string(),
        ),
    );
    assert_eq!(declared.code, 0, "{}", declared.stderr);

    scratch
}

#[test]
fn open_items_under_a_container_answer_in_one_call_in_every_verb() {
    let scratch = section();
    let words = ["sec-tensions", "--backlinks", "part-of", "status=open"];
    let json = r#"{"from":"sec-tensions","backlinks":["part-of"],"keep":{"status":"open"}}"#;
    let spoken = |verb: &'static str| -> Ran {
        let line: Vec<&str> = std::iter::once(verb).chain(words).collect();
        receptacle(&scratch, &line)
    };

    let q = spoken("q");
    q.assert_one_json_line("the short form");
    assert_eq!(
        ids(&q.json()),
        ["t-1", "t-3"],
        "the section has no status, so it drops out of its own answer"
    );
    assert_eq!(q.stdout, receptacle(&scratch, &["query", json]).stdout);

    let r = spoken("r");
    assert_eq!(r.code, 0, "{}", r.stderr);
    assert_eq!(r.stdout, "## One\n\n## Three\n");
    assert_eq!(r.stdout, receptacle(&scratch, &["render", json]).stdout);
}

#[test]
fn a_bad_keep_is_refused_as_a_bad_where_is_before_any_store_is_opened() {
    // No store exists, so exit 2 rather than 1 is the ordering evidence.
    let scratch = Scratch::new();
    let refusal = |key: &str, predicate: &str| {
        let ran = receptacle(&scratch, &["query", &format!(r#"{{"{key}":{predicate}}}"#)]);
        assert_eq!(ran.code, 2, "{key} {predicate}: {}", ran.stderr);
        assert_eq!(ran.stdout, "", "{key} {predicate}");

        ran.stderr
    };

    // The one sentence that names the key names the key that was wrong.
    assert_eq!(
        refusal("keep", "[]"),
        "receptacle: keep must be a predicate object\n"
    );

    // The others name the operator or the field, and are the same sentence.
    for predicate in [
        r#"{"x":{"$in":1}}"#,
        r#"{"$foo":1}"#,
        r#"{"$ne":"x"}"#,
        r#"{"$not":[]}"#,
        r#"{"status":{"$eq":"open","$ne":"open"}}"#,
        r#"{"status":{"$in":[]}}"#,
    ] {
        assert_eq!(
            refusal("keep", predicate),
            refusal("where", predicate),
            "{predicate}"
        );
    }
}

#[test]
fn a_walk_finds_a_recent_child_beyond_entities_without_times() {
    // The root and the section have no times, as an older writer left them.
    let scratch = hand_built(json!([
        {"rec_id": "doc"},
        {"rec_id": "section", "part-of": {"rec_id": "doc"}},
        {"rec_id": "recent", "part-of": {"rec_id": "section"}, "rec_updated": "2026-12-30T00:00:00Z"},
        {"rec_id": "stale", "part-of": {"rec_id": "section"}, "rec_updated": "2026-12-01T00:00:00Z"},
    ]));
    let walk = |key: &str| {
        let mut specification = json!({"from": ["doc"], "backlinks": ["part-of"], "depth": 2});
        specification[key] = json!({"rec_updated": {"$gte": "2026-12-29T00:00:00Z"}});
        let ran = receptacle(&scratch, &["query", &specification.to_string()]);
        assert_eq!(ran.code, 0, "{specification}: {}", ran.stderr);

        ran
    };

    let q = receptacle(
        &scratch,
        &[
            "q",
            "doc",
            "--backlinks",
            "part-of",
            "--depth",
            "2",
            "--since",
            "2026-12-29",
        ],
    );
    q.assert_one_json_line("the short form");
    assert_eq!(ids(&q.json()), ["recent"], "`stale` is reached and dropped");
    assert_eq!(q.stdout, walk("keep").stdout);

    assert_eq!(
        walk("where").json()["objects"],
        json!([]),
        "as `where` the predicate refuses the root, and nothing is walked"
    );
}
