# Entities record when they were created and last updated

## Context

An entity stores only the fields its author declared, so a store cannot answer "what
changed since last session" or "newest first" (IMP-026). Agents write dates by hand
instead: 25 of 205 entities in one store, 22 of 84 in another. File modification times do
not survive a copy or a checkout. receptacle knows both times whenever it writes.

## What changes

receptacle records, for each entity, when it was created and when it last changed. A caller
can read those times and order and filter a selection by them.

## In scope

- Recording both times on every command that writes an entity: `declare`, `append` and
  `replace`. All three already go through `declare::apply`.
- Reading, ordering and filtering by them, in the JSON specification and the short form.
- What entities written before this change report.
- The store format document, the CLI guide, `receptacle learn` and the implementation brief.

## Out of scope

- **Authorship.** Who wrote a record is a separate fact with no source: receptacle has no
  notion of a caller.
- **History.** One creation time and one update time, with no log of versions and no times
  per field.
- **Deleted entities.** Deletion leaves no record, so "what was deleted since" stays
  unanswerable.
- **Migration or backfill.** No time is invented for an existing entity.
- **Readable filenames**, the other format-related part of IMP-003.

## Constraints

- **David's existing stores should stay readable.** DEC-022 offers no migration, so a
  `format_version` bump makes them unreadable. The design should avoid one, or say how those
  stores are carried across.
- **Older builds need no support.** David is the only user of 0.5.0 (David, 2026-12-30), so
  what an older build does to a store with times in it does not count for or against a
  design.
- **STD-001**: `docs/store-format.md` changes in the same change as the format.
- **STD-002**: recovery publishes a committed batch before the loader validates it. If the
  loader starts refusing malformed times, the design must either bump the version or prove
  that no batch an earlier build committed becomes refusable.
- **ADR-001**: an entity's fields belong to its author, and `rec_id` is the one reserved key.
  Reserving another needs a reason of the same weight, and may need an ADR change.
- **No clock below the shell.** `src/declare.rs` and `src/predicate.rs` state that they read
  none. The time has to arrive as an input, as generated ids do through `IdSource`.
- **A write that changes nothing stays a no-op.** An `unchanged` entity is not written today,
  and comparing entities must not start seeing the times as a difference.

## Evidence on the format

Established while scoping, by reading `src/store/index.rs` and running the published 0.5.0:

- 0.5.0 reads an `index.json` that has an extra top-level member, and ignores it.
- 0.5.0's next write of any kind drops that member, because each commit rewrites the index
  from what was parsed.
- An unknown file in `.receptacle/` is refused as corruption, so a separate file of times
  would lock older builds out.

By reading only, not run: a time stored inside an entity file would survive a 0.5.0 write,
because `declare::apply` keeps fields it was not given. 0.5.0 would print it as an ordinary
field and would not advance the update time, leaving it wrong.

## Settled design questions

DEC-052 through DEC-058 settle the seven questions in the design run. The two
reserved entity fields sort with ordinary keys. Missing values sort last in
both directions. Default output omits the times. Older entities acquire only
an update time on their first actual edit. A command shares one UTC reading
across its batch and accepts clock rollback.

## Assumptions

David assumes his existing stores use neither reserved name at entity roots.
A collision in another store can hide or overwrite caller data. Document how
to rename such fields with the older writer before upgrading.

## Risks

- **Output changes for every caller** if times appear unasked in `get` and `query`. It would
  also make those replies differ between runs, which the README and fixture tests compare
  byte for byte.
- **A tightened loader rule** can make a store unreadable after a crash (STD-002).

## Affected surface

The design's code impact table and design-target selectors name the changes.
Exercise the store, sort order and JSON specification through existing interfaces.

## Done when

- A store answers "what changed since T" and "newest first" in one call each, in both the
  JSON and the short form.
- Every actual change through `declare`, `append` or `replace` records the command's UTC
  second, even when equal to or earlier than the previous reading. An unchanged declaration
  preserves the stored entity.
- DEC-052 through DEC-058 govern reserved root fields, write refusals, explicit reads,
  legacy data and like-type number and string ranges in JSON with inclusive `--since` in
  the short form. Document legacy name collisions and amend ADR-001 and DEC-047.
- Format 3 stores and committed batches from 0.5.0 open without migration. Entities
  without either field report neither until an actual edit sets the update time.
- Tests control the clock rather than read it.
- `docs/store-format.md` describes what is stored, and the STD-002 obligation is discharged in
  the design.
- `receptacle learn` teaches both questions.
