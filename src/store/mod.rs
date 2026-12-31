//! The store shell: the protocol's boundaries, its durable writes, and the fault
//! seam the interruption suite arms.

pub mod boundary {
    //! The single list of the store protocol's boundaries (§4.3, §4.4).
    //!
    //! One variant per boundary, grouped by the track that reaches it. This is
    //! the only enumeration anywhere: `src/store/journal.rs` consumes it and may
    //! append names here, and no second list may exist beside it. A boundary
    //! names the moment a step has completed — the moment at which an
    //! interruption is meaningful — so a boundary is reached once per repetition
    //! of the step it names (once per staged file, per applied file, per cleanup
    //! removal).

    /// One moment in the commit or recovery protocol.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub enum Boundary {
        /// `.receptacle/`'s parent directory was fsynced, making the store directory's
        /// own entry durable (§5.1, DEC-003). A new store's first commit cannot
        /// begin before this completes.
        InitialisationParentSynced,
        /// The same directory was fsynced again by the store's first commit, because
        /// the process that made `.receptacle/` may have died before its own fsync.
        FirstCommitParentSynced,
        /// `.receptacle/` was fsynced before staging, so that no journal state an
        /// earlier command removed can return beside the new one.
        JournalAbsenceSynced,
        /// A staged entity file was written to completion.
        StagedPutWritten,
        /// A staged entity file was fsynced.
        StagedPutSynced,
        /// The staged `index.json` was written to completion.
        StagedIndexWritten,
        /// The staged `index.json` was fsynced.
        StagedIndexSynced,
        /// The staged `manifest.json` was written to completion.
        StagedManifestWritten,
        /// The staged `manifest.json` was fsynced.
        StagedManifestSynced,
        /// `journal.prepare/` was fsynced, making its entries durable.
        StagingDirectorySynced,
        /// `journal.prepare/` was renamed to `journal.commit/`: the commit decision.
        CommitRenamed,
        /// `.receptacle/` was fsynced after the commit rename.
        ParentDirectorySynced,
        /// The puts were applied.
        PutsApplied,
        /// The index was applied.
        IndexApplied,
        /// The removals were applied.
        RemovalsApplied,
        /// `journal.commit/` was renamed to `journal.done/`.
        DoneRenamed,
        /// One journal entry was unlinked during cleanup.
        CleanupRemoved,
        /// `.receptacle/` was fsynced before recovery acted on the journal state it
        /// found, whose name may not have been durable.
        RecoveryStateSynced,
        /// One protocol-owned temporary outside a journal was removed.
        RecoveryTemporariesRemoved,
        /// A `prepare` state was discarded.
        RecoveryPrepareDiscarded,
        /// A `commit` manifest was validated completely before replay.
        RecoveryCommitValidated,
        /// One staged put was replayed.
        RecoveryPutReplayed,
        /// One removal was replayed.
        RecoveryRemovalReplayed,
        /// A replayed `commit` state was renamed to `done`.
        RecoveryDoneRenamed,
        /// One journal entry was unlinked while recovery cleared its state.
        RecoveryCleanupRemoved,
    }

    impl Boundary {
        /// The commit path's boundaries, in the order the protocol reaches them.
        pub const COMMIT_PATH: [Boundary; 17] = [
            Boundary::InitialisationParentSynced,
            Boundary::FirstCommitParentSynced,
            Boundary::JournalAbsenceSynced,
            Boundary::StagedPutWritten,
            Boundary::StagedPutSynced,
            Boundary::StagedIndexWritten,
            Boundary::StagedIndexSynced,
            Boundary::StagedManifestWritten,
            Boundary::StagedManifestSynced,
            Boundary::StagingDirectorySynced,
            Boundary::CommitRenamed,
            Boundary::ParentDirectorySynced,
            Boundary::PutsApplied,
            Boundary::IndexApplied,
            Boundary::RemovalsApplied,
            Boundary::DoneRenamed,
            Boundary::CleanupRemoved,
        ];

        /// The recovery path's boundaries, in the order recovery reaches them.
        pub const RECOVERY_PATH: [Boundary; 8] = [
            Boundary::RecoveryStateSynced,
            Boundary::RecoveryTemporariesRemoved,
            Boundary::RecoveryPrepareDiscarded,
            Boundary::RecoveryCommitValidated,
            Boundary::RecoveryPutReplayed,
            Boundary::RecoveryRemovalReplayed,
            Boundary::RecoveryDoneRenamed,
            Boundary::RecoveryCleanupRemoved,
        ];

        /// Every boundary, the commit path first.
        pub fn all() -> impl Iterator<Item = Boundary> {
            Boundary::COMMIT_PATH
                .into_iter()
                .chain(Boundary::RECOVERY_PATH)
        }

        /// The name the fault seam's environment variables match.
        pub const fn as_str(self) -> &'static str {
            match self {
                Boundary::InitialisationParentSynced => "initialisation_parent_synced",
                Boundary::FirstCommitParentSynced => "first_commit_parent_synced",
                Boundary::JournalAbsenceSynced => "journal_absence_synced",
                Boundary::StagedPutWritten => "staged_put_written",
                Boundary::StagedPutSynced => "staged_put_synced",
                Boundary::StagedIndexWritten => "staged_index_written",
                Boundary::StagedIndexSynced => "staged_index_synced",
                Boundary::StagedManifestWritten => "staged_manifest_written",
                Boundary::StagedManifestSynced => "staged_manifest_synced",
                Boundary::StagingDirectorySynced => "staging_directory_synced",
                Boundary::CommitRenamed => "commit_renamed",
                Boundary::ParentDirectorySynced => "parent_directory_synced",
                Boundary::PutsApplied => "puts_applied",
                Boundary::IndexApplied => "index_applied",
                Boundary::RemovalsApplied => "removals_applied",
                Boundary::DoneRenamed => "done_renamed",
                Boundary::CleanupRemoved => "cleanup_removed",
                Boundary::RecoveryStateSynced => "recovery_state_synced",
                Boundary::RecoveryTemporariesRemoved => "recovery_temporaries_removed",
                Boundary::RecoveryPrepareDiscarded => "recovery_prepare_discarded",
                Boundary::RecoveryCommitValidated => "recovery_commit_validated",
                Boundary::RecoveryPutReplayed => "recovery_put_replayed",
                Boundary::RecoveryRemovalReplayed => "recovery_removal_replayed",
                Boundary::RecoveryDoneRenamed => "recovery_done_renamed",
                Boundary::RecoveryCleanupRemoved => "recovery_cleanup_removed",
            }
        }

        /// The boundary registered under `name`, if the registry knows it.
        pub fn from_name(name: &str) -> Option<Boundary> {
            Boundary::all().find(|boundary| boundary.as_str() == name)
        }
    }
}

