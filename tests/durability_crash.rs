#![cfg(feature = "fault-injection")]

//! The journal's interruption evidence (§4.3–§4.5, DEC-003).
//!
//! Every interruption here is at a named boundary from
//! [`receptacle::store::boundary::Boundary`], armed through the fault seam: an injected
//! failure for a step that returns an error, and a real abort — a child process
//! of this test binary — for a step that stops the process. The parent then
//! inspects what the crash left behind and requires the next command to converge
//! on the whole batch or on the pre-commit state, never on a mixture.
//!
//! **Code-path ordering is asserted by injection; power-loss durability is
//! assumed, not measured.** Injection proves this code issues those calls in that
//! order and reacts as the design says when they fail; it cannot prove that the
//! kernel or the disk honours them, and nothing here claims it does.

use std::collections::BTreeMap;
use std::fs;
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::{Command as Process, ExitStatus};

use serde_json::{Value, json};

use receptacle::declare::WriteSet;
use receptacle::error::Error;
use receptacle::id::Id;
use receptacle::store::boundary::Boundary;
use receptacle::store::fault;
use receptacle::store::journal::{
    COMMIT_STATE, DONE_STATE, MANIFEST_FORMAT_VERSION, PREPARE_STATE,
};
use receptacle::store::{
    Command, Computed, INDEX_BASENAME, LOCK_BASENAME, MANIFEST_BASENAME, STORE_DIRECTORY, Snapshot,
    Store,
};

mod common;
use common::{Scratch, clock_at, entity, entity_bytes, index_bytes, receptacle, run_request};

/// The signal a real abort ends a process with.
const SIGABRT: i32 = 6;

/// The environment variable that names the scenario the child runs.
const CHILD_SCENARIO: &str = "RECEPTACLE_TEST_SCENARIO";

/// The environment variable that carries the store path to the child.
const CHILD_STORE: &str = "RECEPTACLE_TEST_STORE";

/// The pre-commit store's two entity files: `alpha` and `beta`.
const ALPHA_FILE: &str = "Ab3.json";
const BETA_FILE: &str = "Zq7.json";

/// The uid the hand-built staging fixtures use for the entity the batch adds.
const STAGED_UID: &str = "Fresh.json";

/// The format version the last older builds wrote. The version-refusal fixtures name
/// it literally, so the version they claim an old document declared cannot
/// follow the constant under test.
const OLD_FORMAT_VERSION: u64 = 2;

/// The batch every interruption test drives: update `alpha`, add `gamma`, delete
/// `beta` — one put on a mapped file, one on a fresh uid, one removal.
fn the_batch() -> WriteSet {
    WriteSet {
        put: vec![entity("alpha", "changed"), entity("gamma", "new")],
        remove: vec![Id::new("beta")],
    }
}

/// This file's seeded fixture; the scratch is `tests/common`'s.
impl Scratch {
    /// A store with two indexed entities, published and valid.
    fn seeded() -> Self {
        let scratch = Self::new();
        seed(scratch.path());

        scratch
    }
}

fn seed(root: &Path) {
    let directory = root.join(STORE_DIRECTORY);
    fs::create_dir_all(&directory).expect("the store directory");
    fs::write(directory.join(LOCK_BASENAME), b"").expect("the lock");
    fs::write(
        directory.join(ALPHA_FILE),
        entity_bytes(&entity("alpha", "first")),
    )
    .expect("alpha's file");
    fs::write(
        directory.join(BETA_FILE),
        entity_bytes(&entity("beta", "second")),
    )
    .expect("beta's file");
    fs::write(
        directory.join(INDEX_BASENAME),
        index_bytes(&[("alpha", ALPHA_FILE), ("beta", BETA_FILE)]),
    )
    .expect("the index");
}

/// The bytes the canonical batch stages, in the order the commit stages them.
fn staged_files() -> Vec<(&'static str, Vec<u8>)> {
    vec![
        (ALPHA_FILE, entity_bytes(&entity("alpha", "changed"))),
        (STAGED_UID, entity_bytes(&entity("gamma", "new"))),
        (
            INDEX_BASENAME,
            index_bytes(&[("alpha", ALPHA_FILE), ("gamma", STAGED_UID)]),
        ),
    ]
}

/// The manifest the canonical batch stages.
fn staged_manifest() -> Vec<u8> {
    manifest_document(MANIFEST_FORMAT_VERSION)
}

/// The canonical batch's manifest, declaring `format_version`.
///
/// Written by hand so the reader is tested against the format rather than
/// against its own writer, and parameterised by version so an old committed
/// manifest and a readable one differ in nothing else — which is what makes the
/// two recovery outcomes a comparison of versions alone.
fn manifest_document(format_version: u64) -> Vec<u8> {
    serde_json::to_vec(&json!({
        "format_version": format_version,
        "puts": [ALPHA_FILE, STAGED_UID, INDEX_BASENAME],
        "removes": [BETA_FILE],
    }))
    .expect("a manifest")
}

