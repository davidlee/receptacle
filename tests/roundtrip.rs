//! The seam neither half of the crate tests alone (§11.2, DEC-001, DEC-003).
//!
//! `normalize → write set → commit → reload`: the declaration core produces a
//! write set, the store shell translates it into files and a fresh index, and only
//! a round trip proves the entities survive that translation. Every declaration
//! here goes through the library's real path — `cli::parse` and then
//! `Request::run` — rather than a hand-built write set, and every reload is a
//! *fresh* [`Store::load`], which validates the index, the mapped files and the
//! agreement between each file's `rec_id` and its index key. A `load()` that
//! succeeds is part of the proof.
//!
//! The file is deliberately small: this layer exists to catch a write-set
//! translation that loses a field, a generated id or a removal, not to re-test the
//! declaration algebra.

use std::collections::BTreeMap;

use serde_json::{Value, json};

use receptacle::declare::Entities;
use receptacle::id::Id;
use receptacle::store::Snapshot;

mod common;
use common::{Scratch, clock_at, counts, hand_built, run_request};

impl Scratch {
    /// The store as a *later* process would find it: read and validated from
    /// disk, sharing nothing with the command that wrote it.
    fn reload(&self) -> Snapshot {
        self.store()
            .load()
            .expect("the store reloads and validates")
    }
}

/// The instant a request runs at unless the test names another, and the two
/// that follow it, with the text each is recorded as.
const NOON: (u64, &str) = (1_798_545_600, "2026-12-29T12:00:00Z");
const LATER: (u64, &str) = (1_798_545_601, "2026-12-29T12:00:01Z");
const EARLIER: (u64, &str) = (1_798_545_599, "2026-12-29T11:59:59Z");
const LAST: (u64, &str) = (1_798_545_602, "2026-12-29T12:00:02Z");

/// Runs one request at `instant`, returning the bytes the shell would write.
fn run_at(scratch: &Scratch, (seconds, _): (u64, &str), arguments: &[&str]) -> String {
    run_request(&scratch.store(), &clock_at(seconds), arguments)
}

/// The same at [`NOON`], with the response parsed back from the bytes a caller
/// would see.
fn run_json(scratch: &Scratch, arguments: &[&str]) -> Value {
    run_json_at(scratch, NOON, arguments)
}

fn run_json_at(scratch: &Scratch, instant: (u64, &str), arguments: &[&str]) -> Value {
    let stdout = run_at(scratch, instant, arguments);

    serde_json::from_str(&stdout)
        .unwrap_or_else(|error| panic!("{arguments:?} writes one JSON value ({error}): {stdout:?}"))
}

// ── VT-1: the round-trip seam ────────────────────────────────────────────────

#[test]
fn roundtrip_reload_keeps_a_generated_id_and_every_declared_field() {
    let scratch = Scratch::new();

    // One entity with an explicit id, one without: the second is the case unit
    // tests can only reach with a scripted id source, and here the real one
    // runs.
    let response = run_json(
        &scratch,
        &[
            "declare",
            r#"[{"rec_id":"alpha","title":"Alpha","body":"First."},{"title":"Generated","kind":"note"}]"#,
        ],
    );

    let generated = response["generated"][0]
        .as_str()
        .expect("the id-less entity was given an id")
        .to_owned();
    assert_ne!(generated, "alpha");
    assert_eq!(
        response,
        json!({
            "counts": counts(2, 0, 0),
            "generated": [generated],
            "missing": [],
            "previous": [],
        }),
        "only the id receptacle made up is reported back"
    );

    let snapshot = scratch.reload();
    let entities = snapshot.entities();

    assert_eq!(entities.len(), 2, "{entities:?}");
    assert_eq!(
        entities.get("alpha"),
        Some(&json!({
            "rec_id":"alpha","title":"Alpha","body":"First.",
            "rec_created":NOON.1,"rec_updated":NOON.1,
        }))
    );
    assert_eq!(
        entities.get(generated.as_str()),
        Some(&json!({
            "rec_id":generated,"title":"Generated","kind":"note",
            "rec_created":NOON.1,"rec_updated":NOON.1,
        })),
        "the generated id is stored under itself, with the field set it was declared with"
    );
}

