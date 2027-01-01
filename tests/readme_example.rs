//! The README's transcripts, executed (PHASE-01 EX-11, extended by PHASE-07
//! VT-2; an earlier header named a PHASE-08 that was never planned).
//!
//! Every `console` block in `README.md`, `docs/cli.md` and the pages of
//! `docs/use-cases/` is a transcript, and every one is run. A use-case page is one
//! transcript from its `# ` title down, because its `## ` headings are steps that
//! share a store.
//! A `## ` section's blocks are one continuous transcript, executed in document
//! order in a scratch store of that section's own, so a section can put prose
//! between its steps and still declare, then read back, what it declared.
//! Editing a recorded output without re-running the example fails here.
//!
//! A fence must say exactly `console`. CHR-001 found the README wearing
//! ` ``` console ` — with a space — which no harness matched, so the examples sat
//! green and unexecuted. A fence that means to be `console` and is not is a
//! failure here rather than a block silently skipped.
//!
//! A command may also wrap: while a quote is open, the following console lines
//! are still that command, exactly as a shell reads them. The declaration that
//! writes one small graph is wrapped that way, so the alternative is a harness
//! that cannot run a valid example.
//!
//! **What "matches" means for JSON.** A recorded output that parses as JSON is
//! compared as a parsed value, not as bytes: `render`'s Markdown and the JSON
//! envelopes are both compared structurally, so a reordering that changes no
//! value does not fail here — the byte form of an entity node is pinned where it
//! belongs, in `src/entity.rs` and `tests/cli_contract.rs`. A recorded output
//! beginning `receptacle: ` is a diagnostic: that command must fail, write nothing to
//! stdout, and print exactly that line on stderr.
//!
//! **The README also has to survive publication.** crates.io renders it against
//! its own paths, so a relative link is dead on the published page; one test here
//! requires every link target to be absolute.

use std::io::Write;
use std::process::{Command, Stdio};

use serde_json::{Value, json};

use receptacle::learn::{
    EXAMPLE_FILTER, EXAMPLE_FILTER_Q, EXAMPLE_FOLLOW_Q, EXAMPLE_KEEP_Q, EXAMPLE_TRAVERSE_Q,
};

mod common;
use common::{Scratch, receptacle};

const README: &str = concat!(
    include_str!("../README.md"),
    "\n",
    include_str!("../docs/cli.md")
);

/// The use-case pages the README links to. Each is one walk-through from an empty
/// store, so a page is one transcript: see [`transcripts_under`].
const USE_CASES: [&str; 8] = [
    include_str!("../docs/use-cases/write-a-document.md"),
    include_str!("../docs/use-cases/keep-a-decision-log.md"),
    include_str!("../docs/use-cases/hand-work-over.md"),
    include_str!("../docs/use-cases/run-a-design-interview.md"),
    include_str!("../docs/use-cases/keep-a-review-ledger.md"),
    include_str!("../docs/use-cases/record-research-findings.md"),
    include_str!("../docs/use-cases/trace-a-finding.md"),
    CONCEPT_MAP,
];

/// The one use-case page that prints programs as well as commands: see
/// [`the_concept_map_exporters_print_what_the_page_records`].
const CONCEPT_MAP: &str = include_str!("../docs/use-cases/draw-a-concept-map.md");

/// One command of the transcript and the output the README records for it.
struct Step {
    command: String,
    args: Vec<String>,
    output: String,
}

/// One `## ` section's console blocks, in document order, as steps.
struct Transcript {
    heading: String,
    steps: Vec<Step>,
}

/// The README's transcripts: one per `## ` section that carries a `console` block.
fn transcripts(readme: &str) -> Vec<Transcript> {
    transcripts_under(readme, "## ")
}

/// Every transcript this file executes: the README's sections, then one per
/// use-case page.
fn every_transcript() -> Vec<Transcript> {
    let pages = USE_CASES
        .iter()
        .flat_map(|page| transcripts_under(page, "# "));

    transcripts(README).into_iter().chain(pages).collect()
}

