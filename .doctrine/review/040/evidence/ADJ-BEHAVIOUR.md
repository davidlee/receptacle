# ADJ-BEHAVIOUR: adjudication of the behaviour findings (v0.6.4, ca04b04)

Verdict: no blocker, 1 major, 10 minor, 7 nit, merged from 45 reported findings. Every reported behaviour
reproduced. What changed is mostly severity, and three findings turned out to be recorded decisions in part.

**Evidence.** `scratch/ADJ-B/` holds my own scripts and copies:
- `repro.sh`, `repro2.sh`: the command-line reproductions. `sync.sh`: system-call traces. `fl.py`: floats.
- `float/`: the snapshot plus the float repair only. **Full suite: 904 passed (default), 967 (`fault-injection`), 0 failed.**
- `shell/`: `float/` plus the BEH-8 repair. Same counts, 0 failed.
- `fix/`: prototype of BEH-1 to BEH-4, the manifest and FIFO rules in BEH-12, BEH-10, and the title rule in BEH-15.
  899 passed and 5 failed (default); 961 and 6 (`fault-injection`). The 6 distinct failures are listed under the
  finding that causes each. I did not update those tests, so `fix/` is evidence and not a patch.
- Not prototyped: BEH-5, 6, 7, 9, 11, 13, 14, 16, 17, 18. Their repairs are by reading.

## 1. Surviving findings

### BEH-1 [major] A stored number should read back as declared; about 1 in 9 full-precision floats is changed
- Sources: WRITE-1 (blocker), STORE-A-1, STORE-B-1, QUERY-1 (major)
- Where: Cargo.toml:32; parse sites src/input.rs:61, src/store/mod.rs:218, src/dsl.rs (`value`)
- Evidence: serde_json's default float parser can be wrong in the last digit. Every write re-parses the whole entity.
  ```
  declare {"rec_id":"m","v":6.322718212380518e-10,"o":110.64344537514893}
  file:                      v 6.322718212380517e-10    o 110.64344537514891
  after 3 edits to "t":      v 6.322718212380514e-10    o 110.64344537514891
  declare the same v again:  updated:1
  query where v = the declared literal: objects []
  ```
  | 20,000 values each | changed when stored | moved by 4 edits to another field |
  |---|---|---|
  | `random()` | 2155 | 0 |
  | 6 decimals | 0 | 0 |
  | random bit patterns (any exponent) | 5978 | 1355 |
- Consequence: silent change at exit 0. "An omitted field keeps its value" and "a declaration that changes nothing
  writes nothing" are false for some numbers. `previous` holds the wrong value too.
- Severity: **major, one rating for all four.** Not a blocker: the error starts in the 16th or 17th digit, short
  decimals never change, and repeated drift needs extreme exponents (STORE-B saw none from 1e-6 to 1e30). Not minor: the
  wrong result is silent, on the main path, and in the one thing the tool promises, keeping what it was given.
- Repair: `serde_json = { version = "1", features = ["float_roundtrip"] }`, plus a test that declares, edits and rereads
  17-digit floats. No current test covers this.
  - **Tests:** all pass in both configurations, and Cargo.lock does not change.
  - **Existing data:** files written by v0.6.4 load, and the repaired build returns exactly the number in the text
    (60,008 values). Digits already lost are not recovered.
  - **STD-002** (tightened stored-validity rules) needs no version bump. The feature refuses nothing that a build could
    have written, because the serialiser prints only finite doubles, and the extremes were tested. It accepts one more
    spelling: `1.7976931348623158e308` was refused and is now read.
  - **STD-001** (the format document) applies, because its scope includes a change that "only *reads* the format
    differently". The review should add one sentence on numbers under Canonical bytes. "The same store always
    serialises to the same bytes" becomes true.
  - **Cost:** loading one million full-precision floats took 80 to 104 ms against 58 ms. A store of 1000 notes showed no
    clear difference (about 10 ms). Not a reason to hesitate.
- Status: verified by execution, repair included

