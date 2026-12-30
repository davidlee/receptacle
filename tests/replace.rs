//! IMP-027: `replace` changes part of one stored text field, so a caller never
//! resends the rest of it (DEC-050).

use serde_json::{Value, json};

mod common;
use common::{Scratch, assert_refused, counts, field, hand_built, receptacle, run, stored};

fn body(text: &str) -> Scratch {
    stored(json!({"rec_id": "a", "body": text}))
}

fn replace(scratch: &Scratch, replacements: &Value) -> common::Ran {
    receptacle(
        scratch,
        &["replace", "a", "body", &replacements.to_string()],
    )
}

fn refused(scratch: &Scratch, replacements: &Value, sentence: &str) {
    assert_refused(
        scratch,
        &["replace", "a", "body", &replacements.to_string()],
        sentence,
    );
}

#[test]
fn the_one_occurrence_is_replaced_and_every_other_byte_kept() {
    let scratch = body("  one\r\n\n\"it's\" two\n");

    replace(&scratch, &json!({"old": "\"it's\"", "new": "$1 \\"})).assert_one_json_line("replace");

    assert_eq!(field(&scratch, "a", "body"), "  one\r\n\n$1 \\ two\n");
}

#[test]
fn replacements_are_read_from_a_pipe() {
    for arguments in [
        &["replace", "a", "body"][..],
        &["replace", "a", "body", "-"],
    ] {
        let scratch = body("one two");

        run(&scratch, arguments, Some(r#"[{"old": "two", "new": "2"}]"#))
            .assert_one_json_line("replace from a pipe");

        assert_eq!(field(&scratch, "a", "body"), "one 2");
    }
}

#[test]
fn each_replacement_reads_the_result_of_the_one_before() {
    let scratch = body("one");

    let ran = replace(
        &scratch,
        &json!([{"old": "one", "new": "two"}, {"old": "two", "new": "three"}]),
    );

    assert_eq!(ran.json()["counts"], counts(0, 0, 1));
    assert_eq!(field(&scratch, "a", "body"), "three");
}

#[test]
fn an_empty_new_text_deletes_the_old() {
    let scratch = body("one two");

    replace(&scratch, &json!({"old": " two", "new": ""}));
    assert_eq!(field(&scratch, "a", "body"), "one");

    replace(&scratch, &json!({"old": "one", "new": ""}));
    assert_eq!(field(&scratch, "a", "body"), "");
}

#[test]
fn old_text_found_other_than_once_is_refused_with_its_count() {
    let scratch = body("one two two ééé");

    refused(&scratch, &json!({"old": "three", "new": "3"}), "0 times");
    refused(&scratch, &json!({"old": "two", "new": "2"}), "2 times");
    // Overlapping places are as ambiguous as separate ones.
    refused(&scratch, &json!({"old": "éé", "new": "e"}), "2 times");
}

#[test]
fn one_failing_replacement_writes_none_of_them() {
    let scratch = body("one two");

    refused(
        &scratch,
        &json!([{"old": "one", "new": "1"}, {"old": "gone", "new": ""}]),
        "replacement 2",
    );
}

#[test]
fn only_old_and_new_texts_are_a_replacement() {
    let scratch = body("one");

    for malformed in [
        json!([]),
        json!("one"),
        json!(["one"]),
        json!({"old": "one"}),
        json!({"old": "one", "new": null}),
        json!({"old": "one", "new": "1", "all": true}),
    ] {
        refused(&scratch, &malformed, "{\"old\": TEXT, \"new\": TEXT}");
    }

    refused(
        &scratch,
        &json!({"old": "", "new": "1"}),
        "\"old\" is empty",
    );
}

#[test]
fn what_holds_no_text_cannot_be_replaced_in() {
    let scratch = stored(json!({"rec_id": "a", "score": 1, "about": {"rec_id": "a"}, "t": "x"}));
    let edit = r#"{"old": "x", "new": "DROP"}"#;

    for name in ["score", "about"] {
        assert_refused(
            &scratch,
            &["replace", "a", name, edit],
            &format!("field {name} of a does not hold text"),
        );
    }
    assert_refused(
        &scratch,
        &["replace", "a", "gone", edit],
        "a has no field gone",
    );
    assert_refused(&scratch, &["replace", "b", "t", edit], "no entity b");
    assert_refused(&scratch, &["replace", "a", "rec_id", edit], "identity");
    assert_refused(&scratch, &["replace", "a", "t", edit], "exactly DROP");
}

#[test]
fn the_reply_is_declares_receipt() {
    let scratch = body("one");

    assert_eq!(
        replace(&scratch, &json!({"old": "one", "new": "two"})).json(),
        json!({
            "counts": counts(0, 0, 1), "generated": [], "missing": [],
            "previous": [{"rec_id": "a", "body": "one"}]
        })
    );
    assert_eq!(
        receptacle(
            &scratch,
            &[
                "replace",
                "a",
                "body",
                r#"{"old": "two", "new": "two"}"#,
                "-c"
            ],
        )
        .json(),
        json!({"counts": counts(0, 1, 0), "generated": [], "missing": []})
    );
}

#[test]
fn an_absent_store_is_not_created() {
    let scratch = Scratch::new();

    let ran = replace(&scratch, &json!({"old": "one", "new": "two"}));

    assert_eq!(ran.code, 1, "{}", ran.stderr);
    assert!(!scratch.has_store());
}

#[test]
fn rec_created_and_rec_updated_are_refused_before_the_store_is_read() {
    // The stored values are of a type replace cannot work on.
    let scratch = hand_built(json!([{"rec_id": "a", "rec_created": 1, "rec_updated": 1}]));
    let before = scratch.tree();
    let absent = Scratch::new();

    for name in ["rec_created", "rec_updated"] {
        let sentence = format!("{name} is reserved at an entity's root");

        let replacement = r#"{"old": "1", "new": "2"}"#;

        for arguments in [
            vec!["replace", "a", name, replacement],
            vec!["replace", "a", name, "{}"],
            vec!["replace", "ghost", name, replacement],
        ] {
            assert_refused(&scratch, &arguments, &sentence);

            let ran = receptacle(&absent, &arguments);
            assert_eq!(ran.code, 2, "{arguments:?}: {}", ran.stderr);
        }
    }

    assert_eq!(scratch.tree(), before);
    assert!(!absent.has_store());
}