/// The store beside one directory: `<root>/.receptacle`, and never a search upwards.
#[derive(Debug)]
pub struct Store {
    root: PathBuf,
}

impl Store {
    /// The store beside `root`. Nothing is created until a command asks for it.
    pub fn in_directory(root: impl Into<PathBuf>) -> Self {
        Store { root: root.into() }
    }

    /// The `.receptacle/` directory this store lives in.
    pub fn directory(&self) -> PathBuf {
        self.root.join(STORE_DIRECTORY)
    }

    /// Check that the store directory is there, or say why it cannot be used.
    ///
    /// Only a name that does not exist is an absent store. Anything else in the way,
    /// such as a parent that may not be searched, leaves open whether there is one.
    fn find(&self) -> Result<(), StoreError> {
        let path = self.directory();

        match std::fs::metadata(&path) {
            Ok(found) if found.is_dir() => Ok(()),
            Ok(_) => Err(failure(
                "find_store",
                &path,
                io::ErrorKind::NotADirectory.into(),
            )),
            Err(source) if source.kind() == io::ErrorKind::NotFound => {
                Err(StoreError::Absent { path })
            }
            Err(source) => Err(failure("find_store", &path, source)),
        }
    }

    /// Read and validate the store: every entity the index explains, and the
    /// index itself (§5.2). Nothing is written.
    pub fn load(&self) -> Result<Snapshot, StoreError> {
        self.find()?;

        let directory = self.directory();
        let index = Index::read(&directory)?;
        refuse_unexplained_entries(&directory, &index)?;

        let mut entities = Entities::new();

        for (id, basename) in index.entries() {
            let bytes = read_entry(&directory, basename)?.ok_or_else(|| StoreError::Corrupt {
                entry: basename.to_owned(),
                reason: "the index maps it, and the file is not there".to_owned(),
            })?;
            let entity = parse_entry(basename, &bytes)?;

            if !entity.is_object() {
                return Err(StoreError::Corrupt {
                    entry: basename.to_owned(),
                    reason: "an entity file holds a JSON object".to_owned(),
                });
            }
            let found = entity.get(ENTITY_ID);
            if found.and_then(Value::as_str) != Some(id.as_str()) {
                return Err(StoreError::IdDisagreement {
                    entry: basename.to_owned(),
                    key: id.as_str().to_owned(),
                    found: describe(found),
                });
            }

            validate_identity_tree(basename, &entity)?;

            entities.insert(id.clone(), entity);
        }

        Ok(Snapshot { entities, index })
    }

    /// Take the store's exclusive lock, waiting for it if another holder has it.
    ///
    /// The lock covers reads as well as writes, because a read may recover,
    /// which mutates (DEC-004).
    pub fn lock(&self) -> Result<StoreLock, StoreError> {
        let path = self.lock_path();
        let file = open_lock(&path)?;

        FileExt::lock(&file).map_err(|source| failure("lock", &path, source))?;

        #[cfg(test)]
        durable::call_record::record(durable::call_record::Call::Lock);

        Ok(StoreLock { file })
    }

