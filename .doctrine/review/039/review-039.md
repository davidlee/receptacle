# Review RV-039 — reconciliation of SL-013

Adversarial-review ledger. Structured findings live in the sister
ledger toml; this prose companion carries the reviewer's framing.

## Brief

Conformance audit of `b41e67a..f1b6000` on `main`, the primary tree, against the
locked design, `plan.toml`, ADR-001, DEC-001, DEC-047, DEC-052 to DEC-058 and
STD-001 to STD-003. The reviewer chartered the phases but had read no code before
this pass.

Lines of attack:

- The equality branch runs before stamping, so a repeat never writes.
- One clock reading per command, taken in the shell, and none for a read.
- Both names are refused on every caller path, and never checked on load or replay.
- Hiding covers every reply that shows an entity by default.
- A range never crosses types, and an impossible demanded range is refused in a
  fixed order.
- The documents match what the built binary does, including on a store that
  already holds the names.
- The tests fail when the behaviour breaks: probes are rerun here, not taken from
  the hand-backs.

## Synthesis

The implementation meets the locked design. Every design target was changed and
nothing outside the targets was (39 paths conformant, none undeclared, none
undelivered). All 21 test criteria pass and `doctrine check gate` exits 0.

How a write works, by reading: `main` supplies the only `SystemTime::now`.
`Stamped` in `src/cli.rs` reads it once per command and hands the result to
`declare::apply`, which compares the folded entity with the stored one first and
stamps only a creation or a change. The stamped entity goes through the existing
write set and journal, so recovery publishes the prepared time.

Evidence gathered here, not taken from the hand-backs:

- The production diff was read in full, with the crash-suite rewrite.
- Seven mutation probes were rerun in a copy: a clock reading per evaluation, a
  strict `--since`, `rec_created` stamped on update, unchanged entities written,
  `previous` keeping the times, the default projection showing them, and the
  `fold` guard removed. Each failed the suite; the unmodified copy passed.
- The built binary was run on a store written by the published 0.5.0, one entity
  of which already used a reserved name, and 0.5.0 was run on the result.

`assert_whole_batch` in `tests/durability_crash.rs` was rewritten in PHASE-06. The
new form compares the exact bytes of every file and the directory listing, which
covers each assertion it replaced.

### Standing risks

- **macOS (F-4).** The slice has not run there. Read the macOS job after the first
  push of these commits.
- **Legacy names.** A store that already uses either name at an entity root must
  rename the field before upgrading. The user assumes none of theirs does; only
  one filesystem was searched.
- **The times are not a change cursor.** Clock rollback, and a first declaration
  that waits for the lock, can both put a later commit before a cutoff. The guide
  states the rollback case.

### Accepted tradeoffs

- With an unrepresentable clock, a batch that is also invalid exits 1 (F-2).
- An older version leaves `rec_updated` out of date. Older builds need no support.

## Reconciliation Brief

### Per-slice (direct edit)

1. `design.md` sec-3, "Which values reach the caller" (F-1): add that a
   traversal's `edges` name the field a reference sits under, reserved or not, and
   that only a store that already used the name can show one there.
2. `design.md` sec-3, same list (F-3): "TSV keeps its existing id default" becomes
   "TSV keeps its existing default of id and `title`".
3. `design.md` sec-3, "One predicate for both interfaces" (F-3): a repeated
   `--since` is refused by the argument parser, with exit 2 before store access.
   The filter's own diagnostics cover a conflict with another condition on the
   field.

### Governance/spec (REV)

None. ADR-001 was amended by REV-004 and DEC-047 by its dated note, and the code
matches both. STD-001 is met: `docs/store-format.md` changed with the format, and
this audit extended it (F-1, F-6).

## Reconciliation Outcome

### Direct edits applied

All in `.doctrine/slice/013/design.md` sec-3, locked and amended in place. The design
run was not resumed.

- "Which values reach the caller": a traversal's `edges` name the field a reference sits
  under, reserved or not, and only a store that already used the name can show one (F-1).
- The same list: TSV's default is id and `title` (F-3).
- "One predicate for both interfaces": the argument parser refuses a repeated `--since`;
  the filter's diagnostics cover a conflict with another condition (F-3).

### REVs completed

None needed.

### Resolved without a reconcile write

- F-2: aligned. The code follows the design.
- F-4: tolerated. macOS is unproven until CI runs after a push; read that job then.
- F-5, F-6: fixed during the audit, in `8a57a3e`.
