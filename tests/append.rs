//! IMP-023: `append` extends one stored field, text or references, in one locked
//! write, so a caller never resends the value it is adding to.

use std::process::Stdio;

use serde_json::{Value, json};

mod common;
use common::{Ran, Scratch, counts, receptacle, run};

/// A scratch store holding `entities`.
fn stored(entities: Value) -> Scratch {
    let scratch = Scratch::new();
    let declared = receptacle(&scratch, &["declare", &entities.to_string()]);
    assert_eq!(declared.code, 0, "{}", declared.stderr);

    scratch
}

/// One field of one stored entity, read back through the binary.
fn field(scratch: &Scratch, id: &str, name: &str) -> Value {
    receptacle(scratch, &["get", id]).json()["objects"][0][name].clone()
}

/// A refusal: exit 2, nothing on stdout, and entity `a` as it was.
fn assert_refused(scratch: &Scratch, arguments: &[&str], sentence: &str) {
    let before = receptacle(scratch, &["get", "a"]).stdout;
    let ran = receptacle(scratch, arguments);

    assert_eq!(ran.code, 2, "{arguments:?}: {}", ran.stderr);
    assert_eq!(ran.stdout, "", "{arguments:?}");
    assert!(
        ran.stderr.contains(sentence),
        "{arguments:?}: {}",
        ran.stderr
    );
    assert_eq!(
        receptacle(scratch, &["get", "a"]).stdout,
        before,
        "{arguments:?}"
    );
}

fn missing(ran: &Ran) -> Value {
    ran.json()["missing"].clone()
}

#[test]
fn text_is_joined_by_exactly_one_blank_line() {
    for (stored_text, added) in [
        ("one", "two"),
        ("one\n", "two\n"),
        ("one\n\n\n", "\n\ntwo"),
        ("one\r\n", "\r\ntwo\r\n"),
    ] {
        let scratch = stored(json!({"rec_id": "a", "body": stored_text}));

        receptacle(&scratch, &["append", "a", "body", added]).assert_one_json_line("append");

        assert_eq!(
            field(&scratch, "a", "body"),
            json!("one\n\ntwo"),
            "{stored_text:?} + {added:?}"
        );
    }
}

#[test]
fn only_line_breaks_are_trimmed_at_the_join() {
    let scratch = stored(json!({"rec_id": "a", "body": "one  "}));

    receptacle(&scratch, &["append", "a", "body", "    two  "]);

    assert_eq!(field(&scratch, "a", "body"), json!("one  \n\n    two  "));
}

#[test]
fn text_is_read_from_a_pipe_verbatim() {
    for arguments in [&["append", "a", "body"][..], &["append", "a", "body", "-"]] {
        let scratch = stored(json!({"rec_id": "a", "body": "one"}));

        let ran = run(&scratch, arguments, Some("say \"it's\"\n\n- {two}\n"));

        ran.assert_one_json_line("append from a pipe");
        assert_eq!(
            field(&scratch, "a", "body"),
            json!("one\n\nsay \"it's\"\n\n- {two}")
        );
    }
}

#[test]
fn an_absent_or_empty_field_takes_the_text_alone() {
    let scratch = stored(json!({"rec_id": "a", "empty": ""}));

    for name in ["empty", "body"] {
        receptacle(&scratch, &["append", "a", name, "first\n"]);
        assert_eq!(field(&scratch, "a", name), json!("first"), "{name}");
    }
}

#[test]
fn a_reference_joins_the_list_in_every_stored_shape() {
    let (x, y, z) = (
        json!({"rec_id": "x"}),
        json!({"rec_id": "y"}),
        json!({"rec_id": "z"}),
    );
    let scratch = stored(json!([
        {"rec_id": "a", "array": [x], "object": x},
        {"rec_id": "x", "title": "x"},
        {"rec_id": "y", "title": "y"},
        {"rec_id": "z", "title": "z"},
    ]));

    for (name, expected) in [
        ("array", json!([x, y, z])),
        ("object", json!([x, y, z])),
        ("absent", json!([y, z])),
    ] {
        let ran = receptacle(&scratch, &["append", "a", name, "--refs", "y,z"]);

        assert_eq!(missing(&ran), json!([]), "{name}");
        assert_eq!(field(&scratch, "a", name), expected, "{name}");
    }
}

