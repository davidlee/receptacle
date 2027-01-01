//! The integration tests' one harness: a self-removing scratch directory, and the
//! one way to run the binary in it (CHR-007).
//!
//! Each test file is its own crate and compiles this module with `mod common;`,
//! using whichever part it needs, hence the `dead_code` allowance. A file adds
//! its own fixtures as an `impl Scratch` block beside its tests.
#![allow(dead_code)]

use std::ffi::{OsStr, OsString};
use std::fs;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use std::collections::{BTreeMap, BTreeSet};

use receptacle::cli::{self, Invocation};
use receptacle::entity::{Entities, Form, serialise};
use receptacle::id::Id;
use receptacle::select::select;
use receptacle::spec;
use receptacle::store::index::Index;
use receptacle::store::{INDEX_BASENAME, LOCK_BASENAME, Store};
use receptacle::timestamp::parse_cutoff;
use serde_json::{Value, json};

/// A scratch working directory holding at most one store, removed when dropped.
pub struct Scratch {
    path: PathBuf,
}

impl Scratch {
    /// A fresh directory named for the test file, the process and a counter.
    ///
    /// Canonicalized, because the binary reports resolved paths and macOS's temp
    /// dir sits behind a symlink (`/var` -> `/private/var`; STD-003).
    pub fn new() -> Self {
        Self::under(&std::env::temp_dir())
    }