/// One transcript per heading that opens with `marker` and carries a `console`
/// block. The marker is the scope: `## ` for a document of independent sections,
/// `# ` for a page that is one walk-through.
fn transcripts_under(readme: &str, marker: &str) -> Vec<Transcript> {
    let mut transcripts: Vec<Transcript> = Vec::new();
    let mut heading = String::new();
    // The open fence's info string, while one is open.
    let mut fence: Option<String> = None;
    // A command whose quote is still open, while it wraps across console lines.
    let mut continuation: Option<String> = None;

    for line in readme.lines() {
        let trimmed = line.trim();

        // Inside a fence: the closing line, or a line of the console block.
        if let Some(open) = fence.take() {
            if trimmed.starts_with("```") {
                assert!(
                    continuation.is_none(),
                    "a wrapped command closes its quote inside its block: {}",
                    continuation.as_deref().unwrap_or_default()
                );

                continue;
            }

            fence = Some(open.clone());

            if open == "console" {
                let steps = &mut transcripts
                    .last_mut()
                    .expect("a console block opens a transcript")
                    .steps;

                // A command may wrap while a quote is open. A shell accepts a
                // quote that spans newlines, so the harness must too: otherwise
                // `receptacle declare '` reads as a command with unbalanced quotes and
                // its JSON is recorded as the output it is not.
                if let Some(pending) = continuation.take() {
                    let command = format!("{pending}\n{line}");

                    if quotes_balanced(&command) {
                        steps.push(step(&command));
                    } else {
                        continuation = Some(command);
                    }
                } else {
                    match line.strip_prefix("$ ") {
                        Some(command) if quotes_balanced(command) => steps.push(step(command)),
                        Some(command) => continuation = Some(command.to_owned()),
                        None => steps
                            .last_mut()
                            .expect("a console block opens with a command")
                            .output
                            .push_str(&format!("{line}\n")),
                    }
                }
            }

            continue;
        }

        // Opening a fence. A block that means `console` and is not is invisible
        // to this file, which is exactly the defect CHR-001 records, so it fails.
        if trimmed.starts_with("```") {
            // As written after the backticks, untrimmed: ` ```console ` is the one
            // fence this file executes, and ` ``` console ` is the mistake it refuses.
            let info = trimmed.trim_start_matches('`');

            assert!(
                !info.trim_start().starts_with("console") || info == "console",
                "the harness matches the fence exactly ` ```console `, so this block never \
                 runs: {trimmed}"
            );

            if info.trim() == "console" {
                // A section's blocks are one transcript: prose may sit between
                // them, and the store carries over so a later block can read
                // what an earlier one declared.
                let continues_section = transcripts
                    .last()
                    .is_some_and(|transcript| transcript.heading == heading);

                if !continues_section {
                    transcripts.push(Transcript {
                        heading: heading.clone(),
                        steps: Vec::new(),
                    });
                }
            }

            fence = Some(info.to_owned());

            continue;
        }

        if let Some(text) = trimmed.strip_prefix(marker) {
            heading = text.trim().to_owned();
        }
    }

    for transcript in &mut transcripts {
        assert!(
            !transcript.steps.is_empty(),
            "`{marker}{}` carries a console block with commands",
            transcript.heading
        );

        for step in &mut transcript.steps {
            step.output = step.output.trim_end_matches('\n').to_owned();
        }
    }

    transcripts
}

/// One `$ `-prefixed command line, and the output the README records for it.
fn step(command: &str) -> Step {
    let mut args = arguments(command);

    assert_eq!(
        args.first().map(String::as_str),
        Some("receptacle"),
        "the transcript invokes the binary by name: {command}"
    );
    args.remove(0);

    Step {
        command: command.to_owned(),
        args,
        output: String::new(),
    }
}

/// Whether every single quote a command opens is closed again.
fn quotes_balanced(command: &str) -> bool {
    command.matches('\'').count().is_multiple_of(2)
}

/// A shell-ish command line, split into the arguments the binary receives.
///
/// The line may span newlines while a quote is open, so this walks characters,
/// not lines: whitespace outside a quote separates arguments and anything while
/// quoted is content. An unquoted word that begins with `#` starts a comment, which
/// runs to the end of the line and reaches nothing.
fn arguments(command: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut current = String::new();
    let mut quoted = false;
    let mut started = false;

    for character in command.chars() {
        match character {
            '\'' => {
                quoted = !quoted;
                started = true;
            }
            '#' if !quoted && !started => break,
            ' ' | '\t' if !quoted => {
                if started {
                    args.push(std::mem::take(&mut current));
                    started = false;
                }
            }
            other => {
                current.push(other);
                started = true;
            }
        }
    }

    assert!(!quoted, "the command line has balanced quotes: {command}");

    if started {
        args.push(current);
    }

    args
}