### BEH-2 [minor] Three places act on a directory entry that nothing has made durable
- Sources: STORE-A-2 (major), STORE-B-3 (minor), STORE-B-2 (major), STORE-A-3, STORE-B-4 (minor)
- What the records require:

  | site | requirement | broken? |
  |---|---|---|
  | (a) parent of a new store: src/store/mod.rs:278-294 | DEC-004: "Any process using a possibly newly created `.receptacle/` must sync the parent directory entry itself before acknowledging a write" | yes, explicitly |
  | (b) recovery: src/store/journal.rs `recover`, `replay_commit` | store-format.md and DEC-003: "Applying never begins before that parent fsync succeeds"; `.receptacle/` is fsynced after `commit → done` before any journal content is deleted | yes, explicitly; neither text exempts recovery |
  | (c) cleanup, then the next batch: `clear`, `commit` | store-format.md: "at most one of the three journal directories exists". No text requires an fsync here | the invariant is not guaranteed; no stated fsync is missing |

- Observed (strace, `sync.sh`):
  - (a) The parent fsync fails with an injected `EIO`, exit 1. The retry exits 0 with `created:1` and 9 fsyncs, none on the parent.
  - (b) The fsync after `prepare → commit` fails. The next `get` starts with `fsync(a.json.tmp)`, `rename(a.json.tmp, a.json)`.
    The fsync after `commit → done` fails. The next `get` unlinks `journal.done/*` with no fsync at all.
  - (c) No fsync between `rmdir journal.done` and the next `mkdir journal.prepare`. A store holding both is refused by every command.
- Modelled, not observed: what a power loss leaves. I reran STORE-B's simulator against my own build of v0.6.4. Losses found:
  the whole first write after exit 0 (a); a store refused for good, or half a batch served at exit 0 (b); a store
  refused for good, data intact (c). The half batch and (c) need a file system that persists later changes in a directory without
  earlier ones.
- Severity: **minor for all.** (a) and (b) need two faults: an interruption in a window of one system call, then a power
  loss before the entry reaches the disk. (c) needs one power loss and the reordering. A file system with one ordered metadata journal
  should hide all three; this host uses ext4. That is inference. RV-004 (the 0.1 audit) accepts that power-loss
  durability is "assumed, never measured", but what it assumes is the file system, not a missing fsync. Minor is not "ignore": durability is the store's
  main promise, and (a) and (b) contradict accepted decisions.
- Repair: fsync the parent before a commit when `index.json` does not exist; fsync `.receptacle/` in `recover` when a
  journal state is present; for (c), fsync `.receptacle/` in `commit` before `mkdir journal.prepare`. STORE-A's alternative
  for (c), an fsync at the end of `clear`, misses a process that dies between the two.
  - With all three, the simulator found no violation in any of its four scenarios, in either mode.
  - (a) costs one fsync on a store's first write and (b) one per recovery. (c) costs one on **every** write: median 201 ms
    against 179 ms over 120 interleaved writes on a heavily loaded machine.
  - Give each new fsync its own boundary name. Then two tests need the expected additions:
    `the_suite_covers_every_registered_boundary` (it demands a crash test per boundary) and
    `the_commit_orders_the_barrier_the_apply_and_the_clear_steps` (it pins the call list).
- Status: missing fsyncs and the refusal verified by execution; power-loss results by model only

### BEH-3 [minor] An integer beyond 64 bits should be kept or refused; it is silently rounded
- Sources: WRITE-2, QUERY-5
- Where: src/input.rs:119; src/dsl.rs (`value`)
- Evidence: `x:18446744073709551617` gives `created:1`; then `x:18446744073709551999` gives `unchanged:1`; `get --field x` prints
  `1.8446744073709552e+19`. `1e400` is refused. No document, guide text or doctrine record mentions a limit.
- Consequence: a long numeric id is stored wrong, and a correction to it is dropped. Rare: most JSON producers already
  write such ids as strings.
- **Recommendation: refuse at the request boundary**, exit 2:
  `the integer 18446744073709551617 does not fit in 64 bits and would be rounded; write it as a string`.
  - *Preserve* is wrong. With serde_json's `arbitrary_precision`, the tool's own parser stored every number as
    `{"$serde_json::private::Number": "1.50"}`, and equality queries on numbers were refused. It would mean rewriting
    number handling and comparison.
  - *Document only* leaves silent loss in place, in a tool that already refuses duplicate keys and `1e400` for this reason.
  - *Refuse* takes a scan of about 35 lines over the already validated text, since the parser reports only a float. The
    short form's `value` must use the same check. Do not apply it to stored files, so STD-002 is not involved.
