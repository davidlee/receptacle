//! IMP-025: the compact reads. `-f tsv` lists one entity per line, and
//! `get ID --field NAME` prints one field alone (DEC-049).

use serde_json::json;

mod common;
use common::{Ran, assert_refused, receptacle, stored};

fn assert_prints(ran: &Ran, expected: &str) {
    assert_eq!(ran.code, 0, "{}", ran.stderr);
    assert_eq!(ran.stderr, "");
    assert_eq!(ran.stdout, expected);
}

#[test]
fn a_listing_is_one_line_per_entity_in_the_order_select_names() {
    let scratch = stored(json!([
        {"rec_id": "a", "title": "A", "status": "open", "links": [{"rec_id": "b"}, {"rec_id": "gone"}]},
        {"rec_id": "b", "title": "B"},
    ]));
    let expected = "a\topen\tA\tb,gone\nb\t\tB\t\n";

    assert_prints(
        &receptacle(
            &scratch,
            &["r", "-f", "tsv", "--select", "status,title,links"],
        ),
        expected,
    );
    assert_prints(
        &receptacle(
            &scratch,
            &[
                "render",
                r#"{"select":["status","title","links"]}"#,
                "--format",
                "tsv",
            ],
        ),
        expected,
    );
}

#[test]
fn a_listing_without_select_is_identity_and_title() {
    let scratch =
        stored(json!([{"rec_id": "a", "title": "A", "body": "long"}, {"rec_id": "b", "n": 1}]));

    assert_prints(&receptacle(&scratch, &["r", "-f", "tsv"]), "a\tA\nb\t\n");
}

#[test]
fn identity_is_always_the_first_column_and_never_repeated() {
    let scratch = stored(json!({"rec_id": "a", "title": "A"}));

    assert_prints(&receptacle(&scratch, &["r", "-f", "tsv", "--ids"]), "a\n");
    assert_prints(
        &receptacle(&scratch, &["r", "-f", "tsv", "--select", "title,rec_id"]),
        "a\tA\n",
    );
}

#[test]
fn separators_inside_a_value_are_escaped_reversibly() {
    let scratch = stored(json!({"rec_id": "a", "title": "tab\there\r\nliteral \\t"}));

    assert_prints(
        &receptacle(&scratch, &["r", "-f", "tsv"]),
        "a\ttab\\there\\r\\nliteral \\\\t\n",
    );
}

#[test]
fn an_incomplete_listing_opens_with_the_notice_markdown_prints() {
    let scratch =
        stored(json!([{"rec_id": "a", "to": {"rec_id": "gone"}}, {"rec_id": "b", "n": 1}]));

    assert_prints(
        &receptacle(
            &scratch,
            &[
                "r", "a", "b", "nope", "--follow", "to", "--limit", "1", "--ids", "-f", "tsv",
            ],
        ),
        "> truncated: result_limit; additional entities omitted\n\
         > missing: `nope`\n\
         > dangling: `a`.`to` -> `gone`\n\
         a\n",
    );
}

/// A program skips the lines that start with `>`, so a row never starts with one, and
/// nothing in the notice starts a line of its own.
#[test]
fn only_the_notice_starts_a_line_with_a_quote_mark() {
    let scratch = stored(json!([
        {"rec_id": "> truncated: x", "title": "> kept"},
        {"rec_id": "a", "title": "A", "to": {"rec_id": "gone\nq-fake\tInjected"}},
    ]));

    assert_prints(
        &receptacle(&scratch, &["r", "--follow", "to", "-f", "tsv"]),
        "> dangling: `a`.`to` -> `gone\\nq-fake\tInjected`\n\
         \\> truncated: x\t> kept\n\
         a\tA\n",
    );
}

#[test]
fn an_empty_listing_prints_nothing() {
    let scratch = stored(json!({"rec_id": "a", "n": 1}));

    assert_prints(
        &receptacle(&scratch, &["r", "status=open", "-f", "tsv"]),
        "",
    );
}

#[test]
fn markdown_display_flags_are_refused_beside_tsv_by_name() {
    let scratch = stored(json!({"rec_id": "a", "n": 1}));

    for (arguments, named) in [
        (&["-t", "name"][..], "--heading-field"),
        (&["-l", "3"], "--heading-level"),
        (&["-i"], "--show-ids"),
        (&["-s"], "--show-fields"),
    ] {
        let line: Vec<&str> = ["r", "-f", "tsv"]
            .into_iter()
            .chain(arguments.iter().copied())
            .collect();

        assert_refused(&scratch, &line, named);
    }
}

#[test]
fn one_field_prints_its_text_alone_with_one_newline_added() {
    for text in ["one\n\ntwo", "ends in a newline\n", "tab\t and \\ stay", ""] {
        let scratch = stored(json!({"rec_id": "a", "body": text}));

        assert_prints(
            &receptacle(&scratch, &["get", "a", "--field", "body"]),
            &format!("{text}\n"),
        );
    }
}

#[test]
fn one_field_prints_references_as_ids_and_other_values_as_json() {
    let scratch = stored(json!({
        "rec_id": "a",
        "one": {"rec_id": "b"},
        "many": [{"rec_id": "b"}, {"rec_id": "c"}],
        "mixed": [{"rec_id": "b"}, "text"],
        "none": [],
        "tags": ["x", "y"],
        "nothing": null,
    }));

    for (field, expected) in [
        ("one", "b\n"),
        ("many", "b,c\n"),
        ("mixed", "[{\"rec_id\":\"b\"},\"text\"]\n"),
        ("none", "[]\n"),
        ("tags", "[\"x\",\"y\"]\n"),
        ("nothing", "null\n"),
    ] {
        assert_prints(
            &receptacle(&scratch, &["get", "a", "--field", field]),
            expected,
        );
    }
}

#[test]
fn one_field_refuses_what_its_output_could_not_report() {
    let scratch = stored(json!([{"rec_id": "a", "title": "A"}, {"rec_id": "b", "n": 1}]));

    assert_refused(
        &scratch,
        &["get", "nope", "--field", "title"],
        "no entity nope",
    );
    assert_refused(
        &scratch,
        &["get", "b", "--field", "title"],
        "b has no field title",
    );
    assert_refused(
        &scratch,
        &["get", "a", "b", "--field", "title"],
        "--field prints one field of one entity",
    );
}

#[test]
fn show_fields_prints_references_as_ids() {
    let scratch = stored(json!({
        "rec_id": "a",
        "links": [{"rec_id": "b"}, {"rec_id": "c"}],
        "part-of": {"rec_id": "b"},
    }));

    assert_prints(
        &receptacle(&scratch, &["r", "a", "-s"]),
        "- **links:** b,c\n- **part\\-of:** b\n",
    );
}
