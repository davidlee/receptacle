# Notes SL-013: Entities record when they were created and last updated

Durable per-slice scratchpad — tracked in git. The place to lift anything from a
disposable phase sheet (`.doctrine/state/.../phase-NN.md`) that must survive
`rm -rf` before the slice close-out audit harvests it.

## Harvest
<!-- single-copy: updated in place each harvest; ids only, never restated content -->
fresh-as-of: 2026-12-31 · close · reconciled per RV-039

### Produced

- SL-013 — seven phases implemented (commits 96fb939..ca08a8b)
- RV-039 — conformance audit, with the reconciliation brief
- RV-038 — design review; its F-2 is demonstrated in `src/main.rs`
- REV-004 — ADR-001 amended to reserve the two names
- DEC-047 — amended for the receipt's `previous`
- ISS-008 — flake fileset omits docs/ (outside this slice)
- ISS-009 — test harness can panic writing stdin
- ISS-010 — conventions tests depend on the temp directory's ancestors

### Learned

- DEC-027 — limits on contradiction diagnostics for range predicates
- DEC-001 — distinction between invalid input and clock failure

### Open

- none; RV-039 F-4 is settled: the macOS job passed at 7da5206 (CI run 52900221309)

## Design triage

David agreed to the seven proposed answers with the refinements below.
He assumes his existing stores use neither rec_created nor rec_updated at
entity roots. We have not checked. A legacy field there, including one
replayed from a committed journal, would be interpreted as metadata and
could be hidden or overwritten. Document this for other stores.

1. Keep both fields on entity roots for query reuse. Keep format 3 and
   permissive loading. Amend ADR-001. Update store-format.md with the change
   (STD-001) and explain why recovery accepts every prior batch (STD-002).
2. Refuse explicit writes, drops, append and replace targeting either field
   with exit 2. Ordinary embedded objects retain their keys. Receptacle
   maintains times on writes. File edits and older writers can change them.
3. Show only on explicit selection or field read. Preserve DEC-019 and omit
   both from `previous` for replay. Amend DEC-047.
4. Sample UTC once per command outside the pure core, inject whole seconds
   as YYYY-MM-DDTHH:MM:SSZ. Break ties by identity. Revise the slice criterion
   to allow identical timestamps on successive changes. Use portable clock
   fixtures (STD-003).
5. Record clock rollback as observed.
6. Set both on creation, only rec_updated on actual changes. Legacy entities
   start with neither. Preserve any creation time. No-op writes stamp nothing.
7. Add $gt, $gte, $lt and $lte for like-type numbers or strings. Missing and
   mismatched values fail. Keep DEC-027. Specify contradiction checks during
   drafting. The short form `--since` accepts a real UTC date at midnight or full UTC
   timestamp, inclusive on rec_updated. Boundary repeats are possible.

The collision assumption settles the additional compatibility concern within
inq-1 and inq-6. The remaining work is to specify and verify these choices.

## After the third RV-038 pass

Opus verified all eight findings. The remaining clock question requires
running code. During writer integration, demonstrate one reading across
both evaluations and exit 1 for a bad clock versus exit 2 for a bad cutoff.
When adding Error::Clock, update the comment above Error in src/error.rs
to distinguish three variants from the two exit classes. A further prose
pass would not establish the runtime behaviour.

## Planning, 2026-12-30

Four Anthropic subagents checked the design's premises, mapped which tests each
change breaks, and reviewed the draft plan for coverage and feasibility. No
design premise failed. plan.md lists the loose points and the reading chosen.

Evidence from a throwaway patch in a scratch copy, run by a subagent: with times
hidden and stamped, 17 tests failed, all comparing whole stored entities (11 in
src/declare.rs, 4 in tests/roundtrip.rs, 2 in tests/concurrency.rs).

Evidence from probes of `time` 0.3.47 on the pinned toolchain: its conversion from
`SystemTime` panics at year 10000, checked arithmetic does not, and its year
parser accepts a sign. Building a year-10000 `SystemTime` was not run on macOS.

The user approved the ADR-001 amendment; REV-004 landed it. That half of
PHASE-01/EX-1 is met.

## Implementation run

User rulings, 2026-12-30:

- Execution runs under `/super-orchestrator` with **Anthropic subagents as the
  workers**. This replaces that skill's default of quotient pi workers at every
  tier, including the `sub-orchestrator` agent, whose own file defaults to pi.
