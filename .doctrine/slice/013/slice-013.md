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

- **Existing stores should stay readable.** DEC-022 offers no migration, so a
  `format_version` bump makes every existing store unreadable. The design should avoid one,
  and must say why if it cannot.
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

## Open questions for the design

- **OQ-1: where the times live.** The main decision; the others follow from it.

  | Home | For | Against |
  | --- | --- | --- |
  | Reserved fields in the entity file | `select`, `order` and `where` already work on fields | takes names from authors; must be kept out of equality, `previous` and declarations; goes stale under an older build |
  | A member of `index.json` | the author's fields are untouched | needs its own way into `select`, `order` and `where`; an older build's write erases every time |
  | A new shape for entity files | separates the author's data from the store's | needs a version bump |

- **OQ-2: how a caller names a time** without colliding with their own `created` or `updated`
  field, and whether times appear in output that did not ask for them.
- **OQ-3: what a caller may declare.** Whether a declaration that supplies a time is refused,
  ignored, or accepted so that a copied store keeps its times.
- **OQ-4: format and precision** of a time, and whether one batch shares a single time.
- **OQ-5: a clock that goes backwards**, so that an update could be earlier than the creation.
- **OQ-6: where undated entities sort**, and whether the existing rule for an absent field
  covers it.
- **OQ-7: mixed versions.** Whether losing or staling times is acceptable when a 0.5.0 build
  writes to a store that has them.

## Assumptions

Both are IMP-026's recommendations. The design should confirm them with David.

- An `unchanged` declaration does not move the update time.
- An entity with no recorded time reports none.

## Risks

- **Output changes for every caller** if times appear unasked in `get` and `query`. It would
  also make those replies differ between runs, which the README and fixture tests compare
  byte for byte.
- **A tightened loader rule** can make a store unreadable after a crash (STD-002).

## Affected surface

`src/store/`, `src/declare.rs`, `src/entity.rs`, `src/select.rs`, `src/spec.rs`,
`src/order.rs`, `src/dsl.rs`, `src/predicate.rs`, the renderers, `src/cli.rs`, `src/learn.rs`, `tests/`,
`docs/` and `receptacle-implementation-brief.org`. Which of these change depends on OQ-1.

## Done when

- A store answers "what changed since T" and "newest first" in one call each, in both the
  JSON and the short form.
- `append` and `replace` move the update time, and an `unchanged` declaration does not.
- A store written by 0.5.0 opens, and its entities report no times until they are written.
  If the design concludes a version bump is needed, that replaces this criterion.
- Tests control the clock rather than read it.
- `docs/store-format.md` describes what is stored, and the STD-002 obligation is discharged in
  the design.
- `receptacle learn` teaches both questions.