#[test]
fn a_trailing_comment_is_not_an_argument() {
    assert_eq!(
        arguments("receptacle r a#b 'c # d' # or shorter"),
        ["receptacle", "r", "a#b", "c # d"]
    );
}

/// A quoted operand may wrap across lines. `README.md` declares one graph that
/// way — a shell accepts a quote that spans newlines, so the harness must too:
/// the continuation lines belong to the command, never to its recorded output.
#[test]
fn a_quoted_command_may_wrap_across_lines() {
    let sample = r#"## Wrapped

```console
$ receptacle declare '
 {"rec_id":"a"}
'
{"ids":["a"]}
```
"#;

    let transcripts = transcripts(sample);
    assert_eq!(transcripts.len(), 1, "one section, one transcript");
    assert_eq!(
        transcripts[0].steps.len(),
        1,
        "a wrapped command is one step, not a command plus output"
    );

    let step = &transcripts[0].steps[0];
    assert_eq!(
        step.args,
        ["declare", "\n {\"rec_id\":\"a\"}\n"],
        "the whole quoted operand reaches the binary as one argument"
    );
    assert_eq!(
        step.output, "{\"ids\":[\"a\"]}",
        "only the line after the closing quote is output"
    );
}

#[test]
fn the_quick_start_creates_and_reads_a_question() {
    let scratch = Scratch::new();
    let page = receptacle(&scratch, &["learn"]);
    let example = page
        .stdout
        .split_once("Try it in an empty directory\n")
        .expect("example")
        .1
        .split_once("\n\n")
        .expect("end of example")
        .0;
    let mut commands = example.lines().filter_map(|line| {
        line.strip_prefix("  receptacle ")
            .map(|_| step(line.trim()))
    });
    let write = commands.next().expect("declare example");
    let read = commands.next().expect("get example");
    assert!(commands.next().is_none());
    let receipt = receptacle(&scratch, &write.args);
    assert_eq!(receipt.code, 0, "{}", receipt.stderr);
    assert_eq!(receipt.json()["counts"]["created"], 1);
    assert_eq!(receipt.json()["missing"], json!([]));
    let title = receptacle(&scratch, &read.args);
    assert_eq!(title.code, 0, "{}", title.stderr);
    assert_eq!(title.stdout, "Which limit?\n");
}

/// One section of the guide as steps: each command, and the result printed below it.
///
/// A command is indented by four spaces and may wrap while a quote is open. Its result
/// is indented further. Commands on consecutive lines are spellings of one request, and
/// share the result below the last of them.
fn guide_steps(section: &str) -> Vec<Step> {
    let text = receptacle::learn::section(section).expect("a section");
    let mut steps: Vec<Step> = Vec::new();
    let mut wrapped: Option<String> = None;
    // Whether the line above is a command or part of its result.
    let mut printing = false;

    for line in text.lines() {
        let command = match wrapped.take() {
            Some(open) => Some(format!("{open}\n{line}")),
            None => line
                .starts_with("    receptacle ")
                .then(|| line.trim().to_owned()),
        };
        if let Some(command) = command {
            if quotes_balanced(&command) {
                steps.push(step(&command));
                printing = true;
            } else {
                wrapped = Some(command);
            }
            continue;
        }
        if !printing {
            continue;
        }

        let step = steps.last_mut().expect("a command above its result");
        if let Some(result) = line.strip_prefix("      ") {
            step.output.push_str(&format!("{result}\n"));
        } else {
            assert!(
                !step.output.is_empty(),
                "`{}` shows no result",
                step.command
            );
            // Markdown holds blank lines, so only text ends a result.
            step.output.push('\n');
            printing = line.is_empty();
        }
    }

    let mut below = String::new();
    for step in steps.iter_mut().rev() {
        if step.output.is_empty() {
            step.output.clone_from(&below);
        }
        step.output.truncate(step.output.trim_end().len());
        assert!(
            !step.output.is_empty(),
            "`{}` shows no result",
            step.command
        );
        below.clone_from(&step.output);
    }

    steps
}

