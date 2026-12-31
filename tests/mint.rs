//! ISS-003: `receptacle mint`, which hands out ids and stores nothing (DEC-061).

use std::collections::BTreeSet;
use std::fs;

use serde_json::json;

mod common;
use common::{Ran, Scratch, counts, receptacle, stored};

/// The ids in a successful reply, which holds nothing else.
fn minted(ran: &Ran) -> Vec<String> {
    ran.assert_one_json_line("mint");
    let reply = ran.json();
    let ids: Vec<String> =
        serde_json::from_value(reply["generated"].clone()).expect("an array of strings");
    assert_eq!(reply, json!({ "generated": ids }));

    ids
}

/// The ids `mint` prints with `arguments`, in a directory that must stay empty.
fn mint(arguments: &[&str]) -> Vec<String> {
    let scratch = Scratch::new();
    let ids = minted(&receptacle(&scratch, &[&["mint"], arguments].concat()));
    assert_eq!(
        common::listing(scratch.path()),
        [""; 0],
        "nothing is created"
    );

    ids
}

#[test]
fn mint_prints_one_id_by_default() {
    assert_eq!(mint(&[]).len(), 1);
}

#[test]
fn mint_prints_as_many_different_ids_as_asked_up_to_1000() {
    for count in [1, 3, 1000] {
        let ids = mint(&[&count.to_string()]);

        assert_eq!(ids.len(), count);
        assert_eq!(ids.iter().collect::<BTreeSet<_>>().len(), count, "{ids:?}");
    }
}

#[test]
fn a_minted_id_has_the_shape_declare_generates() {
    let declared = receptacle(&Scratch::new(), &["declare", r#"{"title":"t"}"#]).json();
    let generated = declared["generated"][0].as_str().expect("an id").to_owned();

    for id in mint(&["50"]).into_iter().chain([generated]) {
        assert_eq!(id.len(), 8, "{id}");
        assert!(
            id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'),
            "{id}"
        );
    }
}

#[test]
fn a_count_that_is_not_a_whole_number_from_1_to_1000_is_refused() {
    for count in [
        "0",
        "1001",
        "99999999999999999999",
        "-1",
        "1.5",
        "3x",
        "three",
        "",
    ] {
        let scratch = Scratch::new();
        let ran = receptacle(&scratch, &["mint", count]);

        assert_eq!(ran.code, 2, "{count:?}: {}", ran.stderr);
        assert_eq!(ran.stdout, "", "{count:?}");
        assert!(ran.stderr.contains("[COUNT]"), "{count:?}: {}", ran.stderr);
        assert!(!scratch.has_store(), "{count:?}");
    }
}

#[test]
fn mint_does_not_read_a_store_that_is_there() {
    let scratch = stored(json!({"rec_id": "a"}));
    for name in scratch.store_entries() {
        fs::write(scratch.store_dir().join(name), "not a store").expect("a damaged entry");
    }
    let before = scratch.tree();
    assert_eq!(receptacle(&scratch, &["get", "a"]).code, 1);

    assert_eq!(minted(&receptacle(&scratch, &["mint", "2"])).len(), 2);
    assert_eq!(scratch.tree(), before);
}

#[test]
fn a_cycle_over_minted_ids_is_one_declaration() {
    let ids = mint(&["3"]);
    let [a, b, c] = ids.as_slice() else {
        panic!("three ids: {ids:?}");
    };
    let scratch = stored(json!({"rec_id": "earlier"}));

    let declared = receptacle(
        &scratch,
        &[
            "declare",
            &json!([
                {"rec_id": a, "next": {"rec_id": b}},
                {"rec_id": b, "next": {"rec_id": c}},
                {"rec_id": c, "next": {"rec_id": a}},
            ])
            .to_string(),
        ],
    )
    .json();

    assert_eq!(
        declared,
        json!({"counts": counts(3, 0, 0), "generated": [], "missing": [], "previous": []})
    );
    let walk = receptacle(
        &scratch,
        &[
            "q",
            &format!("--from={a}"),
            "--follow",
            "next",
            "--depth",
            "3",
        ],
    )
    .json();
    assert_eq!(walk["traversal"]["edges"].as_array().map(Vec::len), Some(3));
}