    /// Take the store's exclusive lock if it is free, without waiting: the
    /// variant a test can assert exclusivity with.
    pub fn try_lock(&self) -> Result<StoreLock, StoreError> {
        let path = self.lock_path();
        let file = open_lock(&path)?;

        match FileExt::try_lock(&file) {
            Ok(()) => Ok(StoreLock { file }),
            Err(TryLockError::WouldBlock) => Err(StoreError::Locked { path }),
            Err(TryLockError::Error(source)) => Err(failure("lock", &path, source)),
        }
    }

    /// Run one command through DEC-004's order and return the bytes to write.
    ///
    /// Steps 1 and 11 are the caller's: the request is parsed before this is
    /// called, and the returned output is written after it returns, which is
    /// after the lock is released (§5.3).
    pub fn run<C: Command>(&self, command: &mut C) -> Result<String, Error> {
        if let Err(unusable) = self.find() {
            if !command.creates_store() {
                return Err(unusable.into());
            }

            // The pre-check runs against an empty snapshot so that a request
            // with nothing to write never creates a store (DEC-004 step 2).
            let precomputed = command.recompute(&Snapshot::empty())?;
            if precomputed.write_set.is_empty() {
                return Ok(command.prepare_output(precomputed.value));
            }

            self.initialise()?;
        }

        let lock = self.lock()?;
        self.recover()?;
        let snapshot = self.load()?;
        let computed = command.recompute(&snapshot)?;

        if !computed.write_set.is_empty() {
            self.commit(&snapshot, &computed.write_set)?;
        }

        let output = command.prepare_output(computed.value);
        drop(lock);

        Ok(output)
    }

    fn lock_path(&self) -> PathBuf {
        self.directory().join(LOCK_BASENAME)
    }

    /// Create `.receptacle/` and make its entry durable, tolerating a lost race.
    ///
    /// A process using a possibly new `.receptacle/` syncs the parent entry itself
    /// rather than trusting the process that won `mkdir` (DEC-004). The fsync
    /// goes through [`durable::sync_directory`], the crate's only fsync site, and
    /// carries [`Boundary::InitialisationParentSynced`] so an interruption here is
    /// told apart from the commit path's own parent fsync.
    fn initialise(&self) -> Result<(), StoreError> {
        let directory = self.directory();

        match std::fs::create_dir(&directory) {
            Ok(()) => {}
            Err(source) if source.kind() == io::ErrorKind::AlreadyExists => {}
            Err(source) => return Err(failure("create_store_directory", &directory, source)),
        }

        durable::sync_directory(&self.root, Boundary::InitialisationParentSynced)
    }

    /// Step 5: recovery, strictly before validation (DEC-004).
    ///
    /// Recovery runs under the lock and never publishes an index of its own; it
    /// discards a staging state, replays a decided commit, or finishes clearing
    /// a done state (§4.4).
    fn recover(&self) -> Result<(), StoreError> {
        journal::recover(&self.directory())
    }

    /// Step 8: publish the write set as one durable batch.
    ///
    /// The journal stages every entity file and the fresh `index.json`, makes
    /// them durable, renames the staging state to the commit state — the commit
    /// decision — and only then applies (§4.3). This is the one code path that
    /// creates an index, so a store without one has never committed, and nothing
    /// shows that its directory's own entry is durable (DEC-004).
    fn commit(&self, snapshot: &Snapshot, write_set: &WriteSet) -> Result<(), StoreError> {
        let directory = self.directory();

        if !directory.join(INDEX_BASENAME).exists() {
            durable::sync_directory(&self.root, Boundary::FirstCommitParentSynced)?;
        }

        journal::commit(&directory, snapshot, write_set)
    }
}

/// The store's exclusive lock, held for as long as the value lives.
#[derive(Debug)]
#[must_use = "the lock is released when it is dropped"]
pub struct StoreLock {
    file: File,
}

impl Drop for StoreLock {
    fn drop(&mut self) {
        let _ = FileExt::unlock(&self.file);

        #[cfg(test)]
        durable::call_record::record(durable::call_record::Call::Unlock);
    }
}

/// The loaded, validated store: its entities, and the index that explains them.
#[derive(Debug)]
pub struct Snapshot {
    entities: Entities,
    index: Index,
}

impl Snapshot {
    /// An empty snapshot, for a pre-check that runs before the store is read.
    pub fn empty() -> Self {
        Snapshot {
            entities: Entities::new(),
            index: Index::empty(),
        }
    }

    /// Every entity the store holds, keyed and ordered by public id.
    pub fn entities(&self) -> &Entities {
        &self.entities
    }

    /// The index that explains the store's files.
    pub fn index(&self) -> &Index {
        &self.index
    }
}