/// Runs a step from the guide and checks the result it shows: some members of a JSON
/// reply, or the whole of any other output.
fn run_guide_step(scratch: &Scratch, step: &Step) -> String {
    let ran = receptacle(scratch, &step.args);
    assert_eq!(ran.code, 0, "`{}`: {}", step.command, ran.stderr);

    if step.output.starts_with('"') {
        let shown: Value = serde_json::from_str(&format!("{{{}}}", step.output))
            .unwrap_or_else(|error| panic!("`{}` shows members ({error})", step.command));
        let reply = ran.json();
        for (member, value) in shown.as_object().expect("an object") {
            assert_eq!(&reply[member], value, "`{}`: {member}", step.command);
        }
    } else {
        assert_eq!(ran.stdout.trim_end(), step.output, "`{}`", step.command);
    }

    ran.stdout
}

/// A store holding the tutorial's graph, made by the commands the tutorial prints.
fn after_the_tutorial() -> Scratch {
    let scratch = Scratch::new();
    for step in guide_steps("examples") {
        run_guide_step(&scratch, &step);
    }

    scratch
}

/// The ids of the entities a query reply returned, in its order.
fn returned_ids(reply: &str) -> Vec<String> {
    let reply: Value = serde_json::from_str(reply).expect("a JSON reply");

    reply["objects"]
        .as_array()
        .expect("objects")
        .iter()
        .map(|object| object["rec_id"].as_str().expect("an id").to_owned())
        .collect()
}

/// IMP-035: the tutorial needs only an empty directory, and the sections that use its
/// graph need only the tutorial.
#[test]
fn the_guides_introductory_examples_print_what_they_show() {
    let scratch = after_the_tutorial();

    for section in [
        "declaring",
        "references",
        "deleting",
        "querying",
        "filtering",
        "searching",
        "reading",
    ] {
        for step in guide_steps(section) {
            // Minted ids differ on every run.
            if !step.command.starts_with("receptacle mint ") {
                run_guide_step(&scratch, &step);
            }
        }
    }
}

/// IMP-037: the section a command's name selects shows one whole reply of that command.
/// The test above checks each against the binary.
#[test]
fn each_json_operation_shows_a_whole_reply_in_its_section() {
    for command in ["declare", "delete", "get", "query", "find"] {
        let spelled = format!("receptacle {command} ");

        assert!(
            guide_steps(command)
                .iter()
                .any(|step| step.command.starts_with(&spelled) && step.output.starts_with('{')),
            "learn {command} shows a whole reply"
        );
    }
}

/// The short form's examples show no results, so a reader who tries one after the
/// tutorial could not tell an empty answer from a mistake.
#[test]
fn the_short_forms_examples_find_something_in_the_tutorials_graph() {
    let scratch = after_the_tutorial();
    let section = receptacle::learn::section("short form").expect("a section");
    let commands: Vec<&str> = section
        .lines()
        .filter(|line| line.starts_with("    receptacle "))
        .map(str::trim)
        .collect();
    assert!(!commands.is_empty(), "the section prints commands");

    for command in commands {
        let ran = receptacle(&scratch, &step(command).args);
        assert_eq!(ran.code, 0, "`{command}`: {}", ran.stderr);
        assert!(!returned_ids(&ran.stdout).is_empty(), "`{command}`");
    }
}

#[test]
fn the_tutorial_starts_with_the_quick_start() {
    let start = receptacle(&Scratch::new(), &["learn"]).stdout;

    for step in &guide_steps("examples")[..2] {
        assert!(
            start.lines().any(|line| line.trim() == step.command),
            "the quick start prints `{}`",
            step.command
        );
    }
    assert!(start.contains("receptacle learn examples"), "{start}");
}

/// What the tutorial's walks are there to show. The results it prints could agree with
/// the binary and still not show it.
#[test]
fn the_tutorials_walks_differ_by_filter_and_by_direction() {
    let scratch = after_the_tutorial();
    let printed: Vec<String> = guide_steps("examples")
        .into_iter()
        .map(|step| step.command)
        .collect();
    let ids = |line: &str| {
        let command = format!("receptacle q {line}");
        assert!(
            printed.contains(&command),
            "the tutorial prints `{command}`"
        );

        returned_ids(&receptacle(&scratch, &step(&command).args).stdout)
    };

    let reached = ids(EXAMPLE_TRAVERSE_Q);
    assert!(reached.contains(&"cluster-mind".to_owned()), "{reached:?}");
    // `q-split` is part of `cluster-mind`, which the filter drops.
    assert_eq!(ids(EXAMPLE_KEEP_Q), ["q-split"]);
    assert_eq!(ids(EXAMPLE_FOLLOW_Q), ["session"]);
}