/// An index document an older build wrote: the seeded mapping, declaring
/// [`OLD_FORMAT_VERSION`]. Built by hand so the refusal is tested against the
/// document's declared version rather than against this build's writer.
fn old_index_document() -> Vec<u8> {
    serde_json::to_vec(&json!({
        "format_version": OLD_FORMAT_VERSION,
        "objects": {"alpha": ALPHA_FILE, "beta": BETA_FILE},
    }))
    .expect("an index document")
}

/// The `format_version` a store document declares.
fn format_version(bytes: &[u8], document: &str) -> u64 {
    let parsed: Value = serde_json::from_slice(bytes)
        .unwrap_or_else(|error| panic!("{document} does not hold JSON: {error}"));

    parsed
        .get("format_version")
        .and_then(Value::as_u64)
        .unwrap_or_else(|| panic!("{document} declares no integer format_version: {parsed}"))
}

fn write_state(scratch: &Scratch, state: &str, manifest: &[u8], files: &[(&str, Vec<u8>)]) {
    let path = scratch.store_dir().join(state);
    fs::create_dir_all(&path).expect("a journal state");
    fs::write(path.join(MANIFEST_BASENAME), manifest).expect("the manifest");

    for (name, bytes) in files {
        fs::write(path.join(name), bytes).expect("a staged file");
    }
}

fn stage_the_batch(scratch: &Scratch, state: &str) {
    write_state(scratch, state, &staged_manifest(), &staged_files());
}

/// The canonical batch decided and committed, its manifest declaring
/// `format_version`.
fn commit_the_batch_at_version(scratch: &Scratch, format_version: u64) {
    write_state(
        scratch,
        COMMIT_STATE,
        &manifest_document(format_version),
        &staged_files(),
    );
}

/// Publish the batch by hand: the state a store is in once apply has finished.
fn publish_the_batch(scratch: &Scratch) {
    for (name, bytes) in staged_files() {
        fs::write(scratch.store_dir().join(name), bytes).expect("a published file");
    }

    fs::remove_file(scratch.store_dir().join(BETA_FILE)).expect("the removal");
}

/// A command whose recomputation is the canonical batch, so the pipeline can be
/// driven without the declaration core.
struct Batch {
    write_set: WriteSet,
}

impl Batch {
    fn new() -> Self {
        Batch {
            write_set: the_batch(),
        }
    }

    fn of(write_set: WriteSet) -> Self {
        Batch { write_set }
    }
}

impl Command for Batch {
    type Value = ();

    fn creates_store(&self) -> bool {
        true
    }

    fn recompute(&mut self, _snapshot: &Snapshot) -> Result<Computed<()>, Error> {
        Ok(Computed {
            write_set: self.write_set.clone(),
            value: (),
        })
    }

    fn prepare_output(&self, (): ()) -> String {
        String::from("{}\n")
    }
}

/// The read every recovery is reached by: it holds the lock, recovers, then
/// reads, in DEC-004's order.
struct Read;

impl Command for Read {
    type Value = usize;

    fn creates_store(&self) -> bool {
        false
    }

    fn recompute(&mut self, snapshot: &Snapshot) -> Result<Computed<usize>, Error> {
        Ok(Computed {
            write_set: WriteSet::default(),
            value: snapshot.entities().len(),
        })
    }

    fn prepare_output(&self, count: usize) -> String {
        format!("{count}\n")
    }
}

fn is_child() -> bool {
    std::env::var_os(CHILD_SCENARIO).is_some()
}

/// Run the scenario the armed seam is about to abort.
///
/// This never returns on success: the child either aborts at the boundary the
/// parent armed or panics, and the parent tells those two exits apart.
fn run_child() -> ! {
    let root = PathBuf::from(std::env::var(CHILD_STORE).expect("the store path"));
    let store = Store::in_directory(&root);
    let scenario = std::env::var(CHILD_SCENARIO).expect("the scenario");

    match scenario.as_str() {
        "declare" => {
            let _ = store.run(&mut Batch::new());
        }
        "read" => {
            let _ = store.run(&mut Read);
        }
        "declare_at_a" => {
            run_request(&store, &clock_at(A.0), &["declare", STAMPED_BATCH]);
        }
        other => panic!("unknown scenario: {other}"),
    }

    panic!("the seam did not abort at the armed boundary");
}

/// Spawn this test binary as a child that runs `scenario` against `root` with the
/// seam armed to abort at `boundary`, and require the abort.
fn abort_at(test: &str, boundary: Boundary, root: &Path, scenario: &str) {
    let status: ExitStatus = Process::new(std::env::current_exe().expect("the test binary"))
        .args(["--exact", test, "--nocapture"])
        .env(fault::ABORT_VARIABLE, boundary.as_str())
        .env(CHILD_STORE, root)
        .env(CHILD_SCENARIO, scenario)
        .status()
        .expect("the child test binary runs");

    assert_eq!(
        status.code(),
        None,
        "{test}: the child was not killed by a signal"
    );
    assert_eq!(
        status.signal(),
        Some(SIGABRT),
        "{test}: the child did not abort at {}",
        boundary.as_str()
    );
}