/// What one recomputation produced: the write set to commit, and the value the
/// command turns into output.
pub struct Computed<Value> {
    /// The complete entities to store and the public ids to remove, in public-id
    /// space. Empty means the command writes nothing and the commit step is
    /// skipped.
    pub write_set: WriteSet,
    /// What only the command understands, handed back to it at step 9.
    pub value: Value,
}

/// One command's contribution to DEC-004's order.
///
/// A command supplies what only it knows — whether it may create a store, how to
/// compute against a snapshot, and how to turn that into bytes — and nothing
/// about the order, which the seam owns.
pub trait Command {
    /// What output preparation needs from the recomputation.
    type Value;

    /// Whether this command may create a store that is not there. Only `declare`
    /// answers yes; a read or a delete against an absent store is store-not-found
    /// and creates nothing (DEC-004).
    fn creates_store(&self) -> bool;

    /// Steps 2 and 7: compute against a snapshot. Step 2 runs against an empty
    /// snapshot and is never authoritative; step 7 runs against the validated one
    /// and is.
    fn recompute(&mut self, snapshot: &Snapshot) -> Result<Computed<Self::Value>, Error>;

    /// Step 9: the bytes this command writes to stdout, prepared in full while
    /// the lock is still held (§5.3).
    fn prepare_output(&self, value: Self::Value) -> String;
}

/// Whether `directory` holds a file named `basename`, refusing anything else there.
///
/// A symlink is refused rather than followed, so no entry can lead outside
/// `.receptacle/` (§4.1, §5.2). No other kind is opened either: opening a FIFO waits
/// for a writer, and this runs under the lock.
fn holds_file(directory: &Path, basename: &str) -> Result<bool, StoreError> {
    let path = directory.join(basename);
    let kind = match std::fs::symlink_metadata(&path) {
        Ok(metadata) => metadata.file_type(),
        Err(source) if source.kind() == io::ErrorKind::NotFound => return Ok(false),
        Err(source) => return Err(failure("read_entry", &path, source)),
    };

    if kind.is_symlink() {
        return Err(StoreError::SymlinkedEntry {
            entry: basename.to_owned(),
        });
    }
    if !kind.is_file() {
        return Err(StoreError::Corrupt {
            entry: basename.to_owned(),
            reason: "it is not a regular file".to_owned(),
        });
    }

    Ok(true)
}

/// Read the file `basename` in `directory`, or `None` when nothing is there.
fn read_entry(directory: &Path, basename: &str) -> Result<Option<Vec<u8>>, StoreError> {
    if !holds_file(directory, basename)? {
        return Ok(None);
    }

    let path = directory.join(basename);

    std::fs::read(&path)
        .map(Some)
        .map_err(|source| failure("read_entry", &path, source))
}

/// Parse the bytes of the store entry `basename` as one JSON value.
fn parse_entry(basename: &str, bytes: &[u8]) -> Result<Value, StoreError> {
    strict_json::parse(bytes).map_err(|defect| StoreError::Corrupt {
        entry: basename.to_owned(),
        reason: defect.to_string(),
    })
}

/// Refuse any entry in `.receptacle/` that the store does not explain (§5.2).
fn refuse_unexplained_entries(directory: &Path, index: &Index) -> Result<(), StoreError> {
    let listing =
        std::fs::read_dir(directory).map_err(|source| failure("list_store", directory, source))?;

    for entry in listing {
        let entry = entry.map_err(|source| failure("list_store", directory, source))?;
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            return Err(StoreError::UnexplainedEntry {
                entry: name.to_string_lossy().into_owned(),
            });
        };

        if !is_explained(name, index) {
            return Err(StoreError::UnexplainedEntry {
                entry: name.to_owned(),
            });
        }
    }

    Ok(())
}

/// Whether the store explains `name`: its own names, its journal states, its
/// protocol temporaries, or one of the index's mapped basenames.
fn is_explained(name: &str, index: &Index) -> bool {
    name == LOCK_BASENAME
        || name == INDEX_BASENAME
        || JOURNAL_STATES.contains(&name)
        || is_protocol_temporary(name)
        || index.basenames().any(|basename| basename == name)
}

/// Open or create the lock inode, never truncating it and never replacing it.
fn open_lock(path: &Path) -> Result<File, StoreError> {
    OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)
        .map_err(|source| failure("open_lock", path, source))
}

fn failure(step: &'static str, path: &Path, source: io::Error) -> StoreError {
    StoreError::FileSystem {
        step: step.into(),
        path: path.to_path_buf(),
        source,
    }
}

fn describe(id: Option<&Value>) -> String {
    match id {
        None => "nothing".to_owned(),
        Some(value) => value.to_string(),
    }
}