/// ISS-012: the ids the second call carries are the ones the call above it returned,
/// and the filter drops some of them and not others.
#[test]
fn the_filtering_recipe_carries_the_ids_of_the_reply_above_it() {
    let scratch = after_the_tutorial();
    let steps = guide_steps("filtering");
    let second = steps
        .iter()
        .position(|step| step.command == format!("receptacle q {EXAMPLE_FILTER_Q}"))
        .expect("the second call");
    let ids = |step: &Step| returned_ids(&run_guide_step(&scratch, step));

    let carried = ids(&steps[second - 1]);
    let request: Value = serde_json::from_str(EXAMPLE_FILTER).expect("JSON");
    assert_eq!(request["from"], json!(carried));

    let kept = ids(&steps[second]);
    assert!(!kept.is_empty() && kept.len() < carried.len(), "{kept:?}");
}

/// The commands a subcommand's `--help` prints under `Examples:`, if it has any.
fn help_examples(scratch: &Scratch, command: &str) -> Vec<Step> {
    let help = receptacle(scratch, &[command, "--help"]);
    assert_eq!(help.code, 0, "{command}: {}", help.stderr);

    let examples = help.stdout.split_once("\nExamples:\n");
    examples
        .map_or("", |(_, examples)| examples)
        .lines()
        .take_while(|line| !line.is_empty())
        .map(|line| step(line.trim()))
        .collect()
}

/// Every command the top-level help lists.
fn commands(scratch: &Scratch) -> Vec<String> {
    let help = receptacle(scratch, &["--help"]).stdout;
    let (_, listed) = help.split_once("\nCommands:\n").expect("the commands");

    listed
        .lines()
        .take_while(|line| !line.is_empty())
        .filter_map(|line| line.split_whitespace().next())
        .map(str::to_owned)
        .collect()
}

/// IMP-034: every example in help runs as printed, in the store `declare`'s examples
/// make. A read that answers nothing is a broken example that exits 0, and so is a
/// walk that does not leave its root.
#[test]
fn every_help_example_runs_and_finds_something() {
    let mut without_examples = Vec::new();

    for command in commands(&Scratch::new()) {
        let scratch = Scratch::new();
        let own = help_examples(&scratch, &command);
        if own.is_empty() {
            without_examples.push(command);
            continue;
        }
        let mut steps = Vec::new();
        if command != "declare" {
            steps = help_examples(&scratch, "declare");
        }
        steps.extend(own);

        for step in steps {
            let ran = receptacle(&scratch, &step.args);
            assert_eq!(ran.code, 0, "`{}`: {}", step.command, ran.stderr);
            assert!(!ran.stdout.trim().is_empty(), "`{}`", step.command);

            // The answer, which every walk and `$some` in the examples reaches.
            if step.command.contains("backlinks") || step.command.contains("follow") {
                assert!(
                    ran.stdout.contains("a-100"),
                    "`{}` reaches a-100: {}",
                    step.command,
                    ran.stdout
                );
            }

            let Ok(reply) = serde_json::from_str::<Value>(&ran.stdout) else {
                continue;
            };
            for found in ["objects", "hits", "deleted"] {
                assert_ne!(reply[found], json!([]), "`{}` finds {found}", step.command);
            }
            for lost in ["missing", "dangling"] {
                assert!(
                    reply[lost].as_array().is_none_or(Vec::is_empty),
                    "`{}` leaves {lost}: {}",
                    step.command,
                    ran.stdout
                );
            }
        }
    }

    // `census` takes no arguments, and the other two explain themselves.
    assert_eq!(without_examples, ["census", "learn", "help"]);
}