- ADR-001 is amended as approved (REV-004). DEC-055, accepted by the user, directs
  the DEC-047 amendment, so making it in PHASE-01 needs no further approval.
- The `time` crate is an accepted new runtime dependency: the locked design names
  it. Any other new dependency is the user's decision.

Facts checked at the slice base:

- Slice base for PHASE-01/EN-2: `ffd926e`. `just check` exits 0 there, on the host,
  in both feature configurations. Host gate command: `just check`.
- `receptacle` on PATH is the published 0.5.0 from crates.io, at
  `~/.cargo/bin/receptacle`. PHASE-06/EX-1 needs it to write the fixture, so do not
  install over it. To try new behaviour use `target/debug/receptacle`.
- The tree was clean apart from this slice's planning files.

Seat preflight, 2026-12-30:

- `just check` exits 0 on the host at `b41e67a` (about 10 s warm). No quotient forms are needed.
- Background tasks are not disabled: spawns run in the background and wake the parent.
- No other writer was active and the tree was clean at the start.
- Standing exclusions: no push, no `doctrine install`, no install over the PATH `receptacle`.

## Autonomy log

One line per envelope decision: phase, what, why, tier (decided / deferred / escalated).

- PHASE-01, the DEC-047 amendment changes `choice` and appends a dated note; the original context and rationale stand (decided).
- PHASE-01, with no field list, a time named as the Markdown heading is shown there although the shared visibility rule hides it; with a list, the list decides. This is EX-4 as written, applied in `heading` alone (decided).
- PHASE-01, `docs/store-format.md` gives the rename as one declaration; it was run with the published 0.5.0 binary (decided).
- PHASE-01, a traversal's `edges` still names the field a reference sits under, so a legacy reference stored under a reserved name shows that name, not its value. The design does not mention it; left as is, for audit (deferred).
- PHASE-03, `time` is used through its built-in RFC 3339 format, so `macros` stays off. A cutoff's byte shape is checked
  first, and it must format back to itself, which refuses second 60 (decided).
- PHASE-04, a bad cutoff reuses `Reject::UnreadableToken`, and `RESERVED_TIMES` now lists two named constants,
  `CREATED_TIME` and `UPDATED_TIME`, so the filter has no second literal (decided).
- PHASE-04, the final gate ran with `TMPDIR` under `/var/tmp`, because something else on the host was creating `/tmp/.git`
  (decided).
- PHASE-05, the three writers share one `Command` adapter, `Stamped`, in `src/cli.rs`, which owns the clock reading; each
  writer supplies its batch. The design asks for one adapter; this also removes three near-identical impls (decided).
- PHASE-05, two PHASE-01 assertions outside the planned 17 changed, in `tests/cli_contract.rs` and
  `tests/compatibility.rs`. Both name the times and expected `rec_updated` to survive an edit, which EX-4 and DEC-057
  reverse. They still compare `rec_created` exactly. No default-output assertion changed (decided).
- PHASE-05, the clock is read and checked before the batch is computed, as sec-2 words it. So with an unrepresentable
  clock, a declaration that is also invalid at that step exits 1, not 2 (decided).
- PHASE-05, the test harness's stdin write can race a binary that exits without reading it: ISS-009 (deferred).
- PHASE-06, `assert_whole_batch` in the crash suite now shares one exact-bytes check with the new test; its separate body
  and count assertions went, because the whole tree is compared (decided).
- PHASE-07, a fifth example constant, `EXAMPLE_SINCE_TIME_Q`, shows and runs `--since` with a full time (decided).
- PHASE-07, that an older version leaves `rec_updated` out of date is said in `docs/store-format.md` only. EX-1 does not list
  it, and older builds need no support (decided).

### PHASE-01 results

- One Sonnet worker, no Opus. `just check` exits 0.
- Test seeding: `common::hand_built(entities: Value) -> Scratch` in `tests/common/mod.rs` writes a JSON array of
  entities straight to disk as `0.json`, `1.json`, and so on, with the index and an empty `lock`. `Scratch::tree()`,
  moved there from `tests/durability_crash.rs`, gives every store file's bytes.
- The names live in `src/entity.rs` (`RESERVED_TIMES`, `is_reserved_time`, `refuse_reserved_time`); visibility is
  `Selection::shows` in `src/select.rs`; the receipt's copy is `without_reserved_times` in `src/declare.rs`.