/// Refuse a loaded entity that `scan_refs` could not read: every object in it
/// that carries `rec_id` must carry a nonempty string (§3, DEC-005).
///
/// This establishes `scan_refs`' precondition — documented there as "a
/// validated, normalised entity" — once, at the load boundary, instead of
/// threading a `Result` through a traversal that returns an iterator. A
/// malformed identity therefore reaches no caller of `scan_refs` at all: it is
/// refused as `Corrupt`, with the path to the offending member, by the load
/// that met it. The walk does not check reference targets, repair anything or
/// treat `rec_id` as data to validate; it asks `reference_id` for the one
/// identity rule and reports what that rule rejects.
///
/// Every object value and every array element is descended into, including
/// through an object whose own identity is valid, because a nested entity node
/// is not a leaf. Objects iterate lexically and arrays positionally, so the
/// first malformed identity is deterministic.
///
/// The cost is one linear pass over the value `load` has already parsed: no
/// second read, no second parse, no clone or re-serialisation of the data, and
/// one `String` path pushed and truncated along the way.
fn validate_identity_tree(entry: &str, value: &Value) -> Result<(), StoreError> {
    let mut path = String::from("$");

    walk_identities(entry, value, &mut path)
}

/// [`validate_identity_tree`]'s walk, carrying the path to the value it stands
/// on: one component is pushed on the way down and truncated on the way back
/// up, so a whole entity costs one `String` however deep it nests.
fn walk_identities(entry: &str, value: &Value, path: &mut String) -> Result<(), StoreError> {
    match value {
        Value::Object(fields) => {
            if reference_id(value).is_err() {
                let container = path.len();
                push_key_component(path, ENTITY_ID);
                let reason = format!("identity at {path} must be a nonempty string");
                path.truncate(container);

                return Err(StoreError::Corrupt {
                    entry: entry.to_owned(),
                    reason,
                });
            }

            for (key, child) in fields {
                let container = path.len();
                push_key_component(path, key);
                walk_identities(entry, child, path)?;
                path.truncate(container);
            }

            Ok(())
        }
        Value::Array(items) => {
            for (position, item) in items.iter().enumerate() {
                let container = path.len();
                path.push('[');
                path.push_str(&position.to_string());
                path.push(']');
                walk_identities(entry, item, path)?;
                path.truncate(container);
            }

            Ok(())
        }
        _ => Ok(()),
    }
}

/// Append one object-key component, JSON-quoted, so that dots, brackets, quotes,
/// backslashes, control characters and the empty key cannot be read as the
/// notation's own separators.
fn push_key_component(path: &mut String, key: &str) {
    path.push('[');
    path.push_str(&serde_json::to_string(key).expect("a string is always representable as JSON"));
    path.push(']');
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use serde_json::Value;

    use super::boundary::Boundary;

    fn all_boundaries() -> Vec<Boundary> {
        Boundary::all().collect()
    }

    #[test]
    fn every_boundary_name_is_unique_and_round_trips() {
        let all = all_boundaries();
        let names: HashSet<&str> = all.iter().map(|boundary| boundary.as_str()).collect();

        assert_eq!(names.len(), all.len());

        for boundary in all {
            assert_eq!(Boundary::from_name(boundary.as_str()), Some(boundary));
        }
    }

    // ── PHASE-01/VT-3/VA-3: the loaded-identity walk ─────────────────────────
    //
    // `validate_identity_tree` is the load boundary's identity walk. It is given
    // an already-parsed entity, asks `crate::entity::reference_id` about every
    // object it meets, and turns that predicate's `Err` into `StoreError::Corrupt`
    // naming where the malformed identity sits. The path is `$` followed by one
    // JSON-quoted bracket component per object key and one numeric component per
    // array position, ending at the offending object's identity member; the
    // reason reads exactly `identity at <path> must be a nonempty string`. Every
    // object value and array element is descended into — including through an
    // object whose own identity is valid — and scalars are ignored. Objects
    // iterate lexically and arrays positionally, so the first refusal is
    // deterministic.
    //
    // These tests drive the helper over parsed values only: no store is opened
    // and nothing touches the filesystem.

    #[test]
    fn a_whitespace_only_identity_is_still_a_nonempty_string() {
        for fixture in [
            r#"{"rec_id":" "}"#,
            r#"{"rec_id":"alpha","payload":{"rec_id":"\t"}}"#,
        ] {
            let value: Value = serde_json::from_str(fixture).expect("the fixture parses");

            assert!(
                super::validate_identity_tree("Ab3.json", &value).is_ok(),
                "'a nonempty string' is the whole rule: {fixture}"
            );
        }
    }

    #[test]
    fn the_walk_asks_the_shared_identity_predicate_rather_than_reimplementing_it() {
        // Each fixture carries its identity at the root, so the predicate and the
        // walk judge the same object: a walk that kept its own rule would drift
        // away from `reference_id` on at least one row.
        let candidates = [
            r#"{"rec_id":"ok"}"#,
            r#"{"rec_id":" "}"#,
            r#"{"rec_id":""}"#,
            r#"{"rec_id":null}"#,
            r#"{"rec_id":0}"#,
            r#"{"rec_id":[]}"#,
            r#"{"rec_id":{}}"#,
            "{}",
            r#"{"other":1}"#,
        ];

        let mut refused = 0;
        for fixture in candidates {
            let value: Value = serde_json::from_str(fixture).expect("the fixture parses");
            let refused_by_predicate = crate::entity::reference_id(&value).is_err();
            let refused_by_walk = super::validate_identity_tree("Ab3.json", &value).is_err();

            assert_eq!(refused_by_predicate, refused_by_walk, "{fixture}");

            if refused_by_walk {
                refused += 1;
            }
        }

        assert_eq!(refused, 5, "the table must exercise both answers, not one");
    }
}