- Side effect: `a_bad_depth_is_refused_before_any_store_access` fails, because `{"depth":18446744073709551616}` now gets this
  message, which does not name `depth`. Still exit 2.
- Status: verified by execution, repair prototyped

### BEH-4 [minor] A duplicate key in a stored entity file should be refused; one value is dropped and the next write erases it
- Sources: STORE-A-7, STORE-B-6, DUP-1 (behaviour)
- Where: src/store/mod.rs:218; also src/store/index.rs:105, src/store/journal.rs:110
- Evidence, through git itself: two branches change field `s` of one entity, and the merge uses `merge=union` (the same as
  keeping both sides by hand). The merge exits 0 and the file holds `"s": "ours"` and `"s": "theirs"`. `get a` answers `theirs`, exit 0.
  After a hand-made duplicate, an unrelated `declare` rewrote the file without the first value, and `previous` did not show it.
  If the changed field is the last key, the merged file lacks a comma and is already refused.
- Partly a recorded decision: RV-004 F-14 **tolerated** duplicates in `index.json`, because a dropped mapping leaves an
  unexplained file, which is refused. That holds for the index. It does not hold for entity files, which F-14 did not
  consider. Its cost argument (a custom visitor) has gone, since `src/input.rs` has one.
- Severity: minor. The document says outside edits are not protected, but both stores in use are in git (DEC-062, readable file names).
- Repair: move the strict visitor to a leaf module used by `input` and `store`, as ADJ-STRUCTURE requires, and read all three
  file kinds through it. In `fix/` no test failed because of this. STD-002's proof: every build writes from a map, which cannot
  hold a duplicate. STD-001: add the case to Corruption.
- Status: verified by execution, repair included

### BEH-5 [minor] A refusal should suggest something that works; four send the caller to a second refusal or an empty answer
- Sources: TEXT-1, TEXT-2, TEXT-4 (minor), TEXT-10 (nit)
- Where: src/dsl.rs:543-547; src/error.rs:524-531, :573-577; src/predicate.rs `parse_condition`; docs/cli.md:156
- Evidence:

  | typed | advice | following it |
  |---|---|---|
  | `q 'a!=1,2'` | "write two conditions or use -j" | `q 'a!=1' 'a!=2'` is refused: "one != per field" |
  | `q --limit all` | "use receptacle get to read everything" | `get` needs every id |
  | `{"a":{"$not":{"$eq":1}}}` | "unknown predicate operator: $not" | `$not` exists, one level up |
  | `{"a":{"$gt":1,"lt":5}}` | "compare the whole object with `$eq`" | matches nothing; the fault is a missing `$` |

- Consequence: an extra call or two, or giving up on an operator that exists.
- Repair: (1) "use -j", naming `$not` around `$in`; (2) "give --limit a number at least as large as the store"; (3) use the
  existing misplaced-operator message in this direction; (4) name the key that lacks `$`.
  Pinned text must change: tests/dsl.rs:667, 676, 720, 926; tests/some.rs:261; the test at src/error.rs:1405, which
  requires sentence (2) to point at `get`.
- Status: verified by execution

### BEH-6 [minor] "no store" should mean there is none; it is also printed for a store that cannot be reached
- Sources: TEXT-5
- Where: src/store/mod.rs:194 (`exists`), :202, :278 (`is_dir()` is false for any error)
- Evidence: after `chmod 000 d`, `-C d get a` prints `no store at .../d/.receptacle`, exit 1. A regular file named `.receptacle` gives the same text.
- Consequence: an agent in a sandbox concludes that nothing was recorded. The exit code is right.
- Repair: say "no store" only for `NotFound`; report any other error, or a non-directory, as itself.
- Status: verified by execution

### BEH-7 [minor] `priority>=3` should not answer "nothing"; it filters on a field named `priority>`
- Sources: QUERY-3
- Where: src/dsl.rs:98-114
- Evidence: with priorities 3 and 5 stored, `q 'priority>=3'` answers `objects:[]`, exit 0.
- Against it: the guide says range bounds need `-j`, and that an unknown field name answers empty. DEC-039 (short-form
  refusals) refuses only what the specification cannot spell, and a field named `priority>` can be spelled.
- For it: RFC-001 (the usability study) ranks silent wrong answers first, and records `$gt` as the first guess at a range in 2
  of 3 domains.