#[test]
fn every_readme_transcript_runs_and_prints_what_it_records() {
    for transcript in every_transcript() {
        // A section is one continuous transcript in a store of its own: it may
        // declare in one block and read back in the next, and no section sees
        // another's entities.
        let scratch = Scratch::new();

        for step in &transcript.steps {
            let ran = receptacle(&scratch, &step.args);
            let shown = &step.output;

            if shown.starts_with("receptacle: ") {
                assert_ne!(ran.code, 0, "`{}` is shown failing", step.command);
                assert_eq!(ran.stdout, "", "`{}` shows no envelope", step.command);
                assert_eq!(
                    ran.stderr.trim_end(),
                    shown,
                    "`{}` prints the diagnostic the README records",
                    step.command
                );

                continue;
            }

            assert_eq!(ran.code, 0, "`{}`: {}", step.command, ran.stderr);
            assert_eq!(ran.stderr, "", "`{}` is quiet on stderr", step.command);

            match serde_json::from_str::<Value>(shown) {
                Ok(recorded) => {
                    let actual: Value = serde_json::from_str(&ran.stdout).unwrap_or_else(|error| {
                        panic!(
                            "`{}` prints one JSON value ({error}): {:?}",
                            step.command, ran.stdout
                        )
                    });

                    assert_eq!(
                        actual, recorded,
                        "`{}` prints the envelope the README records",
                        step.command
                    );
                }
                // A command recorded with no output prints nothing, not a blank
                // line: an empty listing is how a walk-through shows "none left".
                Err(_) => assert_eq!(
                    ran.stdout,
                    if shown.is_empty() {
                        String::new()
                    } else {
                        format!("{shown}\n")
                    },
                    "`{}` prints exactly the text the README records",
                    step.command
                ),
            }
        }
    }
}

/// crates.io renders the README against its own paths, so a relative link is dead
/// on the published page — which is where a crate's reader arrives first.
#[test]
fn every_readme_link_is_absolute_or_an_anchor() {
    let mut checked = 0;

    for (at, _) in README.match_indices("](") {
        let target = README[at + 2..]
            .split(')')
            .next()
            .unwrap_or_default()
            .split_whitespace()
            .next()
            .unwrap_or_default();

        assert!(
            target.starts_with("https://")
                || target.starts_with("http://")
                || target.starts_with('#'),
            "a relative link does not resolve where this file is published \
             (offset {at}): {target}"
        );

        checked += 1;
    }

    assert!(
        checked >= 2,
        "the README still carries its links: {checked}"
    );
}

/// CHR-001's defect, pinned. The README once wore ` ``` console ` — with a space
/// — and the harness of the day matched nothing, so its examples sat green and
/// unexecuted. A fence that means `console` and is not exactly that is refused
/// here rather than skipped, because a block nobody runs is worse than no block:
/// it occupies the evidence slot.
#[test]
#[should_panic(expected = "the harness matches the fence exactly")]
fn a_console_fence_that_is_not_exactly_console_is_refused() {
    transcripts("## Take a peek\n\n``` console\n$ receptacle learn\n```\n");
}

/// The look the `Take a peek` section needs: prose between the blocks, one store
/// across them, and an output line that begins `## ` — a rendered heading — is
/// not read as the next section's heading.
#[test]
fn a_sections_console_blocks_are_one_transcript() {
    let readme = "\
## Take a peek

```console
$ receptacle declare '{\"rec_id\":\"principles\"}'
{\"ids\":[\"principles\"]}
$ receptacle render '{\"from\":\"principles\"}'
## principles

- one
```

Prose that names no heading.

```console
$ receptacle get principles
{\"objects\":[]}
```

## Next section

```console
$ receptacle learn
the guide
```
";

    let transcripts = transcripts(readme);

    assert_eq!(transcripts.len(), 2, "one transcript per section");
    assert_eq!(transcripts[0].heading, "Take a peek");
    assert_eq!(
        transcripts[0].steps.len(),
        3,
        "both blocks of the section are one transcript, in document order"
    );
    assert_eq!(
        transcripts[0].steps[1].output, "## principles\n\n- one",
        "a rendered heading stays output, not a section"
    );
    assert_eq!(transcripts[1].heading, "Next section");
}