/// The store directory beside the working directory (§4.1).
pub const STORE_DIRECTORY: &str = ".receptacle";

#[cfg(feature = "fault-injection")]
pub mod fault;
pub(crate) mod fs;
pub mod index;
pub mod journal;
mod names;

use std::fs::{File, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};

use fs4::{FileExt, TryLockError};
use serde_json::Value;

use crate::declare::WriteSet;
use crate::entity::{ENTITY_ID, Entities, reference_id};
use crate::error::{Error, StoreError};
use crate::store::boundary::Boundary;
use crate::store::fs as durable;
use crate::store::index::Index;
use crate::store::names::is_protocol_temporary;
use crate::strict_json;

pub use crate::store::names::{INDEX_BASENAME, JOURNAL_STATES, LOCK_BASENAME, MANIFEST_BASENAME};

#[cfg(test)]
mod store_tests {
    use super::*;

    use std::cell::RefCell;
    use std::fs;

    use crate::id::Id;

    /// One entity and its index entry: the smallest healthy store.
    const ENTITY: &str = "{\"rec_id\":\"alpha\",\"body\":\"a thought\"}";

    fn fresh_index() -> String {
        Index::new([(Id::new("alpha"), "Ab3.json".to_owned())])
            .expect("a safe basename")
            .to_bytes()
    }

    struct Scratch {
        path: PathBuf,
    }

    impl Scratch {
        fn new() -> Self {
            static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

            let path = std::env::temp_dir().join(format!(
                "receptacle-store-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
            ));
            fs::create_dir_all(&path).expect("a scratch directory");

            Self { path }
        }

        fn directory(&self) -> PathBuf {
            self.path.join(STORE_DIRECTORY)
        }

        fn store(&self) -> Store {
            Store::in_directory(&self.path)
        }

        fn create_store(&self) {
            fs::create_dir(self.directory()).expect("the store directory");
        }

        fn write(&self, name: &str, contents: &str) {
            fs::write(self.directory().join(name), contents).expect("a store file");
        }

        fn listing(&self) -> Vec<String> {
            let mut names: Vec<String> = fs::read_dir(self.directory())
                .expect("the store directory")
                .map(|entry| {
                    entry
                        .expect("a directory entry")
                        .file_name()
                        .to_string_lossy()
                        .into_owned()
                })
                .collect();
            names.sort();

            names
        }