- Seven mutation probes each failed a test and were reverted: the guard removed from declare, append and replace;
  `previous` left whole; Markdown attributes unfiltered; the heading exception removed; the heading ignoring a list.
- The worker found `target/debug/receptacle` stale while cargo called it fresh; `cargo clean -p receptacle` fixed it.
  Cause unknown. Check `--help` before probing by hand.

### PHASE-02 results

- One Sonnet worker, no Opus. `just check` exits 0.
- A bound is `Condition::Bound { side: Side, inclusive, limit: Limit }` in `src/predicate.rs`; `Limit` can only hold a
  number or a string. The contradiction check's order is `Condition::rank`, one exhaustive match shared by the `$eq` and
  `$in` steps, so a new condition no longer compiles unranked (this removes the plan's "compiler silence" risk).
- A JSON object's keys arrive sorted, so permuting them in a request proves nothing. The order test reverses the parsed
  condition list and walks all six operators in both steps.
- Mutation probes (VA-1), run by the worker and reverted. Every one failed at least one test:

| Probe | Failed |
| --- | --- |
| flip the inclusive bit | 4 unit, 4 integration |
| swap a direction | 3 unit, 3 integration |
| drop `$gt`, then `$lte`, from the `$eq` step | 3 unit and 1 integration, then 2 unit |
| drop `$gt`, then `$lte`, from the `$in` step | 2 unit each |
| list order in the `$in` step | 1 unit, `the_first_failed_operator_in_the_fixed_order_is_named_however_they_are_listed` |

### PHASE-03 results

- One Sonnet worker, no Opus. `just check` exits 0.
- `src/timestamp.rs`: `CommandTime` with `as_str()` and `TryFrom<SystemTime>`, whose error is the unit struct
  `OutOfRange` (no `Display`; the caller words it), and `parse_cutoff(&str) -> Option<String>`.
- `Cargo.lock` gains `time` 0.3.47 and, through it, `deranged`, `num-conv`, `powerfmt`, `time-core` and `time-macros`. No
  existing version moved. `time-macros` is listed although its feature is off.
- Three mutation probes, run by the worker, each failed a test and were reverted: truncating toward zero, dropping the
  shape check, dropping the format-back check.
- Tests build year 10000 from the epoch with checked addition. They have not been run on macOS.

### PHASE-04 results

- One Sonnet worker, no Opus. `just check` exits 0 with `TMPDIR` set to a fresh directory under `/var/tmp`.
- With the default `TMPDIR` the gate failed once for the worker and once for the orchestrator (eight tests in
  `tests/conventions.rs`), each time saying it found `/tmp/.git`. That entry came and went beside `.codex`, `.agents` and
  `codex-bwrap-synthetic-mount-targets-1000`, so a concurrent Codex sandbox is the likely source. No code here is involved.
- `Filter::add_since` in `src/dsl.rs`, read after `--refers` and before `--from`. The refusal reads `cannot read "<value>":
  --since takes a date YYYY-MM-DD or a time YYYY-MM-DDTHH:MM:SSZ, both UTC`.
- The exit-2 control for RV-038 F-2 is `a_bad_cutoff_is_refused_before_the_store` in `tests/cli_contract.rs`. In the same
  test a good cutoff against the missing store exits 1.
- Four mutation probes, run by the worker, each failed tests and were reverted: `$gt` for `$gte`; `rec_created` for
  `rec_updated`; the flag not passed on in `src/cli.rs`; always routing to `where`. Tie-breaking was not probed.
- `src/learn.rs`, `docs/cli.md` and the README do not mention `--since` yet (PHASE-07).

### PHASE-05 results

- Two Sonnet workers, no Opus. Two code commits: `cda2885` (the error seam) and `1bb6163` (clock, stamping and
  `docs/store-format.md`). `just check` exits 0 at each, with `TMPDIR` under `/var/tmp`.
- `cda2885` read alone (VA-1): 19 lines in and 19 out, all signatures, tails and imports. No assertion or message changed.
- RV-038 F-2 is demonstrated in process in `src/main.rs`: `a_first_write_reads_the_clock_once` and
  `an_unrepresentable_clock_exits_one_and_writes_nothing`, which holds the bad cutoff as its exit-2 control.
- `common::take_time(&mut entity, name)` removes a time a subprocess recorded and checks its shape. `run_json_at` in
  `tests/roundtrip.rs` runs a request at a chosen instant. In-process tests in `src/main.rs` use a clock that panics if read.
- The planned list of 17 breakages held, plus the two PHASE-01 assertions in the autonomy log.
- Sampling after the lock is taken on an existing store is not tested here; it is PHASE-06's.
- Mutation probes (VA-1), run by the worker and edited back:

| Probe | Failed |
| --- | --- |
| stamp before the equality branch | 7 in `src/declare.rs` (2 of them properties), 2 in `tests/roundtrip.rs`; more when the real clock crosses a second |
| read the clock on every evaluation | `a_first_write_reads_the_clock_once`, which also shows that both passes ran |
| set `rec_created` on an update | 7 in `src/declare.rs`, 5 in `tests/roundtrip.rs`, 1 in `tests/cli_contract.rs`, 1 in `tests/compatibility.rs` |

- During the first probe `an_empty_r_line_renders_the_empty_specification` failed once in one feature run. The worker could
  not reproduce it in 30 runs. Reading the harness suggests a broken pipe on stdin; that cause is inferred.

### PHASE-06 results

- One Sonnet worker, no Opus. Commit `10b1584`. No production change. `just check` exits 0, `TMPDIR` under `/var/tmp`.
- `common::run_request(store, now, arguments)` and `common::clock_at(seconds)` run a real request at a chosen instant.
- The 0.5.0 fixture is `tests/fixtures/store-0.5.0/store/`, with its commands in `PROVENANCE.md` beside it.
- The crash test runs at `CommitRenamed` and `PutsApplied`, each with a stamped and an unstamped batch.
- Probes, run by the worker and edited back, each failed its test: `rec_created` set on an update (upgrade test); the crashed
  child at instant B (crash test); the clock read before `store.run` (lock test).

### PHASE-07 results

- One Sonnet worker, no Opus. `just check` exits 0, `TMPDIR` under `/var/tmp`.
- Probes, run by the worker and edited back, each failed a fixture test: `--since` dropped; the order dropped; `$gte` made `$gt`.
- `tests/dsl.rs` compares each recipe's JSON with what its short form compiles to; `tests/fixture.rs` compares the replies.
- VA-1: the orchestrator read `learn`, `docs/cli.md` and `docs/store-format.md` in full and ran the claims it could not
  see in a test: both silent empty ranges, `--since` beside a direction, the refusals, truncation, `-s`. None was wrong.

### Done when: evidence (PHASE-07/EX-5)

| slice-013.md, Done when | Test or section |
| --- | --- |
| both questions, one call, both forms | `the_change_and_newest_recipes_agree_in_both_spellings` (`tests/fixture.rs`); `a_line_of_words_equals_the_specification_it_denotes` (`tests/dsl.rs`) |
| each real change records the command's second; unchanged is preserved | `each_writer_records_ties_and_rollback` (`tests/roundtrip.rs`); `reapplying_a_batch_leaves_every_entity_unchanged` (`src/declare.rs`) |
| reserved fields and refusals | `rec_created_and_rec_updated_are_refused_before_the_store_is_read` (`tests/append.rs`, `tests/replace.rs`) |
| explicit reads | `seeded_times_are_hidden_until_named` (`tests/compatibility.rs`) |
| ranges and `--since` | `each_range_operator_bounds_each_reserved_time`, `since_answers_what_the_json_range_answers` (`tests/cli_contract.rs`) |
| collisions documented, ADR-001 and DEC-047 amended | `docs/store-format.md`, Reserved names at the entity root; REV-004; DEC-047's dated note |
| 0.5.0 stores and committed batches open | `a_store_without_times_gains_only_an_update_time_on_the_edited_entity` (`tests/compatibility.rs`); `recovery_publishes_the_prepared_times`, `a_colliding_name_in_a_committed_batch_is_replayed` (`tests/durability_crash.rs`) |
| tests control the clock | `a_first_write_reads_the_clock_once` (`src/main.rs`); `a_writer_reads_the_clock_only_under_the_lock` (`tests/concurrency.rs`); `SystemTime::now` appears once, in `main` |
| store format document, STD-002 | `docs/store-format.md`, same section; design.md sec-1, What happens on upgrade |
| `learn` teaches both | guide section Finding what changed; `the_guide_states_the_limits_of_finding_what_changed` (`src/learn.rs`) |
