# ADJ-STRUCTURE: adjudication of STRUCT and DUP (v0.6.4, ca04b04)

Verdict: the structure is sound. No blocker or major survives. Seven minor and four nit findings
survive, merged from 21. Nearly every repair is a small deletion.

**How the repairs were tested.** I applied them one after another to a copy of the snapshot. After each
listed step both clippy configurations gave no warnings and the full suite passed in both feature
configurations (902 default, 965 with `fault-injection`; the baseline is 904 and 967, and the
difference is the two deleted `publish_file` tests). The exception is step B, which was only linted on
its own; its tests ran as part of step C. "Measured" below means net production lines in that copy,
counted up to each file's test module, comments included.

| step | change | measured | the reports estimated |
|---|---|---|---|
| A | narrow 13 modules; delete `publish_file`; one `step` helper in `fs.rs` | -72 | -80 |
| B | `store/names.rs` | -14 | -28 |
| C | one "read a store file" helper | -28 | -25 |
| D | `Reader` adapter for the five read commands | -38 | -80 |
| E | `Entities` and its accessors in `entity` | -27 | -35 |
| F | flatten `ArtefactNotLoaded`; `Cow` for `step` | -14 | none given |
| G | clap derive on `dsl::Flags` | -43 | -43 |
| H | typed reference triple; `json!` for replies | -43 | -75 |
| I | `Walker` holds a `Walk` | -23 | -30 |
| J | conventions: one precedence rule, plainer `Entry` building | -16 | -35 |
| | **total** | **-318** | |

The copy is `scratch/ADJ-STRUCTURE/J` (each step is a sibling directory). It is evidence, not a patch to merge.

**Library API.** The user has settled that the crate has no outside consumers. A record already said so:
SL-001's design (`.doctrine/slice/001/design.md:45`, the design of the first release) lists "no reusable
library API" as a non-goal. STRUCT-6 reported finding no such record. Nothing below waits on this question.

## 1. Surviving findings

### ADJ-1 [minor] A reader should find one durable write path; `fs.rs` holds a second one that only tests call
- Sources: STRUCT-6, DUP-6. Severity unchanged.
- Where: src/store/fs.rs:105-130 (`publish_file`), its tests at :314 and :366-390; outer/inner pairs at
  :25-103 and :159-232; src/lib.rs:8-32 and src/store/mod.rs:959 (visibility)
- Evidence: production publishes through `journal::publish` (journal.rs:442). With twelve modules and
  `store::fs` made `pub(crate)`, the compiler reports exactly one item, `publish_file`. The outer/inner pairs
  exist only so that `publish_file` can run four steps under one fault checkpoint.
  Its tests are redundant: with `sync_file` removed from `journal::publish`,
  `the_commit_orders_the_barrier_the_apply_and_the_clear_steps` fails.
- Correction to STRUCT-6: narrowing does not expose all dead code. Compiling the modules into the binary
  shows more items used only by tests: `boundary::Track` and `track()`, `SortKey::ascending`/`descending`,
  `Store::try_lock` with `StoreError::Locked`, `Index::len`/`is_empty`, `Staged::manifest`/`files`. Only
  `Track` is worth deleting, because `COMMIT_PATH` and `RECOVERY_PATH` already hold that split. The rest
  are test accessors.
- Consequence: someone changing the publish order can edit `publish_file`, see its named test pass, and
  change nothing that runs.
- Repair: delete `publish_file` and its two tests (do not re-point them, as DUP suggests). Fold each pair
  into one function over `step(at, path, action)`. Narrow the thirteen modules. Delete `Track`.
- Status: verified by execution (step A; `Track` by reading and by the compiler probe)

### ADJ-2 [minor] One "read a store file" rule expected; three copies exist and have already diverged
- Sources: DUP-2 (duplication only; the hang and its severity belong to the other adjudicator)
- Where: src/store/mod.rs:433 (`read_entry`); src/store/journal.rs:698 (`read_staged`), :660-683 (inline in
  `validate_staged`). `failure` is also duplicated, at mod.rs:497 and journal.rs:763.
- Evidence: all three call `symlink_metadata` and refuse a symlink. Only the journal's two refuse other
  non-files.
- Consequence: a check added to one reader does not reach the others. This has happened once.
- Repair: `holds_file(directory, name) -> Result<bool, _>` with `read_entry` on top, both used by the journal.
  In the copy, a FIFO in place of `x.json` is refused at once with exit 1; v0.6.4 hangs.