        /// A store with one indexed entity, ready to load.
        fn healthy(&self) {
            self.create_store();
            self.write(INDEX_BASENAME, &fresh_index());
            self.write("Ab3.json", ENTITY);
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.path);
        }
    }

    #[test]
    fn the_lock_is_exclusive_and_is_released_when_it_is_dropped() {
        let scratch = Scratch::new();
        scratch.create_store();

        let held = scratch.store().lock().expect("the first lock");
        let refusal = scratch
            .store()
            .try_lock()
            .expect_err("the lock is already held");

        assert!(matches!(refusal, StoreError::Locked { .. }), "{refusal}");
        let file = File::open(scratch.store().lock_path()).expect("the lock file");
        FileExt::try_lock_shared(&file).expect_err("the lock admits no reader either");

        drop(held);

        let afterwards = scratch.store().try_lock().expect("the lock is free");
        drop(afterwards);
    }

    #[test]
    fn the_lock_file_is_created_once_and_kept() {
        let scratch = Scratch::new();
        scratch.create_store();

        let held = scratch.store().lock().expect("the lock");
        drop(held);
        let again = scratch.store().lock().expect("the same lock");
        drop(again);

        assert_eq!(scratch.listing(), ["lock"]);
    }

    #[test]
    fn a_store_that_is_not_there_is_refused_rather_than_read_as_empty() {
        let scratch = Scratch::new();

        let error = scratch.store().load().expect_err("there is no store");

        assert!(matches!(error, StoreError::Absent { .. }), "{error}");
        assert!(!scratch.directory().exists(), "the loader created nothing");
    }

    #[test]
    fn the_loader_performs_no_writes() {
        let scratch = Scratch::new();
        scratch.healthy();

        let index_path = scratch.directory().join(INDEX_BASENAME);
        let index_bytes = fs::read(&index_path).expect("the index");
        let before = scratch.listing();

        durable::call_record::take();
        let snapshot = scratch.store().load().expect("a healthy store");
        let calls = durable::call_record::take();

        assert_eq!(snapshot.entities().len(), 1);
        assert!(calls.is_empty(), "load-and-validate wrote: {calls:?}");
        assert_eq!(fs::read(&index_path).expect("the index"), index_bytes);
        assert_eq!(scratch.listing(), before);
    }

    #[test]
    fn a_top_level_manifest_is_not_an_explained_entry() {
        let scratch = Scratch::new();
        scratch.healthy();
        scratch.write(MANIFEST_BASENAME, "{\"format_version\":1}");

        let error = scratch
            .store()
            .load()
            .expect_err("a manifest belongs inside a journal state");

        assert!(
            matches!(error, StoreError::UnexplainedEntry { .. }),
            "{error}"
        );
        assert!(error.to_string().contains(MANIFEST_BASENAME), "{error}");
    }

    #[test]
    fn an_index_less_store_holding_only_its_lock_is_an_empty_store() {
        let scratch = Scratch::new();
        scratch.create_store();
        scratch.write(LOCK_BASENAME, "");

        let snapshot = scratch.store().load().expect("an empty store");

        assert!(snapshot.entities().is_empty());
        assert!(snapshot.index().is_empty());
    }

    #[test]
    fn a_malformed_entity_file_is_refused_rather_than_repaired() {
        let scratch = Scratch::new();
        scratch.create_store();
        scratch.write(INDEX_BASENAME, &fresh_index());
        scratch.write("Ab3.json", "{\"id\":");

        let error = scratch.store().load().expect_err("the file is torn");

        assert!(matches!(error, StoreError::Corrupt { .. }), "{error}");
        assert!(error.to_string().contains("Ab3.json"), "{error}");
    }

    /// A command whose recomputation only observes the seam around it.
    struct Probe<'a> {
        store: &'a Store,
        creates: bool,
        write_set: WriteSet,
        /// Whether the store's lock was held each time recompute ran.
        lock_held: RefCell<Vec<bool>>,
        /// The entity count recompute saw, once per pass.
        counts: RefCell<Vec<usize>>,
    }

    impl<'a> Probe<'a> {
        fn new(store: &'a Store, creates: bool, write_set: WriteSet) -> Self {
            Probe {
                store,
                creates,
                write_set,
                lock_held: RefCell::new(Vec::new()),
                counts: RefCell::new(Vec::new()),
            }
        }

        fn probe(&self, snapshot: &Snapshot) -> Computed<usize> {
            self.counts.borrow_mut().push(snapshot.entities().len());
            self.lock_held.borrow_mut().push(matches!(
                self.store.try_lock(),
                Err(StoreError::Locked { .. })
            ));

            Computed {
                write_set: self.write_set.clone(),
                value: snapshot.entities().len(),
            }
        }
    }

    impl Command for Probe<'_> {
        type Value = usize;

        fn creates_store(&self) -> bool {
            self.creates
        }

        fn recompute(&mut self, snapshot: &Snapshot) -> Result<Computed<usize>, Error> {
            Ok(self.probe(snapshot))
        }

        fn prepare_output(&self, value: usize) -> String {
            format!("{value} entities\n")
        }
    }

    fn one_put() -> WriteSet {
        WriteSet {
            put: vec![serde_json::json!({"rec_id": "alpha"})],
            remove: Vec::new(),
        }
    }

    #[test]
    fn a_declaration_with_nothing_to_write_never_creates_the_store() {
        let scratch = Scratch::new();
        let store = scratch.store();
        let mut probe = Probe::new(&store, true, WriteSet::default());

        let output = store.run(&mut probe).expect("no write, no store");

        assert_eq!(output, "0 entities\n");
        assert!(!scratch.directory().exists(), "the store was never created");
        assert_eq!(
            *probe.counts.borrow(),
            [0],
            "one pass, against an empty snapshot"
        );
    }

    #[test]
    fn a_read_against_an_absent_store_is_store_not_found_and_creates_nothing() {
        let scratch = Scratch::new();
        let store = scratch.store();
        let mut probe = Probe::new(&store, false, WriteSet::default());

        let error = store
            .run(&mut probe)
            .expect_err("there is no store to read");

        assert!(
            matches!(error, Error::Store(StoreError::Absent { .. })),
            "{error}"
        );
        assert_eq!(error.exit_code(), 1);
        assert!(!scratch.directory().exists(), "nothing was created");
    }

    #[test]
    fn the_seam_holds_the_lock_from_recovery_through_output_preparation() {
        let scratch = Scratch::new();
        scratch.healthy();
        let store = scratch.store();
        let mut probe = Probe::new(&store, false, WriteSet::default());

        let output = store.run(&mut probe).expect("a read");

        assert_eq!(output, "1 entities\n");
        assert_eq!(
            *probe.counts.borrow(),
            [1],
            "recompute saw the loaded store"
        );
        assert_eq!(*probe.lock_held.borrow(), [true], "the lock covers reads");

        let released = scratch
            .store()
            .try_lock()
            .expect("the seam released the lock");
        drop(released);
    }

    #[test]
    fn recovery_and_commit_happen_under_the_lock() {
        use durable::call_record::{Call, take};

        let scratch = Scratch::new();
        scratch.healthy();
        fs::create_dir(scratch.directory().join(journal::PREPARE_STATE)).expect("a staging state");
        let store = scratch.store();

        take();
        store
            .run(&mut Probe::new(&store, false, one_put()))
            .expect("a write");
        let calls = take();

        assert!(calls.contains(&Call::RemoveDirectory(
            scratch.directory().join(journal::PREPARE_STATE)
        )));
        assert_eq!(calls.first(), Some(&Call::Lock), "{calls:?}");
        assert_eq!(calls.last(), Some(&Call::Unlock), "{calls:?}");
        assert_eq!(
            calls.iter().filter(|call| **call == Call::Unlock).count(),
            1
        );
    }

    #[test]
    fn a_write_set_is_published_as_one_durable_batch() {
        let scratch = Scratch::new();
        scratch.healthy();
        let store = scratch.store();
        let mut probe = Probe::new(&store, false, one_put());

        let output = store.run(&mut probe).expect("the batch commits");

        assert_eq!(output, "1 entities\n");

        let snapshot = store.load().expect("the committed store");
        assert_eq!(
            snapshot.entities()[&Id::new("alpha")],
            serde_json::json!({"rec_id": "alpha"}),
            "the put replaced the stored entity"
        );
        assert_eq!(
            snapshot.index().basename(&Id::new("alpha")),
            Some("Ab3.json"),
            "an existing id keeps its file name"
        );
        assert_eq!(
            scratch.listing(),
            ["Ab3.json", "index.json", "lock"],
            "the journal cleared itself and published nothing else"
        );
    }

    #[cfg(feature = "fault-injection")]
    #[test]
    fn initialisation_reaches_its_own_parent_directory_boundary() {
        use crate::store::fault::{Faults, install, reset};

        let scratch = Scratch::new();
        let store = scratch.store();

        install(Faults::failing_at(Boundary::InitialisationParentSynced));
        let refused = store.initialise();
        reset();

        let error = refused.expect_err("the parent fsync is armed to fail");
        assert!(
            error.to_string().contains("initialisation_parent_synced"),
            "{error}"
        );

        install(Faults::failing_at(Boundary::ParentDirectorySynced));
        let second = store.initialise();
        reset();

        second.expect("initialisation does not use the commit path's fsync");
    }

    /// DEC-004: whoever writes first makes the store directory's own entry durable,
    /// even when an earlier process made the directory and died.
    #[test]
    fn the_first_commit_syncs_the_parent_and_later_ones_do_not() {
        use durable::call_record::{Call, take};

        let scratch = Scratch::new();
        let store = scratch.store();
        fs::create_dir(scratch.directory()).expect("a store directory nobody synced");
        let parent = Call::SyncDirectory(store.root.clone());
        let write = || {
            take();
            store
                .run(&mut Probe::new(&store, true, one_put()))
                .expect("a write");
            take()
        };

        assert_eq!(write()[..2], [Call::Lock, parent.clone()]);
        assert!(!write().contains(&parent));
    }

    #[test]
    fn a_first_declaration_initialises_the_store_and_publishes_its_first_index() {
        let scratch = Scratch::new();
        let store = scratch.store();
        let mut probe = Probe::new(&store, true, one_put());

        let output = store.run(&mut probe).expect("the first batch commits");

        assert_eq!(output, "0 entities\n");

        let snapshot = store.load().expect("the committed store");
        assert_eq!(snapshot.entities().len(), 1);
        let basename = snapshot
            .index()
            .basename(&Id::new("alpha"))
            .expect("an indexed entity")
            .to_owned();
        assert_eq!(basename, "alpha.json");

        let mut expected = vec![
            basename,
            INDEX_BASENAME.to_owned(),
            LOCK_BASENAME.to_owned(),
        ];
        expected.sort();
        assert_eq!(scratch.listing(), expected);
        assert_eq!(
            *probe.counts.borrow(),
            [0, 0],
            "the pre-check ran against an empty snapshot, the authoritative pass after"
        );
        assert_eq!(
            *probe.lock_held.borrow(),
            [false, true],
            "the pre-check runs without a lock, the authoritative pass under it"
        );
    }

    #[test]
    fn initialisation_creates_the_store_directory_and_no_index() {
        let scratch = Scratch::new();
        let store = scratch.store();

        store.initialise().expect("the store directory");

        assert!(scratch.directory().is_dir());
        assert_eq!(
            scratch.listing(),
            Vec::<String>::new(),
            "initialisation publishes nothing; the first commit stages the index"
        );
    }
}