#[test]
fn a_reference_already_there_changes_nothing() {
    let entity = json!({
        "rec_id": "a", "array": [{"rec_id": "a"}], "object": {"rec_id": "a"}
    });
    let scratch = stored(entity.clone());

    for name in ["array", "object"] {
        let ran = receptacle(&scratch, &["append", "a", name, "--refs", "a,a"]);

        assert_eq!(ran.json()["counts"], counts(0, 1, 0), "{name}");
        assert_eq!(field(&scratch, "a", name), entity[name], "{name}");
    }
}

#[test]
fn a_reference_nested_in_an_element_is_not_the_element() {
    let nested = json!({"source": {"rec_id": "x"}, "page": 4});
    let scratch = stored(json!({"rec_id": "a", "basis": [nested]}));

    receptacle(&scratch, &["append", "a", "basis", "--refs", "x"]);

    assert_eq!(
        field(&scratch, "a", "basis"),
        json!([nested, {"rec_id": "x"}])
    );
}

#[test]
fn the_reply_is_declares_receipt() {
    let entity = json!({"rec_id": "a", "about": [{"rec_id": "a"}]});
    let scratch = stored(entity.clone());

    let full = receptacle(&scratch, &["append", "a", "about", "--refs", "typo,a,typo"]);
    assert_eq!(
        full.json(),
        json!({
            "counts": counts(0, 0, 1), "generated": [], "missing": ["typo"],
            "previous": [entity]
        })
    );

    let compact = receptacle(&scratch, &["append", "a", "body", "text", "-c"]);
    assert_eq!(
        compact.json(),
        json!({"counts": counts(0, 0, 1), "generated": [], "missing": []})
    );
}

#[test]
fn what_cannot_be_appended_is_refused_and_writes_nothing() {
    let scratch = stored(json!({
        "rec_id": "a", "body": "text", "score": 1, "nothing": null,
        "embedded": {"page": 4}, "about": [{"rec_id": "a"}]
    }));

    for name in ["score", "nothing", "embedded", "about"] {
        assert_refused(
            &scratch,
            &["append", "a", name, "more"],
            &format!("field {name} of a does not hold text"),
        );
    }
    for name in ["score", "nothing", "embedded", "body"] {
        assert_refused(
            &scratch,
            &["append", "a", name, "--refs", "a"],
            &format!("field {name} of a does not hold references"),
        );
    }

    assert_refused(&scratch, &["append", "b", "body", "x"], "no entity b");
    assert_refused(&scratch, &["append", "a", "rec_id", "x"], "identity");
    assert_refused(&scratch, &["append", "a", "new", "DROP"], "DROP");
    assert_refused(
        &scratch,
        &["append", "a", "body", "\n"],
        "nothing to append",
    );
    assert_refused(&scratch, &["append", "a", "about", "--refs", "a,"], "a,");
    assert_refused(&scratch, &["append", "a", "about", "--refs", ""], "--refs");
    assert_refused(
        &scratch,
        &["append", "a", "about", "text", "--refs", "a"],
        "cannot be used with",
    );
}

#[test]
fn an_absent_store_is_not_created() {
    let scratch = Scratch::new();

    let ran = receptacle(&scratch, &["append", "a", "body", "text"]);

    assert_eq!(ran.code, 1, "{}", ran.stderr);
    assert!(!scratch.has_store());
}

#[test]
fn simultaneous_appends_all_land() {
    let scratch = stored(json!({"rec_id": "a", "body": "log"}));
    let texts: Vec<String> = (0..8).map(|index| format!("entry {index}")).collect();

    let children: Vec<_> = texts
        .iter()
        .map(|text| {
            scratch
                .command(scratch.path())
                .args(["append", "a", "body", text])
                .stdin(Stdio::null())
                .spawn()
                .expect("the binary starts")
        })
        .collect();
    for child in children {
        let output = child.wait_with_output().expect("the binary exits");
        assert!(output.status.success(), "{output:?}");
    }

    let body = field(&scratch, "a", "body");
    let mut landed: Vec<&str> = body.as_str().expect("text").split("\n\n").skip(1).collect();
    landed.sort_unstable();
    assert_eq!(landed, texts);
}