/// Run one command against the store, which recovers whatever the crash left.
fn recover(scratch: &Scratch) {
    scratch
        .store()
        .run(&mut Read)
        .expect("the next command recovers the store");
}

/// The basename the index maps `id` to.
fn filed(scratch: &Scratch, id: &str) -> String {
    scratch
        .store()
        .load()
        .expect("a healthy store")
        .index()
        .basename(&Id::new(id))
        .unwrap_or_else(|| panic!("{id} is indexed"))
        .to_owned()
}

/// The store holds exactly these entities, each under its basename, byte for
/// byte, and no journal state.
fn assert_store_holds(scratch: &Scratch, entities: &[(&str, Value)]) {
    let objects: Vec<(&str, &str)> = entities
        .iter()
        .map(|(basename, entity)| (entity["rec_id"].as_str().expect("an id"), *basename))
        .collect();
    let mut expected: BTreeMap<String, Vec<u8>> = entities
        .iter()
        .map(|(basename, entity)| ((*basename).to_owned(), entity_bytes(entity)))
        .collect();
    expected.insert(LOCK_BASENAME.to_owned(), Vec::new());
    expected.insert(INDEX_BASENAME.to_owned(), index_bytes(&objects));

    // Compared as text, so that a failure can be read.
    let text = |tree: &BTreeMap<String, Vec<u8>>| -> BTreeMap<String, String> {
        tree.iter()
            .map(|(name, bytes)| (name.clone(), String::from_utf8_lossy(bytes).into_owned()))
            .collect()
    };
    let tree = scratch.tree();
    assert_eq!(text(&tree), text(&expected));
    assert_eq!(tree, expected);
    // `tree` lists files only, so an empty journal directory shows up here.
    assert_eq!(
        scratch.store_entries(),
        expected.into_keys().collect::<Vec<_>>()
    );
}

/// The whole batch, and nothing else, is published.
fn assert_whole_batch(scratch: &Scratch) {
    let added = filed(scratch, "gamma");

    assert_store_holds(
        scratch,
        &[
            (ALPHA_FILE, entity("alpha", "changed")),
            (&added, entity("gamma", "new")),
        ],
    );
}

fn assert_pre_commit(scratch: &Scratch) {
    assert_eq!(
        scratch.tree(),
        Scratch::seeded().tree(),
        "the store is exactly as it was before the batch"
    );
}

/// The published store: every entry under `.receptacle/` that is not journal state.
///
/// Replay effects are asserted on this, separately from what recovery did to the
/// protocol's own staging directories and temporaries (§5).
fn published_tree(scratch: &Scratch) -> BTreeMap<String, Vec<u8>> {
    scratch
        .tree()
        .into_iter()
        .filter(|(key, _)| !key.starts_with("journal."))
        .collect()
}

/// The store serves its two entities: the fixture the version gate is tried on is
/// otherwise readable, so a refusal cannot be a store that was already broken.
fn assert_readable_store(scratch: &Scratch) {
    let snapshot = scratch.store().load().expect("an otherwise readable store");

    assert_eq!(
        snapshot.entities().len(),
        2,
        "the seeded store reads as alpha and beta"
    );
}

/// The decision is on disk, and the next command completes the batch.
fn assert_rolls_forward(scratch: &Scratch) {
    let entries = scratch.store_entries();
    let has = |state: &str| entries.iter().any(|name| name == state);
    assert!(!has(PREPARE_STATE), "{entries:?}");
    assert!(has(COMMIT_STATE) || has(DONE_STATE), "{entries:?}");

    recover(scratch);
    assert_whole_batch(scratch);
}

// ── the commit path, interrupted at every named boundary (§4.3, EX-5) ─────────

#[test]
fn interrupted_before_the_first_commit() {
    if is_child() {
        run_child();
    }

    let scratch = Scratch::new();

    abort_at(
        "interrupted_before_the_first_commit",
        Boundary::InitialisationParentSynced,
        scratch.path(),
        "declare",
    );

    assert!(
        scratch.store_dir().is_dir(),
        "the directory was created before its parent fsync"
    );
    assert_eq!(
        scratch.tree(),
        BTreeMap::new(),
        "an interrupted initialisation published nothing"
    );

    scratch
        .store()
        .run(&mut Batch::of(WriteSet {
            put: vec![entity("gamma", "new")],
            remove: Vec::new(),
        }))
        .expect("the next declare initialises and commits");

    let snapshot = scratch.store().load().expect("a healthy store");
    let basename = snapshot
        .index()
        .basename(&Id::new("gamma"))
        .expect("the first declaration's entity is indexed")
        .to_owned();
    let expected = BTreeMap::from([
        (LOCK_BASENAME.to_owned(), Vec::new()),
        (
            INDEX_BASENAME.to_owned(),
            index_bytes(&[("gamma", &basename)]),
        ),
        (basename, entity_bytes(&entity("gamma", "new"))),
    ]);

    assert_eq!(
        scratch.tree(),
        expected,
        "the first declaration published its whole batch"
    );
}

