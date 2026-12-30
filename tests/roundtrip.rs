//! The seam neither half of the crate tests alone (§11.2, DEC-001, DEC-003).
//!
//! `normalize → write set → commit → reload`: the declaration core produces a
//! write set, the store shell translates it into files and a fresh index, and only
//! a round trip proves the entities survive that translation. Every declaration
//! here goes through the library's real path — [`cli::parse`] and then
//! [`Request::run`] — rather than a hand-built write set, and every reload is a
//! *fresh* [`Store::load`], which validates the index, the mapped files and the
//! agreement between each file's `rec_id` and its index key. A `load()` that
//! succeeds is part of the proof.
//!
//! The file is deliberately small: this layer exists to catch a write-set
//! translation that loses a field, a generated id or a removal, not to re-test the
//! declaration algebra.

use std::collections::BTreeMap;
use std::ffi::OsString;

use serde_json::{Value, json};

use receptacle::cli::{self, Invocation};
use receptacle::declare::Entities;
use receptacle::id::Id;
use receptacle::store::Snapshot;

mod common;
use common::{Scratch, counts};

impl Scratch {
    /// The store as a *later* process would find it: read and validated from
    /// disk, sharing nothing with the command that wrote it.
    fn reload(&self) -> Snapshot {
        self.store()
            .load()
            .expect("the store reloads and validates")
    }
}

/// Runs one request exactly as the binary does: DEC-004's step 1 through
/// [`cli::parse`], and steps 2–11 through [`Request::run`], returning the bytes
/// the shell would write.
fn run(scratch: &Scratch, arguments: &[&str]) -> String {
    let arguments: Vec<OsString> = arguments.iter().map(OsString::from).collect();
    let mut stdin: &[u8] = b"";

    let invocation = cli::parse(&arguments, false, &mut stdin)
        .unwrap_or_else(|error| panic!("{arguments:?} is a valid request: {error}"))
        .invocation;

    match invocation {
        Invocation::Request(request) => request
            .run(&scratch.store())
            .unwrap_or_else(|error| panic!("{arguments:?} runs: {error}")),
        _ => panic!("{arguments:?} is a request, not a bare answer"),
    }
}

/// The same, with the response parsed back from the bytes a caller would see.
fn run_json(scratch: &Scratch, arguments: &[&str]) -> Value {
    let stdout = run(scratch, arguments);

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
        Some(&json!({"rec_id":"alpha","title":"Alpha","body":"First."}))
    );
    assert_eq!(
        entities.get(generated.as_str()),
        Some(&json!({"rec_id":generated,"title":"Generated","kind":"note"})),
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
    let patched = run_json(
        &scratch,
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
        Some(&json!({"rec_id":"alpha","title":"Alpha","body":"Revised."})),
        "the dropped field is gone, the fields not supplied are intact"
    );

    // A third declaration re-adds the dropped field: DROP removed the field, not
    // the id's ability to hold it again.
    let restored = run_json(
        &scratch,
        &["declare", r#"{"rec_id":"alpha","tags":["two","three"]}"#],
    );
    assert_eq!(restored["counts"], counts(0, 0, 1));

    let after_re_add = scratch.reload();
    assert_eq!(
        after_re_add.entities().get("alpha"),
        Some(&json!({"rec_id":"alpha","title":"Alpha","body":"Revised.","tags":["two","three"]}))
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

    let reference = json!({"rec_id":"source","body":"A","points_at":{"rec_id":"target"}});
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
    let batch = run_json(
        &scratch,
        &[
            "declare",
            r#"[{"rec_id":"fresh","title":"Fresh"},{"rec_id":"kept","body":"Amended."},{"rec_id":"gone"}]"#,
        ],
    );
    assert_eq!(batch["counts"], counts(1, 0, 1));

    let snapshot = scratch.reload();
    let expected: Entities = BTreeMap::from([
        (Id::new("fresh"), json!({"rec_id":"fresh","title":"Fresh"})),
        (
            Id::new("kept"),
            json!({"rec_id":"kept","title":"Kept","body":"Amended."}),
        ),
        (Id::new("gone"), json!({"rec_id":"gone","title":"Gone"})),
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