/// A use-case page is one walk-through: its `## ` headings are steps that share a
/// store, so the page's `# ` title is what scopes its transcript.
#[test]
fn a_use_case_pages_steps_are_one_transcript() {
    let page = "\
# Write a document

## Start it

```console
$ receptacle declare '{\"rec_id\":\"report\"}'
{\"ids\":[\"report\"]}
```

## Print it

```console
$ receptacle r report
## report
```
";

    let transcripts = transcripts_under(page, "# ");

    assert_eq!(transcripts.len(), 1, "one transcript per page");
    assert_eq!(transcripts[0].heading, "Write a document");
    assert_eq!(transcripts[0].steps.len(), 2, "every step of the page");
}

// ── the README's diagram ────────────────────────────────────────────────────

/// The bodies of the fences whose info string is exactly `info`, with the `## `
/// heading each sits under. The same heading rule as [`transcripts`], so a
/// diagram and its section's commands can be matched by name.
fn fenced_with_heading(readme: &str, info: &str) -> Vec<(String, String)> {
    let mut found: Vec<(String, String)> = Vec::new();
    let mut heading = String::new();
    let mut open: Option<String> = None;
    let mut body = String::new();

    for line in readme.lines() {
        let trimmed = line.trim();

        if let Some(kind) = open.take() {
            if trimmed.starts_with("```") {
                if kind == info {
                    found.push((heading.clone(), body.clone()));
                }

                continue;
            }

            body.push_str(line);
            body.push('\n');
            open = Some(kind);

            continue;
        }

        if trimmed.starts_with("```") {
            open = Some(trimmed.trim_start_matches('`').to_owned());
            body.clear();

            continue;
        }

        if let Some(text) = trimmed.strip_prefix("## ") {
            heading = text.trim().to_owned();
        }
    }

    found
}

/// Mermaid reads `#` as the start of an entity code, so it is escaped first: the
/// codes this emits would otherwise be escaped again.
fn escaped(label: &str) -> String {
    label.replace('#', "#35;").replace('"', "#quot;")
}

/// An edge label is delimited by `|`, which its quoted sibling tolerates — the
/// reason the exporter needs two escape functions and not one.
fn escaped_pipe(label: &str) -> String {
    escaped(label).replace('|', "#124;")
}

/// The projection the README's `jq` program performs, in Rust: generated symbols
/// in result order, a title for each label, and mermaid's two escape contexts.
///
/// This is the pin; the `jq` block is the illustration. Where `jq` is installed
/// the test runs that program too and requires the two to agree, so a program
/// that stopped drawing what the README says it draws fails here as well.
fn project(envelope: &Value) -> String {
    use std::collections::BTreeMap;

    let objects = envelope["objects"]
        .as_array()
        .unwrap_or_else(|| panic!("an envelope carries objects: {envelope}"));
    let symbol: BTreeMap<&str, String> = objects
        .iter()
        .enumerate()
        .map(|(index, object)| {
            let id = object["rec_id"]
                .as_str()
                .unwrap_or_else(|| panic!("a returned object carries its id: {object}"));

            (id, format!("n{index}"))
        })
        .collect();

    let mut lines = vec!["flowchart LR".to_owned()];

    for object in objects {
        let id = object["rec_id"].as_str().expect("checked above");
        let label = object["title"].as_str().unwrap_or(id);

        lines.push(format!("  {}[\"{}\"]", symbol[id], escaped(label)));
    }

    let edges = envelope["traversal"]["edges"]
        .as_array()
        .unwrap_or_else(|| panic!("a graph envelope carries edges: {envelope}"));

    for edge in edges {
        let field = edge["field"].as_str().expect("an edge names its field");

        lines.push(format!(
            "  {} -->|{}| {}",
            symbol[edge["source"].as_str().expect("an edge names its source")],
            escaped_pipe(field),
            symbol[edge["target"].as_str().expect("an edge names its target")]
        ));
    }

    lines.join("\n")
}

/// The README's own exporter run over `envelope`; `None` when `jq` is not
/// installed, which leaves the diagram pinned but the illustration unrun.
fn readme_exporter(envelope: &Value) -> Option<String> {
    let program = fenced_with_heading(README, "jq")
        .first()
        .expect("the document prints the exporter in a jq block")
        .1
        .clone();

    jq_over(&program, envelope)
}