/// The file `gamma` is stored in when the commit path names it; the staging
/// fixtures use [`STAGED_UID`].
const GAMMA_FILE: &str = "gamma.json";

/// The seeded store after the first `steps` of applying the batch: put `alpha`,
/// put `gamma`, put the index, remove `beta`.
fn applied(gamma_file: &str, steps: usize) -> BTreeMap<String, Vec<u8>> {
    let mut tree = Scratch::seeded().tree();
    let puts = [
        (ALPHA_FILE, entity_bytes(&entity("alpha", "changed"))),
        (gamma_file, entity_bytes(&entity("gamma", "new"))),
        (
            INDEX_BASENAME,
            index_bytes(&[("alpha", ALPHA_FILE), ("gamma", gamma_file)]),
        ),
    ];

    for (name, bytes) in puts.into_iter().take(steps) {
        tree.insert(name.to_owned(), bytes);
    }
    if steps > 3 {
        tree.remove(BETA_FILE);
    }

    tree
}

/// Every step of [`applied`].
const WHOLE: usize = 4;

/// What an interruption at one boundary leaves: the journal state on disk, and how
/// many apply steps are published.
type Left = (Option<&'static str>, usize);

/// Require exactly `left`, then require the next command to converge: on the whole
/// batch once it is decided, and on the store before it otherwise.
fn assert_left_and_converges(
    scratch: &Scratch,
    boundary: Boundary,
    gamma_file: &str,
    (state, steps): Left,
) {
    let states: Vec<String> = scratch
        .store_entries()
        .into_iter()
        .filter(|name| name.starts_with("journal."))
        .collect();
    assert_eq!(states, Vec::from_iter(state), "{boundary:?}");

    let published: BTreeMap<String, Vec<u8>> = published_tree(scratch)
        .into_iter()
        .filter(|(name, _)| !name.ends_with(".tmp"))
        .collect();
    assert_eq!(published, applied(gamma_file, steps), "{boundary:?}");

    recover(scratch);

    let decided = matches!(state, Some(COMMIT_STATE | DONE_STATE));
    assert_eq!(
        scratch.tree(),
        applied(gamma_file, if decided { WHOLE } else { 0 }),
        "{boundary:?}: the next command converges"
    );
}

/// What the canonical batch leaves when it is interrupted at `boundary`. `None`
/// means that boundary has a test of its own.
fn left_by_the_commit(boundary: Boundary) -> Option<Left> {
    match boundary {
        // Reached only by a store's first write.
        Boundary::InitialisationParentSynced => None,
        Boundary::StagedPutWritten
        | Boundary::StagedPutSynced
        | Boundary::StagedIndexWritten
        | Boundary::StagedIndexSynced
        | Boundary::StagedManifestWritten
        | Boundary::StagedManifestSynced
        | Boundary::StagingDirectorySynced => Some((Some(PREPARE_STATE), 0)),
        Boundary::CommitRenamed | Boundary::ParentDirectorySynced => Some((Some(COMMIT_STATE), 0)),
        // One arrival per put, so the first one stops after `alpha`.
        Boundary::PutsApplied => Some((Some(COMMIT_STATE), 1)),
        Boundary::IndexApplied => Some((Some(COMMIT_STATE), 3)),
        Boundary::RemovalsApplied => Some((Some(COMMIT_STATE), WHOLE)),
        Boundary::DoneRenamed | Boundary::CleanupRemoved => Some((Some(DONE_STATE), WHOLE)),
        Boundary::RecoveryTemporariesRemoved
        | Boundary::RecoveryPrepareDiscarded
        | Boundary::RecoveryCommitValidated
        | Boundary::RecoveryPutReplayed
        | Boundary::RecoveryRemovalReplayed
        | Boundary::RecoveryDoneRenamed
        | Boundary::RecoveryCleanupRemoved => unreachable!("{boundary:?} is recovery's"),
    }
}

#[test]
fn a_commit_interrupted_at_any_boundary_leaves_whole_steps_and_converges() {
    if is_child() {
        run_child();
    }

    for boundary in Boundary::COMMIT_PATH {
        let Some(left) = left_by_the_commit(boundary) else {
            continue;
        };
        let scratch = Scratch::seeded();

        abort_at(
            "a_commit_interrupted_at_any_boundary_leaves_whole_steps_and_converges",
            boundary,
            scratch.path(),
            "declare",
        );

        assert_left_and_converges(&scratch, boundary, GAMMA_FILE, left);
    }
}

// ── injected faults: each barrier member separately, and the stated reactions ─

/// Arm the calling thread's seam until the guard drops.
struct Armed;

impl Armed {
    fn failing(boundary: Boundary) -> Self {
        fault::install(fault::Faults::failing_at(boundary));

        Armed
    }

    fn short_writing(boundary: Boundary) -> Self {
        fault::install(fault::Faults::short_writing_at(boundary));

        Armed
    }
}

impl Drop for Armed {
    fn drop(&mut self) {
        fault::reset();
    }
}

fn failed_batch(boundary: Boundary) -> (Scratch, receptacle::error::Error) {
    let scratch = Scratch::seeded();
    let error = {
        let _armed = Armed::failing(boundary);

        scratch
            .store()
            .run(&mut Batch::new())
            .expect_err("the armed step fails")
    };

    (scratch, error)
}

#[test]
fn a_failed_step_before_the_decision_is_pre_commit() {
    for boundary in [
        Boundary::StagedPutWritten,
        Boundary::StagedPutSynced,
        Boundary::StagedIndexWritten,
        Boundary::StagedIndexSynced,
        Boundary::StagedManifestWritten,
        Boundary::StagedManifestSynced,
        Boundary::StagingDirectorySynced,
        Boundary::CommitRenamed,
    ] {
        let (scratch, error) = failed_batch(boundary);

        assert!(error.to_string().contains(boundary.as_str()), "{error}");
        assert_eq!(error.exit_code(), 1, "{boundary:?}");
        assert_pre_commit(&scratch);
    }
}

/// The decision is the rename, so what `journal.commit/` holds is exactly the
/// material every barrier step produced before it (§4.3).
#[test]
fn the_barrier_stages_every_put_and_the_manifest_before_the_decision() {
    if is_child() {
        run_child();
    }

    let scratch = Scratch::seeded();

    abort_at(
        "the_barrier_stages_every_put_and_the_manifest_before_the_decision",
        Boundary::CommitRenamed,
        scratch.path(),
        "declare",
    );

    let staged: BTreeMap<String, Vec<u8>> = scratch
        .tree()
        .into_iter()
        .filter(|(key, _)| key.starts_with(&format!("{COMMIT_STATE}/")))
        .collect();
    let manifest = receptacle::store::journal::Manifest::parse(
        &staged[&format!("{COMMIT_STATE}/{MANIFEST_BASENAME}")],
    )
    .expect("the staged manifest");

    assert_eq!(
        manifest.removes(),
        [BETA_FILE],
        "the removal is in the write set"
    );
    assert_eq!(manifest.puts().len(), 3, "two entities and the index");
    assert_eq!(
        manifest.puts().last().map(String::as_str),
        Some(INDEX_BASENAME),
        "the index is staged last, so it is applied after the puts"
    );
    for basename in manifest.puts() {
        assert!(
            staged.contains_key(&format!("{COMMIT_STATE}/{basename}")),
            "{basename} is listed and not staged"
        );
    }
    assert_eq!(
        staged.len(),
        4,
        "the manifest and every put, and nothing else"
    );
}

#[test]
fn a_failed_initialisation_parent_fsync_publishes_nothing() {
    let scratch = Scratch::new();
    let error = {
        let _armed = Armed::failing(Boundary::InitialisationParentSynced);

        scratch
            .store()
            .run(&mut Batch::new())
            .expect_err("the store's parent fsync fails")
    };

    assert!(
        error.to_string().contains("initialisation_parent_synced"),
        "{error}"
    );
    assert_eq!(error.exit_code(), 1);
    assert_eq!(
        scratch.tree(),
        BTreeMap::new(),
        "a failed initialisation published nothing"
    );
}

/// Exit 1, the commit state stays, and the next command completes the batch (§4.5).
#[test]
fn a_failed_step_after_the_decision_rolls_forward() {
    for boundary in [
        Boundary::ParentDirectorySynced,
        Boundary::PutsApplied,
        Boundary::IndexApplied,
        Boundary::RemovalsApplied,
        Boundary::DoneRenamed,
        Boundary::CleanupRemoved,
    ] {
        let (scratch, error) = failed_batch(boundary);

        assert!(error.to_string().contains(boundary.as_str()), "{error}");
        assert_eq!(error.exit_code(), 1, "{boundary:?}");
        assert_rolls_forward(&scratch);
    }
}

#[test]
fn a_short_write_is_retried_until_the_staged_file_is_whole() {
    let scratch = Scratch::seeded();

    {
        let _armed = Armed::short_writing(Boundary::StagedPutWritten);

        scratch
            .store()
            .run(&mut Batch::new())
            .expect("a short write is retried, not taken for completion");
    }

    assert_whole_batch(&scratch);
}

// ── recovery itself, interrupted (§4.4, EX-6, EX-7) ──────────────────────────

#[test]
fn a_failed_recovery_put_replay_leaves_the_commit_state_for_the_next_command() {
    let scratch = Scratch::seeded();
    stage_the_batch(&scratch, COMMIT_STATE);

    {
        let _armed = Armed::failing(Boundary::RecoveryPutReplayed);
        let error = scratch
            .store()
            .run(&mut Read)
            .expect_err("the replay's publish fails");

        assert!(
            error.to_string().contains("recovery_put_replayed"),
            "{error}"
        );
    }

    assert_rolls_forward(&scratch);
}

#[test]
fn a_failed_recovery_removal_replay_leaves_the_commit_state_for_the_next_command() {
    let scratch = Scratch::seeded();
    stage_the_batch(&scratch, COMMIT_STATE);

    {
        let _armed = Armed::failing(Boundary::RecoveryRemovalReplayed);
        let error = scratch
            .store()
            .run(&mut Read)
            .expect_err("the removal replay fails");

        assert!(
            error.to_string().contains("recovery_removal_replayed"),
            "{error}"
        );
    }

    assert_rolls_forward(&scratch);
}

#[test]
fn a_failed_recovery_done_rename_leaves_the_commit_state_for_the_next_command() {
    let scratch = Scratch::seeded();
    stage_the_batch(&scratch, COMMIT_STATE);

    {
        let _armed = Armed::failing(Boundary::RecoveryDoneRenamed);
        let error = scratch
            .store()
            .run(&mut Read)
            .expect_err("the replay's state move fails");

        assert!(
            error.to_string().contains("recovery_done_renamed"),
            "{error}"
        );
    }

    assert_rolls_forward(&scratch);
}

#[test]
fn a_failed_recovery_temporary_removal_leaves_the_store_recoverable() {
    let scratch = Scratch::seeded();
    fs::write(scratch.store_dir().join("index.json.tmp"), b"{}").expect("a temporary");

    {
        let _armed = Armed::failing(Boundary::RecoveryTemporariesRemoved);
        let error = scratch
            .store()
            .run(&mut Read)
            .expect_err("the temporary cannot be removed");

        assert!(
            error.to_string().contains("recovery_temporaries_removed"),
            "{error}"
        );
    }

    assert!(scratch.store_dir().join("index.json.tmp").exists());

    recover(&scratch);
    assert_pre_commit(&scratch);
}

/// The journal state recovery starts from and what it leaves, when it is
/// interrupted at `boundary`.
fn left_by_recovery(boundary: Boundary) -> (Option<&'static str>, Left) {
    let from = |state, steps| (Some(state), (Some(state), steps));

    match boundary {
        Boundary::RecoveryTemporariesRemoved => (None, (None, 0)),
        Boundary::RecoveryPrepareDiscarded => from(PREPARE_STATE, 0),
        Boundary::RecoveryCommitValidated => from(COMMIT_STATE, 0),
        // One arrival per put, so the first one stops after `alpha`.
        Boundary::RecoveryPutReplayed => from(COMMIT_STATE, 1),
        Boundary::RecoveryRemovalReplayed => from(COMMIT_STATE, WHOLE),
        Boundary::RecoveryDoneRenamed => (Some(COMMIT_STATE), (Some(DONE_STATE), WHOLE)),
        Boundary::RecoveryCleanupRemoved => from(DONE_STATE, WHOLE),
        Boundary::InitialisationParentSynced
        | Boundary::StagedPutWritten
        | Boundary::StagedPutSynced
        | Boundary::StagedIndexWritten
        | Boundary::StagedIndexSynced
        | Boundary::StagedManifestWritten
        | Boundary::StagedManifestSynced
        | Boundary::StagingDirectorySynced
        | Boundary::CommitRenamed
        | Boundary::ParentDirectorySynced
        | Boundary::PutsApplied
        | Boundary::IndexApplied
        | Boundary::RemovalsApplied
        | Boundary::DoneRenamed
        | Boundary::CleanupRemoved => unreachable!("{boundary:?} is the commit's"),
    }
}

#[test]
fn a_recovery_interrupted_at_any_boundary_leaves_whole_steps_and_converges() {
    if is_child() {
        run_child();
    }

    for boundary in Boundary::RECOVERY_PATH {
        let (from, left) = left_by_recovery(boundary);
        let scratch = Scratch::seeded();

        for temporary in ["index.json.tmp", "Ab3.json.tmp"] {
            fs::write(scratch.store_dir().join(temporary), b"{}").expect("a temporary");
        }
        if from == Some(DONE_STATE) {
            publish_the_batch(&scratch);
        }
        if let Some(state) = from {
            stage_the_batch(&scratch, state);
        }

        abort_at(
            "a_recovery_interrupted_at_any_boundary_leaves_whole_steps_and_converges",
            boundary,
            scratch.path(),
            "read",
        );

        assert_left_and_converges(&scratch, boundary, STAGED_UID, left);
    }
}

// ── the version gate: an old committed manifest, and the documents this build
// writes (EX-3, EX-7, VT-4, VT-6) ──────────────────────────────────────────

/// An old committed manifest is refused by version before a single replayed put
/// or removal, and the refusal leaves the evidence on disk (§3, STD-002).
#[test]
fn old_manifest_not_replayed_by_version() {
    let scratch = Scratch::seeded();
    assert_readable_store(&scratch);
    commit_the_batch_at_version(&scratch, OLD_FORMAT_VERSION);

    let error = scratch
        .store()
        .run(&mut Read)
        .expect_err("an old committed manifest is refused");

    assert_eq!(
        error.exit_code(),
        1,
        "a version refusal is a storage refusal, not a request refusal: {error}"
    );

    let message = error.to_string();

    assert!(
        message.contains(MANIFEST_BASENAME),
        "the refusal names the manifest document: {message}"
    );
    assert!(
        message.contains(&format!("format_version {OLD_FORMAT_VERSION}")),
        "the refusal names the version the manifest declared: {message}"
    );
    assert!(
        message.contains(&MANIFEST_FORMAT_VERSION.to_string()),
        "the refusal names the version this build reads: {message}"
    );
    assert!(
        !message.contains("the store index has format_version"),
        "the gate is the manifest's version, not the index's: {message}"
    );
    for basename in [ALPHA_FILE, STAGED_UID, BETA_FILE, INDEX_BASENAME] {
        assert!(
            !message.contains(basename),
            "the refusal is about the manifest's version, not about {basename}: {message}"
        );
    }

    // No replay: neither put was published, the removal did not run, and the
    // index still maps the removed entity.
    assert_eq!(
        fs::read(scratch.store_dir().join(ALPHA_FILE)).expect("alpha's file"),
        entity_bytes(&entity("alpha", "first")),
        "the replayed put did not overwrite alpha"
    );
    assert!(
        !scratch.store_dir().join(STAGED_UID).exists(),
        "the replayed put was not published under its fresh uid"
    );
    assert_eq!(
        fs::read(scratch.store_dir().join(BETA_FILE)).expect("beta's file"),
        entity_bytes(&entity("beta", "second")),
        "the replayed removal did not delete beta"
    );
    assert_eq!(
        fs::read(scratch.store_dir().join(INDEX_BASENAME)).expect("the index"),
        index_bytes(&[("alpha", ALPHA_FILE), ("beta", BETA_FILE)]),
        "the index the batch would have published was not applied"
    );
    assert_eq!(
        published_tree(&scratch),
        published_tree(&Scratch::seeded()),
        "the published store is exactly as it was before the batch"
    );

    // The decision is still on disk: recovery refused the manifest rather than
    // discarding the evidence of it.
    assert!(
        scratch.store_dir().join(COMMIT_STATE).is_dir(),
        "the committed state survives the version refusal"
    );
}

/// The documents this build actually writes declare version 3 (EX-7).
#[test]
fn the_committed_manifest_and_the_published_index_carry_version_3() {
    let scratch = Scratch::seeded();

    // A failure after the decision leaves the store's own committed manifest on
    // disk, so the document read here is the one the commit path wrote.
    {
        let _armed = Armed::failing(Boundary::ParentDirectorySynced);
        scratch
            .store()
            .run(&mut Batch::new())
            .expect_err("the parent fsync fails after the decision");
    }

    assert_eq!(
        format_version(
            &fs::read(
                scratch
                    .store_dir()
                    .join(COMMIT_STATE)
                    .join(MANIFEST_BASENAME)
            )
            .expect("the committed manifest"),
            MANIFEST_BASENAME,
        ),
        3,
        "the manifest the commit decided on declares version 3"
    );

    recover(&scratch);

    assert_eq!(
        format_version(
            &fs::read(scratch.store_dir().join(INDEX_BASENAME)).expect("the published index"),
            INDEX_BASENAME,
        ),
        3,
        "the index the commit published declares version 3"
    );
}

/// An old index is refused by version before any other check can speak (§3, EX-3).
#[test]
fn a_version_2_index_is_refused_by_version_before_anything_else() {
    let scratch = Scratch::seeded();
    fs::write(
        scratch.store_dir().join(INDEX_BASENAME),
        old_index_document(),
    )
    .expect("the old index");

    // Every later check fails too — an entry the index does not explain, and an
    // entity that disagrees with its mapping — so passing this test means the
    // version was the first thing refused.
    fs::write(scratch.store_dir().join("stray.json"), b"{}").expect("an unexplained entry");
    fs::write(
        scratch.store_dir().join(ALPHA_FILE),
        entity_bytes(&entity("other", "first")),
    )
    .expect("alpha's file");

    let error = scratch
        .store()
        .run(&mut Read)
        .expect_err("an old index is refused");

    assert_eq!(
        error.exit_code(),
        1,
        "an old index is a storage refusal: {error}"
    );

    let message = error.to_string();

    assert!(
        message.contains("the store index has format_version") && message.contains("2"),
        "the refusal names the index's version and the version it found: {message}"
    );
    assert!(
        message.contains("only 3"),
        "the refusal names the version this build reads: {message}"
    );
    assert!(
        !message.contains("not explained by the index"),
        "the version gate runs before the unexplained-entry check: {message}"
    );
    assert!(
        !message.contains("holds"),
        "the version gate runs before the entity disagreement check: {message}"
    );
    assert_eq!(
        fs::read(scratch.store_dir().join(INDEX_BASENAME)).expect("the index"),
        old_index_document(),
        "an old index is refused, never migrated or repaired"
    );
}

/// SL-013: a batch committed before the times were reserved is replayed as
/// staged, whatever it holds under a reserved name.
#[test]
fn a_colliding_name_in_a_committed_batch_is_replayed() {
    let scratch = Scratch::seeded();
    let colliding = json!({"rec_id": "alpha", "body": "changed", "rec_updated": [1, 2]});
    let mut files = staged_files();
    files[0].1 = entity_bytes(&colliding);
    write_state(&scratch, COMMIT_STATE, &staged_manifest(), &files);

    // The second run opens the store recovery left behind.
    for _ in 0..2 {
        let ran = receptacle(
            &scratch,
            &["query", r#"{"from":["alpha"],"select":["rec_updated"]}"#],
        );

        assert_eq!(ran.code, 0, "{}", ran.stderr);
        assert_eq!(
            ran.json()["objects"],
            json!([{"rec_id": "alpha", "rec_updated": [1, 2]}])
        );
        assert!(!scratch.store_dir().join(COMMIT_STATE).exists());
        assert!(!scratch.store_dir().join(DONE_STATE).exists());
        assert_eq!(scratch.tree()[ALPHA_FILE], entity_bytes(&colliding));
    }
}

// ── recorded times across recovery (DEC-053, DEC-057) ────────────────────────

/// The instant the interrupted writer runs at and the one its recoverer runs
/// at, with the text each is recorded as.
const A: (u64, &str) = (1_798_545_600, "2026-12-29T12:00:00Z");
const B: (u64, &str) = (1_798_545_660, "2026-12-29T12:01:00Z");

/// What the stamped child declares: an update of `alpha` and a new `gamma`.
const STAMPED_BATCH: &str =
    r#"[{"rec_id":"alpha","body":"changed"},{"rec_id":"gamma","body":"new"}]"#;

/// `entity` with the times given.
fn timed(mut entity: Value, created: Option<&str>, updated: &str) -> Value {
    if let Some(created) = created {
        entity["rec_created"] = json!(created);
    }
    entity["rec_updated"] = json!(updated);

    entity
}

/// Runs `scenario` on the seeded store up to `boundary`, then recovers it with a
/// second writer at instant [`B`] declaring `later`.
fn crashed_then_written_at_b(
    test: &str,
    boundary: Boundary,
    scenario: &str,
    later: &str,
) -> Scratch {
    let scratch = Scratch::seeded();
    abort_at(test, boundary, scratch.path(), scenario);
    assert!(
        scratch.store_dir().join(COMMIT_STATE).is_dir(),
        "the batch is committed and unrecovered"
    );

    run_request(&scratch.store(), &clock_at(B.0), &["declare", later]);

    scratch
}

#[test]
fn recovery_publishes_the_prepared_times() {
    if is_child() {
        run_child();
    }

    let test = "recovery_publishes_the_prepared_times";

    for boundary in [Boundary::CommitRenamed, Boundary::PutsApplied] {
        let stamped = crashed_then_written_at_b(
            test,
            boundary,
            "declare_at_a",
            r#"{"rec_id":"beta","body":"later"}"#,
        );
        let added = filed(&stamped, "gamma");
        let holds = [
            (ALPHA_FILE, timed(entity("alpha", "changed"), None, A.1)),
            (BETA_FILE, timed(entity("beta", "later"), None, B.1)),
            (&added, timed(entity("gamma", "new"), Some(A.1), A.1)),
        ];
        assert_store_holds(&stamped, &holds);
        recover(&stamped);
        assert_store_holds(&stamped, &holds);

        // The unstamped batch deletes `beta`, so its recoverer creates another.
        let unstamped = crashed_then_written_at_b(
            test,
            boundary,
            "declare",
            r#"{"rec_id":"delta","body":"later"}"#,
        );
        let (added, later) = (filed(&unstamped, "gamma"), filed(&unstamped, "delta"));
        let holds = [
            (ALPHA_FILE, entity("alpha", "changed")),
            (&later, timed(entity("delta", "later"), Some(B.1), B.1)),
            (&added, entity("gamma", "new")),
        ];
        assert_store_holds(&unstamped, &holds);
        recover(&unstamped);
        assert_store_holds(&unstamped, &holds);
    }
}