- Repair: refuse `=` after a field ending in `<` or `>`, naming `$gte`/`$lte` after `-j`. Amend DEC-039.
- Status: verified by execution; the change is the user's decision

### BEH-8 [minor] `-C DIR conventions` should read DIR's conventions; with `..`, a symlink or a missing DIR it reads the caller's
- Sources: SHELL-1 (minor), SHELL-4 (nit)
- Where: src/main.rs:161-167; src/conventions.rs:89-100
- Evidence: from `repo`, which has a set `mine`, `-C ../other conventions`, `-C link conventions` and `-C typo conventions` all list
  `mine`. Run inside `other`, `conventions` does not.
- Consequence: contradicts IMP-022 (the `-C` flag): "a store and its conventions never come from different checkouts". It
  needs a target that is not itself a checkout.
- Repair: resolve the start directory before the `.git` walk; refuse an explicit `-C` that does not resolve; keep the fallback for
  a deleted current directory. All tests pass. STD-003: printed paths become resolved paths, so new assertions must resolve
  the temporary directory on macOS.
- Status: verified by execution, repair included

### BEH-9 [minor] Exit 1 should admit that a write may have been made; the exit tables say only that the store could not be written
- Sources: SHELL-2
- Where: src/learn.rs (Exit codes); docs/cli.md:282-285
- Evidence: `append a body FULL >/dev/full` exits 1 and `FULL` is stored. A closed pipe exits 1 with no message, also stored.
- Correction to SHELL-2: the ambiguity is not undocumented. store-format.md and docs/cli.md both say a write "may have
  committed" without a response, but name only a process that dies. DEC-004 requires the stdout case to be
  documented, and neither exit table has it.
- Consequence: a retried `append` adds the text twice.
- Repair: one clause in both tables. docs/cli.md also omits "a conventions set could not be loaded".
- Status: verified by execution

### BEH-10 [minor] An id should stay inside the completeness notice; a line break in it ends the line
- Sources: QUERY-2, TEST-Q-4
- Where: src/render_markdown.rs:224 (`code_span`); src/render_tsv.rs
- Evidence: a reference to `"gone\nq-fake\tInjected"` prints a second line, `q-fake<TAB>Injected`, which a TSV reader takes for a row. A
  target `"x\n\n```\ny"` puts an opening fence in the notice, before the entity's heading. An entity whose id is
  `> truncated: x` lists as a row starting with `>`, which docs/cli.md tells programs to skip.
- Consequence: contradicts DEC-009 (Markdown output): "ids are delimited safely". The low end of minor: such ids are rare.
- Repair: escape `\n` and `\r` in `code_span`. In `fix/` both cases stay on one line and no test failed for it. Document
  the leading `>`, or escape it in the first cell.
- Status: verified by execution, repair included (except the leading `>`)

### BEH-11 [minor] Two documents should describe layered conventions; they describe one built-in set
- Sources: TEXT-3
- Where: docs/cli.md:229, :442-446; docs/store-format.md, "Conventions live outside the store"
- Evidence: cli.md says "it is one shipped set". `conventions` lists a project's `mine.md` above the shipped set.
  store-format.md still calls the loader "tracked by IMP-013", which is resolved. The guide and `--help` are right.
- Repair: correct both.
- Status: verified by execution

### BEH-12 [nit] Three kinds of damage that no build produces are handled worse than documented
- Sources: STORE-A-6, STORE-B-5; STORE-A-4, DUP-2 (behaviour); STORE-A-8
- Evidence and repair:
  1. A `journal.commit` manifest without `index.json` in `puts` is replayed. With `"removes":["index.json","a.json"]` the store
     is emptied, exit 0. Repair: require it in `Manifest::validate`. STD-002's proof: every revision of journal.rs since
     format 3 puts the index, and so does `scripts/rename-entity-files`.
     Three unit tests use manifests without an index and need new fixtures: `a_manifest_refuses_a_basename_the_store_reserves`,
     `a_manifest_refuses_a_duplicate_and_an_overlapping_entry`,
     `recovery_refuses_a_symlinked_staged_file_before_replaying_anything`.
  2. A FIFO in place of `a.json` hangs `get a` while it holds the lock. Repair: ADJ-STRUCTURE's ADJ-2, one file
     reader that refuses a non-file.
  3. The document says recovery removes any `.tmp` name. `x.tmp.tmp` is refused, and `\xff.tmp` reports "No such file or
     directory". DEC-004 asks for the narrow rule, so correct the document.