- Obligations: the loader gains a refusal, so STD-001 requires docs/store-format.md in the same change.
  STD-002's proof is short: `validate_staged` already refuses a staged non-file, so no manifest that can be
  replayed becomes refusable. A `commit` state with no manifest now reads as corruption, not as an I/O
  failure; the exit code stays 1. No test covers that message.
- Status: verified by execution (step C)

### ADJ-3 [minor] The store's reserved names should have one owner; two copies must agree and two more lists follow them
- Sources: STRUCT-2, DUP-4. Severity unchanged.
- Where: src/store/index.rs:41-68, src/store/journal.rs:724-748 (the copies); journal.rs:208 (`translate`),
  src/store/mod.rs:478 (`is_explained`); `TEMPORARY_SUFFIX` at index.rs:32, journal.rs:58, fs.rs:19
- Evidence: the two lists are equal except for `index.json`, which a manifest may name. In index.rs:63 the
  first test is implied by the second.
- Consequence: a new reserved `*.json` name needs four edits. Missing `translate` makes an ordinary id
  undeclarable. Missing `reserved_basename` lets recovery publish what the index then refuses.
- Weakened: STRUCT calls IDE-004's separate edge collection "the live example". That item calls it the
  largest of its options, and its 2026-12-31 update favours one with no format change. No planned work adds
  a store file.
- Repair: a leaf module `store/names.rs` with the constants, the suffix, `temporary_name`,
  `is_protocol_temporary` and `reserved`. `index` adds its `index.json` check. This settles the reports'
  disagreement: not `store/mod.rs` (DUP), because `index` and `journal` would still import constants from
  their parent. Leave the allocation policy (`is_plain`, `is_free`, `fresh_basename`) in `journal`, against
  STRUCT: only `translate` uses it, and it touches the disk and entropy, which the names do not.
- Status: verified by execution (step B)

### ADJ-4 [minor] The snapshot type and its lookup belong with the entity; they sit in the write algebra, and the lookup has five versions
- Sources: STRUCT-5 (half of it), DUP-8. Severity unchanged.
- Where: src/declare.rs:25-37; src/walk.rs:258; src/order.rs:162; src/select.rs:84, :277, :419
- Evidence: select, walk, relation, order and census import `declare` only for the `Entities` alias.
  `declare::stored_entity` returns a refusal; `walk::stored_entity`, with the same name, panics.
  `select::retain` drops a missing id silently where its neighbours panic.
- Consequence: a new read module depends on the write module and picks one of five lookups. The wrong
  `stored_entity` gives the wrong error contract.
- Repair: move `Entities` to `entity` with two accessors: `require_entity` (a refusal, for an id the caller
  typed) and `stored_entity` (panics, for an id drawn from the store). After this no read module imports
  `declare`. Optional: share the `NoSuchField` lookup (cli.rs:345, replace.rs:61) and the fixed-field guard
  (append.rs:43, replace.rs:34).
- Not included: moving `Op`, `Decl` and `extract` to `declare` (see section 2).
- Status: verified by execution (step E; the optional part by reading)

### ADJ-5 [minor] A reference triple should be a value with one JSON form; the rule for returned edges exists only as JSON
- Sources: STRUCT-1, DUP-9 (part). Severity unchanged.
- Where: src/select.rs:350-357, :413-440 (two hand-built `{source, field, target}` objects); src/walk.rs:46
  (`Dangling`, the same three fields); `id_list` at src/declare.rs:489 and src/select.rs:442
- Evidence: `edges` applies the rule (both ends returned, full entities scanned, duplicates dropped) and
  builds JSON in the same loop. `census` and `mint` already build replies with `json!`.
- Consequence: IMP-002's Mermaid renderer needs exactly these edges. It would re-derive the rule or read
  fields back out of `Value`.
- Repair: one serialisable struct (`Reference`) for dangling references and edges, `edges` returning
  `Vec<Reference>`, `Serialize` on `Id`, and `json!` for the small replies. This needs serde's `derive` feature,
  with no change to Cargo.lock.
- Caution: do not put `project(selection)` inside `json!`, as step H did. The macro serialises its argument
  again, which copies every returned entity a second time. Insert that array directly.
- Leave moving the envelope to its own file until IMP-009 starts.
- Status: verified by execution (step H); the extra copy by reading

### ADJ-6 [minor] A read command should be unable to write; five promise it by hand
- Sources: STRUCT-7, DUP-7. Severity unchanged.
- Where: src/cli.rs:238-381 (Query, Render, Get, GetField, Census)
- Evidence: each repeats `creates_store → false`, an empty `WriteSet` and a trivial `prepare_output`. None uses
  the index that `Snapshot` carries.