#[test]
fn roundtrip_reload_of_a_patch_and_a_drop_then_a_re_add() {
    let scratch = Scratch::new();

    run_json(
        &scratch,
        &[
            "declare",
            r#"{"rec_id":"alpha","title":"Alpha","body":"First.","tags":["one"]}"#,
        ],
    );

    // Patch one field and DROP another in the same declaration.
    let patched = run_json_at(
        &scratch,
        LATER,
        &[
            "declare",
            r#"{"rec_id":"alpha","body":"Revised.","tags":"DROP"}"#,
        ],
    );
    assert_eq!(patched["counts"], counts(0, 0, 1));
    assert_eq!(
        patched["previous"],
        json!([{"rec_id":"alpha","title":"Alpha","body":"First.","tags":["one"]}]),
        "previous is the whole pre-batch entity"
    );

    let after_drop = scratch.reload();
    assert_eq!(
        after_drop.entities().get("alpha"),
        Some(&json!({
            "rec_id":"alpha","title":"Alpha","body":"Revised.",
            "rec_created":NOON.1,"rec_updated":LATER.1,
        })),
        "the dropped field is gone, the fields not supplied are intact"
    );

    // A third declaration re-adds the dropped field: DROP removed the field, not
    // the id's ability to hold it again.
    let restored = run_json_at(
        &scratch,
        LAST,
        &["declare", r#"{"rec_id":"alpha","tags":["two","three"]}"#],
    );
    assert_eq!(restored["counts"], counts(0, 0, 1));

    let after_re_add = scratch.reload();
    assert_eq!(
        after_re_add.entities().get("alpha"),
        Some(&json!({
            "rec_id":"alpha","title":"Alpha","body":"Revised.","tags":["two","three"],
            "rec_created":NOON.1,"rec_updated":LAST.1,
        }))
    );
}

#[test]
fn roundtrip_reload_of_a_delete_leaves_the_incoming_reference_untouched() {
    let scratch = Scratch::new();

    // A nested declaration is hoisted into an entity of its own, and its
    // appearance becomes an id-only reference (the entity conventions).
    run_json(
        &scratch,
        &[
            "declare",
            r#"[{"rec_id":"source","body":"A","points_at":{"rec_id":"target","body":"B"}}]"#,
        ],
    );

    let reference = json!({
        "rec_id":"source","body":"A","points_at":{"rec_id":"target"},
        "rec_created":NOON.1,"rec_updated":NOON.1,
    });
    assert_eq!(
        scratch.reload().entities().get("source"),
        Some(&reference),
        "the nested declaration was replaced by an id-only reference"
    );

    let deleted = run_json(&scratch, &["delete", "target"]);
    assert_eq!(deleted, json!({"deleted":["target"],"missing":[]}));

    let after_delete = scratch.reload();
    assert_eq!(after_delete.entities().get("target"), None);
    assert_eq!(
        after_delete.entities().get("source"),
        Some(&reference),
        "the delete does not cascade: the incoming reference survives verbatim"
    );
    assert_eq!(after_delete.entities().len(), 1);
}

#[test]
fn roundtrip_reload_matches_what_the_responses_described() {
    let scratch = Scratch::new();

    run_json(
        &scratch,
        &[
            "declare",
            r#"{"rec_id":"kept","title":"Kept","body":"Untouched."}"#,
        ],
    );
    run_json(
        &scratch,
        &["declare", r#"{"rec_id":"gone","title":"Gone"}"#],
    );

    // One batch that creates, amends and merely references: the third object is
    // an id-only reference, so it is not counted.
    let batch = run_json_at(
        &scratch,
        LATER,
        &[
            "declare",
            r#"[{"rec_id":"fresh","title":"Fresh"},{"rec_id":"kept","body":"Amended."},{"rec_id":"gone"}]"#,
        ],
    );
    assert_eq!(batch["counts"], counts(1, 0, 1));

    let snapshot = scratch.reload();
    let expected: Entities = BTreeMap::from([
        (
            Id::new("fresh"),
            json!({
                "rec_id":"fresh","title":"Fresh",
                "rec_created":LATER.1,"rec_updated":LATER.1,
            }),
        ),
        (
            Id::new("kept"),
            json!({
                "rec_id":"kept","title":"Kept","body":"Amended.",
                "rec_created":NOON.1,"rec_updated":LATER.1,
            }),
        ),
        (
            Id::new("gone"),
            json!({
                "rec_id":"gone","title":"Gone",
                "rec_created":NOON.1,"rec_updated":NOON.1,
            }),
        ),
    ]);

    assert_eq!(
        snapshot.entities(),
        &expected,
        "no silent extra or missing entity: the store is exactly the batch's result"
    );

    // `load()` refused any id/file disagreement on the way here; naming the
    // mapping makes the check the reload passed visible rather than implied.
    assert_eq!(snapshot.index().len(), snapshot.entities().len());
    for (id, basename) in snapshot.index().entries() {
        assert_eq!(
            snapshot.entities()[id]["rec_id"],
            json!(id.as_str()),
            "{basename} holds another id"
        );
    }
}

// ── Recorded times (DEC-053, DEC-057) ────────────────────────────────────────

/// A time older than any instant a request here runs at.
const LONG_AGO: &str = "2026-01-01T00:00:00Z";

/// The stored entity `id`, whole, as a later process finds it.
fn stored(scratch: &Scratch, id: &str) -> Value {
    scratch.reload().entities()[id].clone()
}

#[test]
fn each_writer_records_ties_and_rollback() {
    // Each writer's three edits, taking the body through these values.
    let writers: [([&str; 4], [&[&str]; 3]); 3] = [
        (
            ["0", "1", "2", "3"],
            [
                &["declare", r#"{"rec_id":"a","body":"1"}"#],
                &["declare", r#"{"rec_id":"a","body":"2"}"#],
                &["declare", r#"{"rec_id":"a","body":"3"}"#],
            ],
        ),
        (
            ["0", "0\n\n1", "0\n\n1\n\n2", "0\n\n1\n\n2\n\n3"],
            [
                &["append", "a", "body", "1"],
                &["append", "a", "body", "2"],
                &["append", "a", "body", "3"],
            ],
        ),
        (
            ["0", "1", "2", "3"],
            [
                &["replace", "a", "body", r#"{"old":"0","new":"1"}"#],
                &["replace", "a", "body", r#"{"old":"1","new":"2"}"#],
                &["replace", "a", "body", r#"{"old":"2","new":"3"}"#],
            ],
        ),
    ];

    for (bodies, edits) in writers {
        let scratch = hand_built(json!([{
            "rec_id":"a","body":bodies[0],"rec_created":LONG_AGO,"rec_updated":LONG_AGO,
        }]));

        for (step, instant) in [NOON, NOON, EARLIER].into_iter().enumerate() {
            let receipt = run_json_at(&scratch, instant, edits[step]);

            assert_eq!(
                receipt,
                json!({
                    "counts": counts(0, 0, 1),
                    "generated": [],
                    "missing": [],
                    "previous": [{"rec_id":"a","body":bodies[step]}],
                }),
                "{:?}",
                edits[step]
            );
            assert_eq!(
                stored(&scratch, "a"),
                json!({
                    "rec_id":"a","body":bodies[step + 1],
                    "rec_created":LONG_AGO,"rec_updated":instant.1,
                }),
                "{:?}",
                edits[step]
            );
        }
    }
}

#[test]
fn a_mixed_batch_shares_one_time() {
    let scratch = hand_built(json!([
        {"rec_id":"edited","body":"old","rec_created":LONG_AGO,"rec_updated":LONG_AGO},
        {"rec_id":"repeated","body":"same","rec_created":LONG_AGO,"rec_updated":LONG_AGO},
    ]));
    // `hand_built` names files by position.
    let repeated = scratch.tree()["1.json"].clone();

    let receipt = run_json(
        &scratch,
        &[
            "declare",
            r#"[{"rec_id":"edited","body":"new"},{"rec_id":"repeated","body":"same"},{"rec_id":"created","body":"fresh"}]"#,
        ],
    );

    assert_eq!(receipt["counts"], counts(1, 1, 1));
    assert_eq!(
        stored(&scratch, "edited"),
        json!({"rec_id":"edited","body":"new","rec_created":LONG_AGO,"rec_updated":NOON.1})
    );
    assert_eq!(
        stored(&scratch, "created"),
        json!({"rec_id":"created","body":"fresh","rec_created":NOON.1,"rec_updated":NOON.1})
    );
    assert_eq!(scratch.tree()["1.json"], repeated);
}

#[test]
fn a_restored_receipt_keeps_its_creation_time() {
    let scratch = Scratch::new();
    run_json(&scratch, &["declare", r#"{"rec_id":"a","body":"first"}"#]);
    let edited = run_json_at(
        &scratch,
        LATER,
        &["declare", r#"{"rec_id":"a","body":"second"}"#],
    );
    let previous = edited["previous"][0].to_string();

    run_json_at(&scratch, LAST, &["declare", &previous]);

    assert_eq!(
        stored(&scratch, "a"),
        json!({"rec_id":"a","body":"first","rec_created":NOON.1,"rec_updated":LAST.1})
    );
}

#[test]
fn reapplying_a_declaration_later_leaves_every_file_as_it_was() {
    let declaration = ["declare", r#"{"rec_id":"a","body":"b"}"#];
    let stamped = Scratch::new();
    run_json(&stamped, &declaration);
    let without_times = hand_built(json!([{"rec_id":"a","body":"b"}]));

    for scratch in [stamped, without_times] {
        let before = scratch.tree();

        let receipt = run_json_at(&scratch, LATER, &declaration);

        assert_eq!(receipt["counts"], counts(0, 1, 0));
        assert_eq!(scratch.tree(), before);
    }
}

#[test]
fn an_id_declared_again_after_deletion_starts_a_new_pair() {
    let scratch = Scratch::new();
    let declaration = ["declare", r#"{"rec_id":"a","body":"b"}"#];
    run_json(&scratch, &declaration);
    run_json_at(&scratch, LATER, &["delete", "a"]);

    run_json_at(&scratch, LAST, &declaration);

    assert_eq!(
        stored(&scratch, "a"),
        json!({"rec_id":"a","body":"b","rec_created":LAST.1,"rec_updated":LAST.1})
    );
}

// ── numbers survive storage (RV-040 F-1) ─────────────────────────────────────

/// Floats that need all 17 significant digits, and the ends of the range: the
/// values an approximate parser moves to a neighbour.
const HARD_FLOATS: [f64; 7] = [
    6.322718212380518e-10,
    110.64344537514893,
    0.1 + 0.2,
    -2.2250738585072014e-308,
    5e-324,
    f64::MAX,
    f64::MIN,
];

#[test]
fn roundtrip_a_float_is_stored_as_declared_and_an_edit_elsewhere_leaves_it_alone() {
    let scratch = Scratch::new();
    let declaration = json!({"rec_id":"m","values":HARD_FLOATS,"title":"0"}).to_string();
    // Compared as `f64`s: the literals above never pass through the JSON parser.
    let stored = || -> Vec<f64> {
        let snapshot = scratch.reload();
        snapshot.entities()["m"]["values"]
            .as_array()
            .expect("the declared array")
            .iter()
            .map(|value| value.as_f64().expect("a float"))
            .collect()
    };

    run_json(&scratch, &["declare", &declaration]);
    assert_eq!(stored(), HARD_FLOATS);

    // Every write re-parses the whole entity, so an inexact parser drifts.
    for title in ["1", "2", "3"] {
        let edit = json!({"rec_id":"m","title":title}).to_string();
        run_json(&scratch, &["declare", &edit]);
    }
    assert_eq!(stored(), HARD_FLOATS);

    let again = json!({"rec_id":"m","values":HARD_FLOATS}).to_string();
    assert_eq!(
        run_json(&scratch, &["declare", &again])["counts"],
        counts(0, 1, 0),
        "the same numbers are no change"
    );
}