- Severity: 1 and 2 lowered from minor. The journal is transient, git cannot store a FIFO, and accidental damage would have to leave
  valid JSON that lacks exactly the index. Both are cheap when the file is open anyway.
- Status: verified by execution; repairs 1 and 2 included

### BEH-13 [nit] A refusal should identify the object at fault; two do not
- Sources: WRITE-3, TEXT-9, QUERY-7
- Where: src/declare.rs:300-305; src/order.rs:71-83
- Evidence: `[{"title":"one"},{"title":"two","status":"DROP"}]` is refused for "new entity 6b9V9RKn", an id made up for that run.
  `q --order n` says "cannot order by n: an array has no ordering", without the entity.
- Repair: "a new entity without a rec_id", with its position; add the id to `UnsortableValue`.
- Status: verified by execution

### BEH-14 [nit] Small untrue statements in the guide, a comment and one message
- Sources: TEXT-6, TEXT-7, TEXT-8, TEXT-11, WRITE-4
- Evidence and repair:
  - The guide says `--refs` refuses a field holding anything else. It adds to any array, as DEC-048 decides. Correct the guide.
  - The guide offers `--ids` as an escape for numeric-looking ids. With id `"5"` stored, `q rec_id=5 --ids` answers empty; `q 5`
    and `--from=5` work. DEC-035 (the value rule) says the same wrong thing, so amend both.
  - "A $not of a predicate every entity matches is refused" holds only for the shapes DEC-027 lists. Correct the guide and docs/cli.md.
  - `apply`'s comment says `previous` is `null` for a creation. It is absent.
  - `help --help` answers "unknown command: --help".
- Status: verified by execution, except the comment (by reading)

### BEH-15 [nit] Whitespace is mishandled in two places
- Sources: QUERY-4 (minor), QUERY-6 (nit)
- Evidence: `{"title":" "}` renders as `##  ` with no id. `q 's= 5'` compares the number 5, not the text " 5".
- Severity: QUERY-4 lowered; a blank title is unlikely, and `-i` or `q` shows the id.
- Repair: test `text.trim().is_empty()` in `heading` (in `fix/`; no test failed for it). Keep text that has outer whitespace in `dsl::value`.
- Status: verified by execution; the second repair by reading

### BEH-16 [nit] An empty id is refused in some arguments and reported missing in others
- Sources: DUP-3 (minor, behaviour)
- Evidence: `--from=`, `--refs ""` and a declared `""` exit 2. `delete ""` and `get ""` answer `"missing":[""]`, exit 0.
- Severity: lowered. Nothing is lost, and the reply does report the empty id, as it does any unknown one.
- Repair: if the user wants one rule, refuse everywhere. No entity can have an empty id, so no valid call breaks.
- Status: verified by execution

### BEH-17 [nit] A checkout whose `.config` is a file cannot use `conventions`
- Sources: SHELL-3 (minor)
- Evidence: with `.git/` and a regular file `.config`, `conventions` and `conventions hygiene` exit 1, "Not a directory".
- Severity: lowered. SL-008's notes (Gap A) chose this deliberately, the failure is loud, and it needs a Kconfig project
  such as Linux. The ruling did not consider that such a `.config` is legitimate.
- Repair: treat the layer as absent only when `.config` itself is not a directory.
- Status: verified by execution; the change is the user's decision

### BEH-18 [nit] The format document should state that a symlinked `lock` is followed
- Sources: STORE-A-5 (minor), STORE-B-7 (nit)
- Evidence: with `lock -> ../outside`, `q` exits 0 and creates `outside`. As a code defect this is rejected; see section 2.
  RV-004 says the exception is "stated in the portability note". It is not: store-format.md lists "a symlinked entry" as
  corruption without exception.
- Repair: one sentence in store-format.md.
- Status: verified by execution

## 2. Rejected or downgraded

