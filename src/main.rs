//! The `receptacle` binary: route a command line, then write what the library returns.

#![forbid(unsafe_code)]

use std::ffi::OsString;
use std::io::{self, IsTerminal, Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::SystemTime;

use receptacle::cli::{self, CommandLine, Invocation};
use receptacle::conventions::{self, Roots, project_root, user_root};
use receptacle::error::{Error, Reject, STORE_FAILURE, SUCCESS, StoreError};
use receptacle::store::Store;

fn main() -> ExitCode {
    let arguments: Vec<OsString> = std::env::args_os().skip(1).collect();
    let stdin_is_terminal = io::stdin().is_terminal();
    let mut stdin = io::stdin().lock();
    let rendered = dispatch(
        &arguments,
        stdin_is_terminal,
        &mut stdin,
        &roots,
        &SystemTime::now,
    );

    let mut stdout = io::stdout().lock();
    let mut stderr = io::stderr().lock();

    ExitCode::from(emit(&mut stdout, &mut stderr, rendered))
}

/// Write what the invocation produced, and answer with the code the process exits
/// with.
///
/// The bytes were prepared in full, final newline included: the shell never adds
/// one of its own (§5.3). They are written *fallibly* — a reader
/// that closes the pipe (`receptacle query | head -1`) is ordinary use, and must not
/// panic the process out of the brief's 0/1/2 exit table — and a response that
/// could not be delivered exits with the failure code, never success. The closed
/// pipe itself is not worth a diagnostic; anything else is.
fn emit(stdout: &mut dyn Write, stderr: &mut dyn Write, rendered: Rendered) -> u8 {
    if let Err(error) = stdout
        .write_all(rendered.stdout.as_bytes())
        .and_then(|()| stdout.flush())
    {
        if error.kind() != io::ErrorKind::BrokenPipe {
            let _ = writeln!(stderr, "receptacle: failed to write output: {error}");
        }

        return STORE_FAILURE;
    }

    let _ = stderr.write_all(rendered.stderr.as_bytes());

    rendered.exit
}

/// Everything one invocation writes, and the code it exits with.
struct Rendered {
    stdout: String,
    stderr: String,
    exit: u8,
}

/// Run the command line, and reduce either outcome to what the process emits.
///
/// A failure never carries a partial success envelope: the rejection path fills
/// `stderr` only, so "no success envelope on failure" is structural.
///
/// How the roots are found arrives as a parameter and is never decided here:
/// this is the function every in-process test calls, so roots found here would
/// be found in the developer's real `$HOME` (RV-029 F-3, DEC-032). The clock
/// arrives the same way, so those tests choose the time (DEC-053).
fn dispatch(
    arguments: &[OsString],
    stdin_is_terminal: bool,
    stdin: &mut dyn Read,
    roots: &dyn Fn(&Path) -> Roots,
    now: &dyn Fn() -> SystemTime,
) -> Rendered {
    match execute(arguments, stdin_is_terminal, stdin, roots, now) {
        Ok(stdout) => Rendered {
            stdout,
            stderr: String::new(),
            exit: SUCCESS,
        },
        Err(error) => Rendered {
            stdout: String::new(),
            stderr: diagnostic(&error),
            exit: error.exit_code(),
        },
    }
}

/// Route the invocation, and answer it.
///
/// Only the [`Request`] arm constructs a [`Store`]: `--help`, `--version`,
/// `learn`, `conventions` and `mint` are answered on a call chain that never
/// creates, locks or recovers a store (DEC-004, VA-1). Only `conventions` finds roots.
///
/// A start directory the operating system will not report falls back to `.`
/// for the conventions walk: it then starts at the process's own directory
/// instead of failing, and the one place the start is genuinely needed — the
/// store root (DEC-004) — still refuses with the filesystem's own reason.
fn execute(
    arguments: &[OsString],
    stdin_is_terminal: bool,
    stdin: &mut dyn Read,
    roots: &dyn Fn(&Path) -> Roots,
    now: &dyn Fn() -> SystemTime,
) -> Result<String, Error> {
    let CommandLine {
        directory,
        invocation,
    } = cli::parse(arguments, stdin_is_terminal, stdin)?;
    let start = start_directory(directory);

    match invocation {
        Invocation::Help(text) | Invocation::Version(text) => Ok(text),
        Invocation::Learn(text) => Ok(text.to_owned()),
        Invocation::Conventions(ask) => conventions::answer(
            &roots(start.as_deref().unwrap_or(Path::new("."))),
            "conventions",
            ask,
        ),
        Invocation::Mint(count) => Ok(cli::mint(count)),
        Invocation::Request(request) => request.run(&Store::in_directory(start?), now),
    }
}

/// The layer roots an invocation started in `start` reads its sets from.
///
/// This is the only place the binary reads the environment for the layers: the
/// project root is searched for from `start`, and the user root is
/// `XDG_CONFIG_HOME` when the process has one, else the home
/// `std::env::home_dir()` reports. Everything below takes the result as a
/// parameter, so no function deeper in the call chain reads a developer's
/// `~/.config/receptacle` and the in-process tests pass their own (DEC-032). No root is
/// spelled here: [`Roots::under`] joins the project layer's segment, and
/// [`user_root`] returns the user layer whole.
fn roots(start: &Path) -> Roots {
    Roots::under(
        project_root(start),
        user_root(
            std::env::var_os("XDG_CONFIG_HOME")
                .map(PathBuf::from)
                .as_deref(),
            std::env::home_dir().as_deref(),
        ),
    )
}

/// The directory receptacle acts as if it was started in: `-C`'s, joined to the
/// current directory when relative, else the current directory itself.
///
/// The store lives beside it, and is never searched for in a parent (DEC-004).
/// It is absolute, so a refusal names a whole path and the conventions walk can
/// climb above a relative `-C`.
fn start_directory(directory: Option<PathBuf>) -> Result<PathBuf, StoreError> {
    match directory {
        Some(directory) if directory.is_absolute() => Ok(directory),
        Some(directory) => Ok(current_directory()?.join(directory)),
        None => current_directory(),
    }
}

/// The process's own current directory.
fn current_directory() -> Result<PathBuf, StoreError> {
    std::env::current_dir().map_err(|source| StoreError::FileSystem {
        step: "current_directory",
        path: PathBuf::from("."),
        source,
    })
}

/// What goes on stderr: a rejection, a rejection with the usage it needs, or
/// clap's own rendered diagnostic.
fn diagnostic(error: &Error) -> String {
    match error {
        Error::Reject(Reject::InvalidUsage { message }) => message.clone(),
        Error::Reject(Reject::MissingInput) => {
            format!("receptacle: {error}\n\n{}", cli::usage())
        }
        _ => format!("receptacle: {error}\n"),
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::collections::BTreeMap;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{Duration, UNIX_EPOCH};

    use receptacle::learn;
    use serde_json::json;

    use super::*;

    fn dispatch_of(arguments: &[&str]) -> Rendered {
        let arguments: Vec<OsString> = arguments.iter().map(OsString::from).collect();
        let mut stdin: &[u8] = b"";

        dispatch(&arguments, false, &mut stdin, &no_layer_roots, &no_clock)
    }

    /// The clock of a test whose invocation records no time.
    fn no_clock() -> SystemTime {
        panic!("only a writer reads the clock")
    }

    /// The roots every in-process test stands the binary in: a project layer under
    /// the temporary directory that no fixture here creates, and no user layer.
    ///
    /// No in-process test may read `$HOME` or `$XDG_CONFIG_HOME`: roots computed
    /// from the environment would make these assertions depend on the machine
    /// running them, and would read a developer's own sets (DEC-032).
    fn no_layer_roots(_start: &Path) -> Roots {
        Roots::under(
            std::env::temp_dir().join("receptacle-in-process-no-layer"),
            None,
        )
    }

    /// The first second of the year 10000, which no recorded time can hold.
    fn year_10000() -> SystemTime {
        UNIX_EPOCH
            .checked_add(Duration::from_secs(253_402_300_800))
            .expect("the platform represents the instant")
    }

    /// 2026-12-29T00:00:00Z.
    fn midnight_2026_12_29() -> SystemTime {
        UNIX_EPOCH + Duration::from_secs(1_798_502_400)
    }

    /// A working directory of its own for `-C`, removed when dropped.
    struct Workdir(PathBuf);

    impl Workdir {
        fn new() -> Self {
            static NEXT: AtomicU64 = AtomicU64::new(0);

            let path = std::env::temp_dir().join(format!(
                "receptacle-main-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            std::fs::create_dir_all(&path).expect("a working directory");

            Self(path)
        }

        fn dispatch(&self, arguments: &[&str], now: &dyn Fn() -> SystemTime) -> Rendered {
            let arguments: Vec<OsString> = [OsString::from("-C"), self.0.clone().into()]
                .into_iter()
                .chain(arguments.iter().map(OsString::from))
                .collect();
            let mut stdin: &[u8] = b"";

            dispatch(&arguments, false, &mut stdin, &no_layer_roots, now)
        }

        fn has_store(&self) -> bool {
            self.0.join(".receptacle").exists()
        }

        /// Every store file's bytes, by name. Between commands the store holds
        /// files only.
        fn files(&self) -> BTreeMap<OsString, Vec<u8>> {
            std::fs::read_dir(self.0.join(".receptacle"))
                .expect("a store")
                .map(|entry| {
                    let entry = entry.expect("a directory entry");
                    let bytes = std::fs::read(entry.path()).expect("a store file");

                    (entry.file_name(), bytes)
                })
                .collect()
        }
    }

    impl Drop for Workdir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn a_first_write_reads_the_clock_once() {
        let workdir = Workdir::new();
        let readings = Cell::new(0);
        // A second reading would be a second later.
        let counting = || {
            let instant = midnight_2026_12_29() + Duration::from_secs(readings.get());
            readings.set(readings.get() + 1);

            instant
        };
        assert!(!workdir.has_store(), "so the empty-store precheck runs");

        let rendered = workdir.dispatch(
            &["declare", r#"[{"rec_id":"a","n":1},{"rec_id":"b","n":2}]"#],
            &counting,
        );

        assert_eq!(rendered.exit, 0, "{}", rendered.stderr);
        assert!(workdir.has_store(), "so the locked pass ran too");
        assert_eq!(readings.get(), 1);
        let snapshot = Store::in_directory(&workdir.0).load().expect("loads");
        for (id, n) in [("a", 1), ("b", 2)] {
            assert_eq!(
                snapshot.entities()[id],
                json!({
                    "rec_id": id,
                    "n": n,
                    "rec_created": "2026-12-29T00:00:00Z",
                    "rec_updated": "2026-12-29T00:00:00Z",
                })
            );
        }
    }

    #[test]
    fn an_unrepresentable_clock_exits_one_and_writes_nothing() {
        let workdir = Workdir::new();
        let edit = ["declare", r#"{"rec_id":"a","n":2}"#];
        let refused = |rendered: Rendered| {
            assert_eq!(rendered.exit, 1, "{}", rendered.stderr);
            assert_eq!(rendered.stdout, "");
            assert_eq!(
                rendered.stderr,
                "receptacle: the system clock is outside the years 0000 to 9999 that can be \
                 recorded, and nothing was written\n"
            );
        };

        refused(workdir.dispatch(&edit, &year_10000));
        assert!(!workdir.has_store());

        let created = workdir.dispatch(
            &["declare", r#"{"rec_id":"a","n":1}"#],
            &midnight_2026_12_29,
        );
        assert_eq!(created.exit, 0, "{}", created.stderr);
        let before = workdir.files();

        refused(workdir.dispatch(&edit, &year_10000));
        assert_eq!(workdir.files(), before);

        // The control: what the caller typed is still refused as their mistake,
        // and before any clock reading.
        let bad_cutoff = workdir.dispatch(&["q", "--since", "yesterday"], &year_10000);
        assert_eq!(bad_cutoff.exit, 2, "{}", bad_cutoff.stderr);
    }

    #[test]
    fn reads_and_deletion_never_read_the_clock() {
        let workdir = Workdir::new();
        let created = workdir.dispatch(
            &["declare", r#"{"rec_id":"a","n":1}"#],
            &midnight_2026_12_29,
        );
        assert_eq!(created.exit, 0, "{}", created.stderr);

        for arguments in [
            &["get", "a"][..],
            &["get", "a", "--field", "n"],
            &["q"],
            &["query", "{}"],
            &["r"],
            &["render", "{}"],
            &["delete", "a"],
        ] {
            let rendered = workdir.dispatch(arguments, &no_clock);

            assert_eq!(rendered.exit, 0, "{arguments:?}: {}", rendered.stderr);
        }
    }

    #[test]
    fn help_prints_the_grammar_on_stdout_and_succeeds() {
        let rendered = dispatch_of(&["--help"]);

        assert_eq!(rendered.exit, 0);
        for named in [
            "Usage: receptacle",
            "declare",
            "mint",
            "append",
            "replace",
            "get",
            "delete",
            "query",
            "render",
            "learn",
            "conventions",
        ] {
            assert!(rendered.stdout.contains(named), "{}", rendered.stdout);
        }
        assert!(rendered.stderr.is_empty(), "{}", rendered.stderr);

        // EX-6: the verb list names `r` on a line of its own. A bare
        // `contains("r")` is vacuous, so the assertion is line-anchored.
        assert!(
            rendered
                .stdout
                .lines()
                .any(|line| line.split_whitespace().next() == Some("r")),
            "the verb list names r on a line of its own: {}",
            rendered.stdout
        );
    }

    #[test]
    fn version_prints_the_crate_version_on_stdout_and_succeeds() {
        let rendered = dispatch_of(&["--version"]);

        assert_eq!(rendered.exit, 0);
        assert_eq!(
            rendered.stdout,
            concat!("receptacle ", env!("CARGO_PKG_VERSION"), "\n")
        );
        assert!(rendered.stderr.is_empty(), "{}", rendered.stderr);
    }

    #[test]
    fn learn_prints_the_embedded_guide_ending_in_exactly_one_newline() {
        let rendered = dispatch_of(&["learn"]);

        assert_eq!(rendered.exit, 0);
        assert_eq!(rendered.stdout, learn::GUIDE);
        assert!(rendered.stdout.ends_with('\n'), "{}", rendered.stdout);
        assert!(!rendered.stdout.ends_with("\n\n"), "{}", rendered.stdout);
        assert!(rendered.stderr.is_empty(), "{}", rendered.stderr);
    }

    #[test]
    fn no_command_is_rejected_with_exit_two_and_nothing_on_stdout() {
        let rendered = dispatch_of(&[]);

        assert_eq!(rendered.exit, 2);
        assert_eq!(rendered.stdout, "");
        assert_eq!(rendered.stderr, "receptacle: no command given\n");
    }

    #[test]
    fn an_unknown_command_is_rejected_by_name_with_exit_two_and_nothing_on_stdout() {
        let rendered = dispatch_of(&["frobnicate"]);

        assert_eq!(rendered.exit, 2);
        assert_eq!(rendered.stdout, "");
        assert!(
            rendered.stderr.contains("frobnicate"),
            "{}",
            rendered.stderr
        );
    }

    #[test]
    fn a_missing_operand_on_a_terminal_prints_the_usage_after_the_diagnostic() {
        let arguments: Vec<OsString> = ["declare"].iter().map(OsString::from).collect();
        let mut stdin: &[u8] = b"{\"id\":\"a\"}";

        let rendered = dispatch(&arguments, true, &mut stdin, &no_layer_roots, &no_clock);

        assert_eq!(rendered.exit, 2);
        assert_eq!(rendered.stdout, "");
        assert!(rendered.stderr.contains("no input"), "{}", rendered.stderr);
        assert!(
            rendered.stderr.contains("Usage: receptacle"),
            "{}",
            rendered.stderr
        );
    }

    /// A writer that fails every write with `kind`.
    struct Failing(std::io::ErrorKind);

    impl std::io::Write for Failing {
        fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
            Err(std::io::Error::new(self.0, "the reader went away"))
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    fn rendered() -> Rendered {
        Rendered {
            stdout: "{}\n".to_owned(),
            stderr: String::new(),
            exit: 0,
        }
    }

    #[test]
    fn a_closed_stdout_exits_one_rather_than_panicking_and_says_nothing() {
        let mut stderr = Vec::new();

        let exit = emit(
            &mut Failing(std::io::ErrorKind::BrokenPipe),
            &mut stderr,
            rendered(),
        );

        assert_eq!(exit, 1);
        assert!(
            stderr.is_empty(),
            "a reader that closed the pipe is ordinary use: {}",
            String::from_utf8_lossy(&stderr)
        );
    }

    #[test]
    fn any_other_output_failure_exits_one_and_is_reported_on_stderr() {
        let mut stderr = Vec::new();

        let exit = emit(
            &mut Failing(std::io::ErrorKind::StorageFull),
            &mut stderr,
            rendered(),
        );

        assert_eq!(exit, 1);
        assert!(
            String::from_utf8_lossy(&stderr).contains("failed to write output"),
            "{}",
            String::from_utf8_lossy(&stderr)
        );
    }

    #[test]
    fn a_delivered_response_keeps_its_own_exit_code_and_writes_its_diagnostic() {
        let mut stdout = Vec::new();
        let mut stderr = Vec::new();
        let failure = Rendered {
            stdout: String::new(),
            stderr: "receptacle: no command given\n".to_owned(),
            exit: 2,
        };

        let exit = emit(&mut stdout, &mut stderr, failure);

        assert_eq!(exit, 2);
        assert!(stdout.is_empty(), "a failure carries no success envelope");
        assert_eq!(stderr, b"receptacle: no command given\n");
    }
}