    /// As [`Scratch::new`], in a parent directory of the fixture's choosing.
    pub fn under(parent: &Path) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);

        let path = parent.join(format!(
            "receptacle-{}-{}-{}",
            env!("CARGO_CRATE_NAME"),
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&path).expect("a scratch directory");
        let path = path.canonicalize().expect("a resolvable scratch directory");

        Self { path }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The `.receptacle` directory a store in this scratch lives in.
    pub fn store_dir(&self) -> PathBuf {
        self.path.join(".receptacle")
    }

    /// The store in this scratch, opened through the library.
    pub fn store(&self) -> Store {
        Store::in_directory(&self.path)
    }

    pub fn has_store(&self) -> bool {
        self.store_dir().is_dir()
    }

    /// Every entry under `.receptacle/`, sorted; none when there is no store.
    pub fn store_entries(&self) -> Vec<String> {
        listing(&self.store_dir())
    }

    /// Every entry under `.receptacle/`, keyed by its relative path, with its
    /// bytes; empty when there is no store.
    pub fn tree(&self) -> BTreeMap<String, Vec<u8>> {
        fn walk(directory: &Path, prefix: &str, into: &mut BTreeMap<String, Vec<u8>>) {
            for name in listing(directory) {
                let path = directory.join(&name);
                let key = format!("{prefix}{name}");

                if path.is_dir() {
                    walk(&path, &format!("{key}/"), into);
                } else {
                    into.insert(key, fs::read(&path).expect("a store entry"));
                }
            }
        }

        let mut into = BTreeMap::new();
        walk(&self.store_dir(), "", &mut into);

        into
    }

    /// The `$HOME` every run sees. Not created: a fixture that needs a layer
    /// under it creates that layer.
    pub fn home(&self) -> PathBuf {
        self.path.join("home")
    }

    /// The `$XDG_CONFIG_HOME` every run sees, likewise not created.
    pub fn config_home(&self) -> PathBuf {
        self.path.join("config-home")
    }

    /// The binary, ready to run in `cwd`, with its streams piped.
    ///
    /// Both layer roots are set and neither is removed: `HOME` and
    /// `XDG_CONFIG_HOME` unset would not mean "no user layer", because
    /// `std::env::home_dir()` falls back to the passwd entry and the binary would
    /// then read the developer's own sets. This is the only place a run's
    /// environment is spelled.
    pub fn command(&self, cwd: &Path) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_receptacle"));
        command
            .current_dir(cwd)
            .env("HOME", self.home())
            .env("XDG_CONFIG_HOME", self.config_home())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        command
    }

    /// Runs the binary in `cwd` to completion, with `stdin` if a fixture
    /// supplies one.
    ///
    /// A binary that exits without reading its stdin closes the pipe, perhaps
    /// before the write. That is its right, so only other write errors panic.
    pub fn run_in<A: AsRef<OsStr>>(&self, cwd: &Path, arguments: &[A], stdin: Option<&str>) -> Ran {
        let mut child = self
            .command(cwd)
            .args(arguments)
            .spawn()
            .expect("the binary starts");

        if let Some(text) = stdin {
            let written = child
                .stdin
                .as_mut()
                .expect("piped stdin")
                .write_all(text.as_bytes());

            match written {
                Err(error) if error.kind() == ErrorKind::BrokenPipe => {}
                other => other.expect("stdin accepts the fixture"),
            }
        }

        let output = child.wait_with_output().expect("the binary exits");

        Ran {
            code: output.status.code().expect("a normal exit"),
            stdout: String::from_utf8(output.stdout).expect("UTF-8 stdout"),
            stderr: String::from_utf8(output.stderr).expect("UTF-8 stderr"),
        }
    }

    /// Runs the binary in `cwd` with no stdin fixture at all.
    pub fn receptacle_in<A: AsRef<OsStr>>(&self, cwd: &Path, arguments: &[A]) -> Ran {
        self.run_in(cwd, arguments, None)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

/// Runs the binary in `scratch`'s root, with `stdin` if a fixture supplies one.
pub fn run<A: AsRef<OsStr>>(scratch: &Scratch, arguments: &[A], stdin: Option<&str>) -> Ran {
    scratch.run_in(scratch.path(), arguments, stdin)
}

/// Runs the binary in `scratch`'s root with no stdin fixture at all.
pub fn receptacle<A: AsRef<OsStr>>(scratch: &Scratch, arguments: &[A]) -> Ran {
    run(scratch, arguments, None)
}

/// One invocation of the binary, as a caller sees it.
pub struct Ran {
    pub code: i32,
    pub stdout: String,
    pub stderr: String,
}

impl Ran {
    pub fn json(&self) -> Value {
        serde_json::from_str(&self.stdout)
            .unwrap_or_else(|error| panic!("stdout is one JSON value ({error}): {:?}", self.stdout))
    }

    /// A successful machine command: one compact JSON line on stdout, exit 0,
    /// nothing on stderr.
    pub fn assert_one_json_line(&self, what: &str) {
        assert_eq!(self.code, 0, "{what}: {}", self.stderr);
        assert!(self.stderr.is_empty(), "{what}: {}", self.stderr);
        assert!(self.stdout.ends_with('\n'), "{what}: {:?}", self.stdout);
        assert_eq!(
            self.stdout.matches('\n').count(),
            1,
            "{what} is one compact line: {:?}",
            self.stdout
        );
        self.json();
    }
}

/// Runs one request against `store` exactly as the binary does, through
/// [`cli::parse`] and then [`Request::run`](cli::Request::run) with `now` for
/// its clock, and returns the bytes the shell would write.
pub fn run_request(store: &Store, now: &dyn Fn() -> SystemTime, arguments: &[&str]) -> String {
    let arguments: Vec<OsString> = arguments.iter().map(OsString::from).collect();
    let mut stdin: &[u8] = b"";

    let invocation = cli::parse(&arguments, false, &mut stdin)
        .unwrap_or_else(|error| panic!("{arguments:?} is a valid request: {error}"))
        .invocation;

    match invocation {
        Invocation::Request(request) => request
            .run(store, now)
            .unwrap_or_else(|error| panic!("{arguments:?} runs: {error}")),
        _ => panic!("{arguments:?} is a request, not a bare answer"),
    }
}

/// A clock stopped `seconds` after the epoch.
pub fn clock_at(seconds: u64) -> impl Fn() -> SystemTime {
    move || UNIX_EPOCH + Duration::from_secs(seconds)
}

/// Every entry in `directory`, sorted; none when it does not exist.
pub fn listing(directory: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(directory)
        .map(|entries| {
            entries
                .map(|entry| {
                    entry
                        .expect("a directory entry")
                        .file_name()
                        .to_string_lossy()
                        .into_owned()
                })
                .collect()
        })
        .unwrap_or_default();
    names.sort();

    names
}

/// An in-memory store of `entities`, keyed by each one's `rec_id`.
pub fn store(entities: &[Value]) -> Entities {
    entities
        .iter()
        .map(|entity| {
            let id = entity["rec_id"]
                .as_str()
                .expect("every fixture names its rec_id");
            (Id::new(id), entity.clone())
        })
        .collect()
}

/// A JSON object's top-level key set, so a conditional member cannot hide.
pub fn keys(value: &Value) -> BTreeSet<&str> {
    value
        .as_object()
        .expect("an object")
        .keys()
        .map(String::as_str)
        .collect()
}

/// A specification the fixture asserts is valid.
pub fn parse(input: Value) -> spec::Spec {
    spec::parse(&input).expect("the fixture specification is valid")
}

/// The ids `specification` selects from `entities`, in result order.
pub fn selected(entities: &[Value], specification: Value) -> Vec<String> {
    let store = store(entities);
    let specification = parse(specification);

    select(&store, &specification)
        .expect("a filter is not a sort failure")
        .ids
        .iter()
        .map(|id| id.as_str().to_owned())
        .collect()
}

/// The sentence that refuses `predicate` as a `where`.
pub fn refusal(predicate: Value) -> String {
    spec::parse(&json!({ "where": predicate }))
        .expect_err("the predicate should have been refused")
        .to_string()
}

/// An entity with an id and a body, and nothing else.
pub fn entity(id: &str, body: &str) -> Value {
    json!({ "rec_id": id, "body": body })
}

/// An entity's file bytes, exactly as the store writes them.
pub fn entity_bytes(value: &Value) -> Vec<u8> {
    serialise(value, Form::File).into_bytes()
}

/// An index's bytes mapping each id to its basename, as the store writes them.
pub fn index_bytes(objects: &[(&str, &str)]) -> Vec<u8> {
    let mut index = Index::empty();

    for (id, basename) in objects {
        index
            .insert(Id::new(*id), (*basename).to_owned())
            .expect("a safe basename");
    }

    index.to_bytes().into_bytes()
}

/// `declare`'s `counts` member, which always carries every status.
pub fn counts(created: usize, unchanged: usize, updated: usize) -> Value {
    json!({"created": created, "unchanged": unchanged, "updated": updated})
}

/// A scratch store holding `entities`.
pub fn stored(entities: Value) -> Scratch {
    let scratch = Scratch::new();
    let declared = receptacle(&scratch, &["declare", &entities.to_string()]);
    assert_eq!(declared.code, 0, "{}", declared.stderr);

    scratch
}

/// A scratch store holding `entities` exactly as given, written straight to
/// disk, so a fixture can hold what no command will write.
pub fn hand_built(entities: Value) -> Scratch {
    let scratch = Scratch::new();
    let directory = scratch.store_dir();
    let write = |basename: &str, bytes: &[u8]| {
        fs::write(directory.join(basename), bytes).expect("a store entry");
    };
    fs::create_dir_all(&directory).expect("the store directory");
    write(LOCK_BASENAME, b"");

    let entities = entities.as_array().expect("an array of entities");
    let basenames: Vec<String> = (0..entities.len()).map(|n| format!("{n}.json")).collect();
    let mut objects = Vec::new();

    for (entity, basename) in entities.iter().zip(&basenames) {
        write(basename, &entity_bytes(entity));
        let id = entity["rec_id"]
            .as_str()
            .expect("every fixture names its rec_id");
        objects.push((id, basename.as_str()));
    }

    write(INDEX_BASENAME, &index_bytes(&objects));

    scratch
}

/// Removes the time `name` from `entity`, for a time a test cannot know because
/// a subprocess read the real clock. Panics unless it is there and has the
/// recorded shape, which is that of a full cutoff.
pub fn take_time(entity: &mut Value, name: &str) -> String {
    let taken = entity
        .as_object_mut()
        .and_then(|fields| fields.remove(name));
    let Some(Value::String(time)) = taken else {
        panic!("{name} holds a time: {taken:?} beside {entity}");
    };
    assert_eq!(parse_cutoff(&time).as_ref(), Some(&time), "{name}");

    time
}

/// One field of one stored entity, read back through the binary.
pub fn field(scratch: &Scratch, id: &str, name: &str) -> Value {
    receptacle(scratch, &["get", id]).json()["objects"][0][name].clone()
}

/// A refusal: exit 2, nothing on stdout, and entity `a` as it was.
pub fn assert_refused(scratch: &Scratch, arguments: &[&str], sentence: &str) {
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