| key | ruling | evidence |
|---|---|---|
| STORE-A-5, STORE-B-7 as code defects | rejected | RV-004 F-15 tolerated exactly this: no bytes pass through the lock, and tampering is outside the threat model. A dangling link creating an empty file does not change that. Only the document gap survives (BEH-18). |
| STORE-A-7, STORE-B-6, DUP-1, the `index.json` part | rejected as a defect | RV-004 F-14 tolerated it, and its reasoning holds for the index. It is fixed in passing by BEH-4. |
| TEXT-6, as behaviour | rejected | DEC-048 decides it. Only the guide is wrong (BEH-14). |
| WRITE-1 | blocker to major | See BEH-1. |
| STORE-A-2, STORE-B-2 | major to minor | Two faults needed; see BEH-2. |
| STORE-A-6, STORE-B-5, STORE-A-4, DUP-2 | minor to nit | No build or git operation produces the damage; see BEH-12. |
| QUERY-4, DUP-3, SHELL-3 | minor to nit | See BEH-15, 16, 17. |
| SHELL-2, "not documented anywhere" | corrected | Two documents state the general ambiguity; see BEH-9. |
| STORE-A-3's first repair (fsync at the end of `clear`) | rejected | A process can die between `rmdir` and the fsync. |

No finding was raised. Agreement between reviewers was not counted as evidence.

## 3. Systemic causes

1. **Stored files are read by weaker rules than requests or staged files.** BEH-4, BEH-12 (FIFO, manifest). Each reader was
   written separately; ADJ-2 and ADJ-3 are the structural side.
2. **Protocol rules were applied to the ordinary path and not to the path that resumes it.** BEH-2: `commit` and
   `initialise` sync correctly; `recover` and the retry do not. The crash suite aborts processes, so by design it cannot see this.
3. **Numbers pass through library defaults that nobody chose or tested.** BEH-1, BEH-3. DEC-006 requires exact comparison, but
   no record or test covers whether the operands are exact.
4. **Message and guide text is pinned as a string, not checked by following it.** BEH-5, BEH-9, BEH-11, BEH-14. Tests
   hold the wrong advice in place (tests/dsl.rs:667, src/error.rs:1405).

## 4. Remediation order

| group | contents | size | depends on | user decision |
|---|---|---|---|---|
| 1 | BEH-1: the feature, a round-trip test, a sentence in store-format.md | one commit | none | none |
| 2 | BEH-2 (a) and (b): two fsyncs, named boundaries, crash tests | one commit | none; easier after ADJ-1 (the `step` helper) | none: it restores DEC-003 and DEC-004 |
| 3 | BEH-2 (c): one fsync per write | one commit | 2 | D1 |
| 4 | BEH-4, BEH-12, BEH-18: strict leaf parser, one file reader, manifest rule, document | one slice | ADJ-1, then ADJ-3, then with ADJ-2 (same files) | D2 |
| 5 | BEH-3: refuse oversized integers in requests and in the short form | one commit | 4 (same parser) | D3 |
| 6 | BEH-5, 6, 9, 11, 13, 14: messages and documents | one or two commits | none | none; BEH-14 amends a sentence in DEC-035 |
| 7 | BEH-8: resolve `-C` | one commit | none | none |
| 8 | BEH-10, BEH-15: rendering | one commit | none | none |
| 9 | BEH-7, BEH-16, BEH-17 | one commit each | BEH-16 with ADJ-STRUCTURE's `Id::parse` | D4, D5, D6 |

Group 4 is one slice because STD-001 and STD-002 apply to all of it, and one review of the Corruption section covers it.

### Decisions for the user

- **D1. Should every write pay one more fsync so that a power loss cannot leave two journal directories?** Recommend yes. It
  makes a documented invariant true, for about 20 ms on a write of about 180 ms (measured under load). Otherwise,
  document the case and the manual `rmdir`.
- **D2. Should the loader refuse three things it now accepts: duplicate keys in stored files, a non-file entry, and a
  committed manifest without `index.json`?** Recommend yes, with no version bump. This replaces RV-004 F-14's toleration.
- **D3. Should an integer beyond 64 bits be refused at exit 2?** Recommend yes; advise a string.
- **D4. Should the short form refuse `field>=value` and `field<=value`?** Recommend yes, with an amendment to DEC-039.
- **D5. Should an empty id be refused everywhere?** Recommend yes, at low priority. This also answers ADJ-STRUCTURE's question.
- **D6. Should a regular file named `.config` count as "no project conventions"?** Recommend yes, for that one case.