/// What `jq -r program` prints for `envelope`; `None` when `jq` is not installed.
fn jq_over(program: &str, envelope: &Value) -> Option<String> {
    let started = Command::new("jq")
        .arg("-r")
        .arg(program)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn();
    let mut child = match started {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return None,
        started => started.expect("jq starts"),
    };

    // A program jq cannot compile closes the pipe early; its exit status says so.
    let _ = child
        .stdin
        .take()
        .expect("a piped stdin")
        .write_all(envelope.to_string().as_bytes());

    let output = child.wait_with_output().expect("jq exits");
    assert!(
        output.status.success(),
        "the documented jq program fails: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    Some(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// A diagram is the easiest example in this file to drift, because a wrong one
/// still renders. CHR-001's lesson was that an example nothing executes rots, so
/// the drawing is pinned to the envelope recorded above it rather than to the pen
/// that drew it — and, where `jq` is installed, to the README's program as well.
#[test]
fn the_mermaid_diagram_is_the_projection_of_the_recorded_envelope() {
    let diagrams = fenced_with_heading(README, "mermaid");
    assert_eq!(diagrams.len(), 1, "the README draws one graph");

    let (heading, diagram) = &diagrams[0];
    let section = transcripts(README)
        .into_iter()
        .find(|transcript| &transcript.heading == heading)
        .unwrap_or_else(|| panic!("the diagram's section `{heading}` carries commands"));
    let recorded = section
        .steps
        .last()
        .expect("a transcript has steps")
        .output
        .clone();
    let envelope: Value = serde_json::from_str(&recorded)
        .unwrap_or_else(|_| panic!("the last reply is a graph envelope: {recorded}"));

    let projected = project(&envelope);

    assert_eq!(
        diagram.trim_end(),
        projected,
        "the diagram is the projection of the last reply in its own section"
    );

    if let Some(from_jq) = readme_exporter(&envelope) {
        assert_eq!(
            from_jq.trim_end(),
            projected,
            "the README's jq program and this test's projection have drifted"
        );
    }
}

/// The README's exporter claims *two* escape contexts and its worked example now
/// reaches one of them (`#`). A claim about escaping that no example reaches is a
/// claim nothing checks, so a synthetic envelope reaches all three characters and
/// the README's own program has to agree with the projection about each.
#[test]
fn the_readme_exporter_escapes_both_label_contexts() {
    let envelope = json!({
        "objects": [
            {"rec_id": "a", "title": "A \"quoted\" #1"},
            {"rec_id": "b"}
        ],
        "traversal": {"edges": [{"field": "x|y", "source": "a", "target": "b"}]}
    });

    let projected = project(&envelope);

    assert!(
        projected.contains(r#"n0["A #quot;quoted#quot; #35;1"]"#),
        "a node label escapes `\"` and `#`, `#` first: {projected}"
    );
    assert!(
        projected.contains(r#"n1["b"]"#),
        "an object with no title falls back to its id: {projected}"
    );
    assert!(
        projected.contains("-->|x#124;y|"),
        "an edge label escapes the delimiter its sibling tolerates: {projected}"
    );

    if let Some(from_jq) = readme_exporter(&envelope) {
        assert_eq!(
            from_jq.trim_end(),
            projected,
            "the README's jq program escapes differently from the projection"
        );
    }
}

/// The concept-map page prints a Graphviz exporter and a D2 exporter, each with
/// the text it prints. Both are run over the envelope the page records, so a
/// program that stopped printing what the page shows fails here.
#[test]
fn the_concept_map_exporters_print_what_the_page_records() {
    let walk_through = transcripts_under(CONCEPT_MAP, "# ");
    let recorded = &walk_through[0]
        .steps
        .iter()
        .find(|step| step.command.contains("--edges"))
        .expect("the page asks for the edge set")
        .output;
    let envelope: Value = serde_json::from_str(recorded).expect("the edge reply is an envelope");

    let programs = fenced_with_heading(CONCEPT_MAP, "jq");
    assert_eq!(programs.len(), 2, "one exporter per drawing tool");

    for ((heading, program), format) in programs.iter().zip(["dot", "d2"]) {
        let drawings = fenced_with_heading(CONCEPT_MAP, format);
        let (_, drawing) = drawings
            .iter()
            .find(|(under, _)| under == heading)
            .unwrap_or_else(|| panic!("`## {heading}` shows its {format} output"));

        if let Some(printed) = jq_over(program, &envelope) {
            assert_eq!(
                &printed, drawing,
                "`## {heading}` shows what its jq program prints"
            );
        }
    }
}