- Consequence: a new read verb (IMP-017's staleness check is a candidate) repeats about 20 lines of shell, and
  only convention stops it returning a write set.
- Repair: `trait Reader { fn answer(&self, &Entities) -> Result<String, Error> }` behind one adapter, beside
  `Stamped`. `Delete` stays a plain `Command`.
- Dropped from the repairs: a default for `creates_store` (three implementations remain, and the explicit answer
  is useful); moving `compact` into `Stamped` (the value would have to travel in `Request` instead); a
  separate `command.rs` (optional, and no planned change needs it).
- Status: verified by execution (step D). The saving is half DUP's estimate.

### ADJ-7 [minor] The short form's 14 flags should be declared once
- Sources: DUP-5; contradicts STRUCT's "not worth doing". Severity unchanged, at the low end.
- Where: src/dsl.rs:42-71; src/cli.rs:441-482, :762-777
- Evidence: same names and types. STRUCT keeps the copy because it "keeps `dsl` free of clap", but
  `Flags` is documented as "the flags, as clap handed them over", and the two structs change for the same
  reason: a flag is added. The cost is one derive and its attributes. `compile` stays pure.
  DEC-037 governs only the positional, which does not move.
- Consequence: each flag costs three declarations. Forgetting one is a compile error, so the cost is effort
  and not wrong behaviour.
- Repair: derive `clap::Args` on `Flags`, flatten it, and move the help sentences with it. `q --help` and
  `r --help` are then byte-identical to v0.6.4.
- Status: verified by execution (step G), including the suites DUP had not run

### ADJ-8 [nit] The walk keeps state twice
- Sources: DUP-11. Lowered from minor: it is private to one file, and no planned change touches it.
- Where: src/walk.rs:92-135, :243-251, :104, :279-284
- Repair: `Walker` holds a `Walk`; drop `seen`, because `depths` has the same keys; drop `asked`, because
  `Fields::parse` already removes duplicates.
- Status: verified by execution (step I)

### ADJ-9 [nit] `StoreError` carries more than it uses, and a leak works around its `step` type
- Sources: STRUCT-4. Lowered from minor.
- Where: src/error.rs:8, :307, :396; src/conventions.rs:520-528, :851
- Evidence: the facts hold. Production reads only `origin.path` and `cause.reason`, and `read_layer` calls
  `Box::leak`. The stated consequence does not: `Origin` and `Cause` are generic to the layer ladder, so
  IMP-021's schema files could use the same variant without adding a type to `error`. A module cycle inside one
  crate blocks nothing here. The leak is bounded, and its comment names the fix.
- Repair: `ArtefactNotLoaded { path, reason }`, and `Cow<'static, str>` for `step`. SL-008's design named the
  `Origin`/`Cause` fields; that slice is finished and no decision record requires them.
- Status: verified by execution (step F)

### ADJ-10 [nit] Three statements in the conventions loader are not true of the code
- Sources: STRUCT-3, DUP-10, STRUCT-9. The first two lowered from minor.
- Where: src/conventions.rs:448 ("Nothing in it is specific to the `conventions` kind"); :455 ("the only place
  precedence appears", but :694 restates it); :888 (writes the `receptacle: ` frame that `main` owns)
- Evidence: `read_layer` reads only `.md` and always calls the frontmatter parser. DEC-026 (the layered
  lookup) says the loader must be generic over kind, so the code meets it for paths only. IMP-021 already
  records that a schema kind needs its own reader, so the extraction is known work. DEC-031 fixes
  the precedence rule, so the two copies are unlikely to drift.
- Repair: correct the first comment. Compute `shadowed` by asking `set_in_force`. Simplify `Entry` building
  (step J). Give the missing-name refusal its own `Reject` variant. Extract the generic loader with IMP-021.
- Status: verified by execution (step J); the refusal variant by reading

### ADJ-11 [nit] Out-of-date text and small leftovers
- Sources: DUP-12 (reduced), STRUCT-8, the rest of DUP-9
- Where: src/learn.rs:332, printed by `learn` ("filtered at all in 0.2"); src/store/journal.rs:271 (`id` for
  `rec_id`); src/select.rs:283; src/predicate.rs:590; src/dsl.rs:271 ("a sixth operator", where there are ten);
  src/render_markdown.rs:264; src/dsl.rs:290 and :541 (a condition that is always true); src/spec.rs:272 and
  src/predicate.rs:402 (the same `invalid`)
- `completeness_notice` lives in the Markdown renderer and TSV imports it. Move it when IMP-002 adds a third
  format, not before.
- Status: verified by reading; the `learn` line by execution

## 2. Rejected or downgraded

| key | ruling | evidence |
|---|---|---|
| STRUCT-5, moving `Op`/`Decl`/`extract` to `declare` | rejected | A recorded arrangement: DEC-005 (the reference predicate) and SL-001's design (lines 105 and 710) place `extract` in `entity.rs`, and STD-002's scope names "`src/entity.rs`'s identity and normalisation rules". Moving it means amending a standard for no named gain; IDE-004 is an idea, not scheduled work. |
| DUP-1, as duplication | rejected | There are two rules for two boundaries, not copies of one. The three `from_slice` calls share one line of error mapping. If the behaviour adjudicator wants strict reading, move the `Strict` visitor to a leaf module used by `input` and `store`. `store` must not import `input`, which owns stdin and request refusals. |
| DUP-3, as duplication | rejected | The sites are one-line checks in five error vocabularies. `dsl.rs:407` is not an id rule: it refuses an empty member in any comma list. `Id::parse` removes nothing while `Id::new` and two `From` impls stay public to the crate, with 97 uses of `Id::new`/`Id::from`. Worth doing only if the owner decides that empty ids are refused everywhere; then `Id` should hold that rule. `declare.rs:460` can call `reference_id` in any case. |
| DUP-9, `failure` and `corrupt` constructors | mostly rejected | ADJ-2 removes the one identical pair that matters. The others differ in entry name, step or path. |
| DUP-12, colliding type names | rejected | `spec::Limit` and `predicate::Limit`, and the like, are separated by module, which is ordinary Rust. No reader error was shown. |
| STRUCT-2, moving the allocation policy | rejected | See ADJ-3. |
| STRUCT-3, STRUCT-4, DUP-10, DUP-11 | minor to nit | See ADJ-8 to ADJ-10. |

### The reports' negative judgements
- Wrong: STRUCT's "merging `SelectionArgs` with `dsl::Flags`" is worth doing (ADJ-7).
- Overstated: DUP's "`kind` is required by DEC-026". The parameter is, but the loader behind it does not deliver
  what DEC-026 asks for (ADJ-10).
- Right, checked against the code: leave `Reject`, `dsl::compile`, `select::Request`, `WriteSet.put` and `main`'s
  dispatch alone; no `Entities` newtype (ADJ-4's accessor gets most of the benefit); the three identity
  traversals, the two operator tables and the two comparators are not duplicates.
- Accepted without a separate check: STRUCT on injecting entropy; DUP on escaping and on guide defaults.

## 3. Systemic causes

1. **A second copy is added beside the first because the first is private or in an awkward place.** ADJ-2,
   ADJ-3, ADJ-4, ADJ-5. The shared rule had no neutral home (`names`, `entity`), so each caller restated it.
2. **Everything is `pub`, so nothing reports what production stopped using.** ADJ-1. `publish_file` dates from
   SL-001's first phase, and the journal later grew its own version.
3. **A type is spelled out by hand where a derive or an adapter would do.** ADJ-5, ADJ-6, ADJ-7, ADJ-8.
4. **Comments state guarantees that nothing checks.** ADJ-10, ADJ-11, and `publish_file`'s doc in ADJ-1.

## 4. Remediation order

Each group can be one commit. None depends on the API question.

| group | contents | depends on | needs the user? |
|---|---|---|---|
| 1 | ADJ-1: delete `publish_file`, one `step` helper, narrow modules, delete `Track` | none | no |
| 2 | ADJ-3: `store/names.rs` | after 1 (same file) | no |
| 3 | ADJ-2: one file reader | after 2 (same files) | yes: the loader gains a refusal, so STD-001 and STD-002 apply. Combine with the behaviour ruling on DUP-2 |
| 4 | ADJ-4: `Entities` and accessors | none; before 5 and 6 to avoid rework | no |
| 5 | ADJ-6: `Reader` | 4 | no |
| 6 | ADJ-5, ADJ-8: typed reference, `json!`, walk state | 4 | no |
| 7 | ADJ-7: one flag declaration | none | no |
| 8 | ADJ-9, ADJ-10, ADJ-11: text, `ArtefactNotLoaded`, leftovers | none | no |

Later, with the item that needs them: the shared text notice with IMP-002, `envelope.rs` with IMP-009, the generic
layer loader with IMP-021.

Decisions for the user:
- Group 3's new refusal, above.
- Whether an empty id is refused everywhere (DUP-3). `Id::parse` follows from "yes" and is not worth doing otherwise.
- Whether stored files are read strictly (DUP-1). If so, group it with 3, because both change the corruption
  contract.

If only some of this is done, do groups 1 to 4: they remove the copies that have diverged or could mislead.
