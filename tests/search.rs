//! `search`: which of a selection's entities hold the words asked for, and in what
//! order the four verbs that take a specification answer with them.
//!
//! What matches and how it scores is pinned beside the module, in `src/search.rs`.
//! This file pins where the step sits: after `where`, the walk and `keep`, before
//! `order` and `limit`, scored over the whole store.

use serde_json::{Value, json};

mod common;
use common::{Scratch, keys, receptacle, stored};

/// The envelope `query` answers `specification` with, on a successful run.
fn answer(scratch: &Scratch, specification: &Value) -> Value {
    let ran = receptacle(scratch, &["query", &specification.to_string()]);
    ran.assert_one_json_line(&specification.to_string());

    ran.json()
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

/// Matches for `merge` whose rank, `c` then `b` then `a`, is the reverse of their
/// id order, and one entity, `d`, that holds no match. `pos` orders them a third
/// way.
fn merges() -> Scratch {
    stored(json!([
        {"rec_id": "a", "title": "merge other other", "pos": 3, "tag": "odd"},
        {"rec_id": "b", "title": "merge merge other", "pos": 1, "tag": "even"},
        {"rec_id": "c", "title": "merge merge merge", "pos": 2, "tag": "odd"},
        {"rec_id": "d", "title": "other other other", "pos": 0, "tag": "odd"},
    ]))
}

#[test]
fn search_drops_what_does_not_match_and_ranks_the_rest() {
    let scratch = merges();

    let found = answer(&scratch, &json!({"search": "merge"}));
    assert_eq!(ids(&found), ["c", "b", "a"], "{found}");
    assert_eq!(found["truncated"], json!(false), "{found}");

    let filtered = answer(
        &scratch,
        &json!({"search": "merge", "where": {"tag": "odd"}}),
    );
    assert_eq!(ids(&filtered), ["c", "a"], "{filtered}");
}

#[test]
fn search_filters_what_a_walk_reached_and_leaves_its_account() {
    // `hub` and `mid` hold no match: the root is dropped like any other, and the
    // walk still passes through `mid` to `far`. `keep` drops `near`, a match.
    let scratch = stored(json!([
        {"rec_id": "hub", "next": [{"rec_id": "mid"}, {"rec_id": "near"}]},
        {"rec_id": "mid", "title": "other", "next": {"rec_id": "far"}},
        {"rec_id": "near", "title": "merge", "tag": "old"},
        {"rec_id": "far", "title": "merge", "next": {"rec_id": "beyond"}},
        {"rec_id": "beyond", "title": "merge"},
        {"rec_id": "apart", "title": "merge"},
    ]));
    let walk = json!({
        "from": "hub",
        "follow": ["next"],
        "depth": 2,
        "keep": {"tag": {"$exists": false}},
    });
    let mut searched = walk.clone();
    searched["search"] = json!("merge");

    let plain = answer(&scratch, &walk);
    let found = answer(&scratch, &searched);

    assert_eq!(ids(&plain), ["hub", "mid", "far"], "{plain}");
    assert_eq!(ids(&found), ["far"], "{found}");
    assert_eq!(found["traversal"]["frontier"], json!(["far"]), "{found}");
    assert_eq!(
        found["traversal"]["frontier"],
        plain["traversal"]["frontier"]
    );
    assert_eq!(found["dangling"], plain["dangling"]);
}

#[test]
fn order_replaces_the_ranking() {
    let scratch = merges();

    let found = answer(
        &scratch,
        &json!({"search": "merge", "order": [{"field": "pos"}]}),
    );

    assert_eq!(
        ids(&found),
        ["b", "c", "a"],
        "`d` is still dropped: {found}"
    );
}

#[test]
fn limit_keeps_the_best() {
    let scratch = merges();

    let cut = answer(&scratch, &json!({"search": "merge", "limit": 2}));
    assert_eq!(ids(&cut), ["c", "b"], "{cut}");
    assert_eq!(cut["truncated"], json!(true), "{cut}");
    assert_eq!(cut["truncation_reasons"], json!(["result_limit"]), "{cut}");

    // `d` does not match, so a cap of three omits nothing.
    let whole = answer(&scratch, &json!({"search": "merge", "limit": 3}));
    assert_eq!(ids(&whole), ["c", "b", "a"], "{whole}");
    assert_eq!(whole["truncated"], json!(false), "{whole}");
}

#[test]
fn the_statistics_ignore_the_selection() {
    // Over the whole store `ember` is rare and `quartz` common, so `y` leads.
    // Over `y` and `b` alone the two are equally rare, and `b`'s two would win.
    // `b` sorts first by id and is discovered first, so nothing else puts `y`
    // ahead of it.
    let mut entities = vec![
        json!({"rec_id": "y", "t": "ember other other other", "pick": "yes"}),
        json!({"rec_id": "b", "t": "quartz quartz other other", "pick": "yes"}),
        json!({"rec_id": "hub", "next": [{"rec_id": "b"}, {"rec_id": "y"}]}),
    ];
    entities.extend(
        (0..20).map(|n| json!({"rec_id": format!("m{n:02}"), "t": "quartz other other other"})),
    );
    let scratch = stored(Value::Array(entities));

    let unfiltered = answer(&scratch, &json!({"search": "ember quartz"}));
    assert_eq!(ids(&unfiltered)[..2], ["y", "b"], "{unfiltered}");

    let filtered = answer(
        &scratch,
        &json!({"search": "ember quartz", "where": {"pick": "yes"}}),
    );
    assert_eq!(ids(&filtered), ["y", "b"], "{filtered}");

    let walked = answer(
        &scratch,
        &json!({"search": "ember quartz", "from": "hub", "follow": ["next"]}),
    );
    assert_eq!(ids(&walked), ["y", "b"], "{walked}");
}

#[test]
fn a_word_no_entity_holds_answers_empty() {
    let scratch = merges();

    let found = answer(&scratch, &json!({"search": "orchid"}));

    assert_eq!(found["objects"], json!([]), "{found}");
    assert_eq!(found["truncated"], json!(false), "{found}");
}

#[test]
fn search_keeps_the_envelopes_members() {
    let scratch = merges();

    for specification in [
        json!({}),
        json!({"from": ["a", "gone"], "follow": "*", "select": ["title"]}),
    ] {
        let mut searched = specification.clone();
        searched["search"] = json!("merge");

        let plain = answer(&scratch, &specification);
        let found = answer(&scratch, &searched);

        assert_eq!(keys(&found), keys(&plain), "{searched}");
        assert!(!ids(&found).is_empty(), "{found}");
        assert_eq!(
            keys(&found["objects"][0]),
            keys(&plain["objects"][0]),
            "{searched}"
        );
    }
}

#[test]
fn r_prints_the_matches_best_first() {
    let scratch = merges();
    let stdout = |arguments: &[&str]| {
        let ran = receptacle(&scratch, arguments);
        assert_eq!(ran.code, 0, "{arguments:?}: {}", ran.stderr);

        ran.stdout
    };

    let found = stdout(&["r", "--search", "merge"]);

    assert_eq!(found, stdout(&["r", "c", "b", "a"]));
    assert_eq!(found, stdout(&["render", r#"{"search":"merge"}"#]));
    assert_eq!(
        stdout(&["q", "--search", "merge", "--ids"]),
        stdout(&["query", r#"{"search":"merge","select":["rec_id"]}"#])
    );
}

#[test]
fn an_exhausted_walk_is_not_absence() {
    let scratch = stored(json!([
        {"rec_id": "a", "next": {"rec_id": "b"}},
        {"rec_id": "b", "next": {"rec_id": "c"}},
        {"rec_id": "c", "title": "merge"},
    ]));

    let found = answer(
        &scratch,
        &json!({"search": "merge", "from": "a", "follow": ["next"], "depth": 3, "budget": 1}),
    );

    assert_eq!(found["objects"], json!([]), "{found}");
    assert_eq!(found["truncated"], json!(true), "{found}");
    assert_eq!(
        found["truncation_reasons"],
        json!(["traversal_budget"]),
        "{found}"
    );
    assert_eq!(found["traversal"]["frontier"], json!(["b"]), "{found}");
}

#[test]
fn a_search_without_words_is_refused_before_the_store() {
    // No store exists, so exit 2 rather than 1 is the ordering evidence.
    let scratch = Scratch::new();
    let mut lines: Vec<Vec<String>> = Vec::new();
    let line = |words: &[&str]| words.iter().map(|word| (*word).to_owned()).collect();

    for value in [r#""""#, r#""--""#, "1"] {
        let specification = format!(r#"{{"search":{value}}}"#);
        for verb in ["query", "render"] {
            lines.push(line(&[verb, &specification]));
        }
        for verb in ["q", "r"] {
            lines.push(line(&[verb, "-j", &specification]));
        }
    }
    // The flag carries text, so it cannot spell a value that is not a string.
    for verb in ["q", "r"] {
        lines.push(line(&[verb, "--search", ""]));
        lines.push(line(&[verb, "--search=--"]));
    }

    for arguments in &lines {
        let ran = receptacle(&scratch, arguments);

        assert_eq!(ran.code, 2, "{arguments:?}: {}", ran.stderr);
        assert_eq!(ran.stdout, "", "{arguments:?}");
        assert_eq!(
            ran.stderr, "receptacle: search must be a string holding at least one word\n",
            "{arguments:?}"
        );
        assert!(!scratch.has_store(), "{arguments:?} creates nothing");
    }
}
