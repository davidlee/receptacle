//! `find` and `f`: the hits a search answers with, each an entity beside a
//! snippet.
//!
//! What matches, how it ranks and where a snippet is cut are `src/search.rs`'s;
//! where search sits in a selection is `tests/search.rs`'s. This file pins what
//! these two verbs add: the reply, their defaults and their one refusal.

use serde_json::{Value, json};

mod common;
use common::{Scratch, keys, receptacle, stored};

/// The reply `find` answers `specification` with, on a successful run.
fn found(scratch: &Scratch, specification: &Value) -> Value {
    let ran = receptacle(scratch, &["find", &specification.to_string()]);
    ran.assert_one_json_line(&specification.to_string());

    ran.json()
}

/// The entities of a reply's hits, best first.
fn entities(reply: &Value) -> Vec<&Value> {
    reply["hits"]
        .as_array()
        .expect("a list of hits")
        .iter()
        .map(|hit| &hit["entity"])
        .collect()
}

/// Eleven matches of equal rank, one more than `find`'s default cap, so they
/// order by id.
fn eleven() -> Scratch {
    let entities = (0..11)
        .map(|n| json!({"rec_id": format!("n{n:02}"), "type": "note", "title": "merge", "x": n}))
        .collect();

    stored(Value::Array(entities))
}

#[test]
fn the_reply_of_find_whole() {
    // `b` ranks first though `a` sorts first by id.
    let scratch = stored(json!([
        {"rec_id": "a", "type": "note", "title": "merge other other", "extra": 1},
        {"rec_id": "b", "type": "note", "title": "merge merge merge", "extra": 2},
        {"rec_id": "c", "type": "note", "title": "other"},
    ]));

    let ran = receptacle(&scratch, &["find", r#"{"search":"merge"}"#]);

    assert_eq!(ran.code, 0, "{}", ran.stderr);
    assert_eq!(ran.stderr, "");
    assert_eq!(
        ran.stdout,
        concat!(
            r#"{"hits":["#,
            r#"{"entity":{"rec_id":"b","title":"merge merge merge","type":"note"},"#,
            r#""snippet":"merge merge merge"},"#,
            r#"{"entity":{"rec_id":"a","title":"merge other other","type":"note"},"#,
            r#""snippet":"merge other other"}"#,
            r#"],"missing":[],"truncated":false,"truncation_reasons":[]}"#,
            "\n"
        )
    );
    assert_eq!(
        receptacle(&scratch, &["f", "merge"]).stdout,
        ran.stdout,
        "`f` with the word is the same reply"
    );
}

#[test]
fn the_defaults_give_way() {
    let scratch = eleven();

    let defaulted = found(&scratch, &json!({"search": "merge"}));
    assert_eq!(entities(&defaulted).len(), 10, "{defaulted}");
    assert_eq!(defaulted["truncated"], json!(true), "{defaulted}");
    assert_eq!(
        defaulted["truncation_reasons"],
        json!(["result_limit"]),
        "{defaulted}"
    );
    assert_eq!(
        entities(&defaulted)[0],
        &json!({"rec_id": "n00", "type": "note", "title": "merge"})
    );

    // 100 is `query`'s default, and given here it is a limit like any other.
    for limit in [11, 100] {
        let given = found(&scratch, &json!({"search": "merge", "limit": limit}));
        assert_eq!(entities(&given).len(), 11, "{given}");
        assert_eq!(given["truncated"], json!(false), "{given}");
    }

    for (select, entity) in [
        (json!(["x"]), json!({"rec_id": "n00", "x": 0})),
        (json!([]), json!({"rec_id": "n00"})),
    ] {
        let given = found(&scratch, &json!({"search": "merge", "select": select}));
        assert_eq!(entities(&given)[0], &entity, "{given}");
    }

    let queried = receptacle(&scratch, &["query", r#"{"search":"merge"}"#]).json();
    assert_eq!(
        queried["objects"].as_array().map(Vec::len),
        Some(11),
        "`query` keeps its own cap: {queried}"
    );
}

#[test]
fn a_root_that_is_not_stored_is_missing() {
    let scratch = stored(json!([{"rec_id": "a", "title": "merge"}]));

    let reply = found(&scratch, &json!({"search": "merge", "from": ["a", "gone"]}));

    assert_eq!(reply["missing"], json!(["gone"]), "{reply}");
    assert_eq!(
        entities(&reply),
        [&json!({"rec_id": "a", "title": "merge"})]
    );
}

#[test]
fn a_stored_snippet_field_is_the_entitys_own() {
    let scratch = stored(json!([
        {"rec_id": "a", "title": "merge", "snippet": "stored text"},
    ]));

    let reply = found(&scratch, &json!({"search": "merge", "select": ["snippet"]}));

    assert_eq!(
        reply["hits"],
        json!([{"entity": {"rec_id": "a", "snippet": "stored text"}, "snippet": "merge"}])
    );
}

#[test]
fn an_exhausted_walk_is_not_absence() {
    let scratch = stored(json!([
        {"rec_id": "a", "next": {"rec_id": "b"}},
        {"rec_id": "b", "next": {"rec_id": "c"}},
        {"rec_id": "c", "title": "merge"},
    ]));

    let reply = found(
        &scratch,
        &json!({"search": "merge", "from": "a", "follow": ["next"], "depth": 3, "budget": 1}),
    );

    assert_eq!(
        reply,
        json!({
            "hits": [],
            "missing": [],
            "truncated": true,
            "truncation_reasons": ["traversal_budget"],
        })
    );
}

#[test]
fn find_leaves_a_walks_provenance_to_query() {
    let scratch = stored(json!([
        {"rec_id": "a", "title": "merge", "next": {"rec_id": "nowhere"}},
    ]));
    let walk = json!({"search": "merge", "from": "a", "follow": ["next"]});

    let reply = found(&scratch, &walk);
    let queried = receptacle(&scratch, &["query", &walk.to_string()]).json();

    assert_ne!(queried["dangling"], json!([]), "{queried}");
    assert_eq!(
        keys(&reply),
        ["hits", "missing", "truncated", "truncation_reasons"].into()
    );
}

#[test]
fn find_and_f_need_search() {
    // No store exists, so exit 2 rather than 1 is the ordering evidence.
    let scratch = Scratch::new();
    let lines: [&[&str]; 6] = [
        &["find", "{}"],
        &["find", r#"{"from":"a","select":["title"],"limit":1}"#],
        &["f"],
        &["f", "x=1"],
        &["f", "--from=a"],
        &["f", "-j", "{}"],
    ];

    for arguments in lines {
        let ran = receptacle(&scratch, arguments);

        assert_eq!(ran.code, 2, "{arguments:?}: {}", ran.stderr);
        assert_eq!(ran.stdout, "", "{arguments:?}");
        assert_eq!(
            ran.stderr,
            "receptacle: find needs search: give f a word to search for, or find a \"search\" key\n",
            "{arguments:?}"
        );
        assert!(!scratch.has_store(), "{arguments:?} creates nothing");
    }
}
