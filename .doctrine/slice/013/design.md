<!-- doctrine:section sec-1 -->
## What the store remembers

After a session, you can ask which entities changed and read the newest ones first. Receptacle records the time when a command creates an entity or changes its contents. A copy or checkout carries the times with the entity. A deletion removes them with it. There is no independent history.

For example, an entity created at 03:20:32 UTC and edited five minutes later has this shape on disk.

```json
{
  "rec_id": "note",
  "body": "revised",
  "rec_created": "2026-12-30T03:20:32Z",
  "rec_updated": "2026-12-30T03:25:32Z"
}
```

The same entity in a default query or a plain get contains just `rec_id` and `body`. To see the update time, use `get note --field rec_updated` or name it in a selection. To filter or sort on it, use the stored value directly. A caller can ask which notes changed without adding a column to the answer.

### Who owns the fields

DEC-052, DEC-054 and DEC-055 reserve these two names at the root of each entity. This includes a nested declaration that becomes an entity in its own right. An ordinary embedded object such as `{"source":{"rec_updated":"yesterday"}}` keeps its contents verbatim. Only `rec_id` identifies an entity or reference. The amendment to ADR-001 must preserve that distinction.

Keeping times alongside user fields makes the existing field lookup available to filters, ordering and explicit reads. Keeping them in the index would require joining the index to the entity at each of those boundaries. The cost of the field choice is that a default projection must now omit the two keys. The same rule applies to the old entity in the write receipt so a caller can declare it again. Amend DEC-047 to describe that omission.

### What happens on upgrade

Keep format version 3. An absent time stays absent on read. David assumes his stores contain neither reserved name at an entity root. A reviewer reported no such keys in 58 pre-rename stores found under David’s home directory on one filesystem, seven levels deep, excluding `.cache`. The search found no `.receptacle` stores. Other locations remain unchecked. Before upgrading a store that uses either name, its owner should rename the field with the older writer. Even a well-formed UTC string carries no evidence of who supplied it. A collision hides caller data from default reads and an update can overwrite it.

Recovery publishes the bytes of an already committed batch before validation. Consider an old batch containing an entity whose `rec_updated` is an array. Recovery publishes the entity, the loader accepts it, and an explicit field selection returns the array. The new write restriction applies to caller operations only. Loading, replay and indexing impose no new field check, so every previously valid pending batch remains loadable under STD-002. Document the reservation, collision and recovery behaviour in `docs/store-format.md` alongside the implementation under STD-001.
<!-- doctrine:section sec-2 -->
## When a write records a time

A declaration, append or replacement samples the clock once on first evaluation. Each entity earns its update time separately. For example, if a batch edits a note, repeats its existing tag declaration and creates a linked source, the note and source share an update time. The tag keeps its old time and its file stays untouched.

### One reading per command (DEC-053 and DEC-056)

Pass a clock function from `main` alongside the roots provider through `dispatch` and `execute` to `Request::run(self, store: &Store, now: &dyn Fn() -> SystemTime) -> Result<String, Error>`. Production supplies `SystemTime::now` in `main` alone. The roundtrip helper passes a fixed function directly to `run`. Pass the function into a per-invocation adapter for the three writers. The adapter owns an initially empty `OnceCell<SystemTime>`. Its first `recompute` calls `get_or_init(now)`, converts that instant to `CommandTime` and passes it to the writer's snapshot calculation and receipt helper. Later evaluations reuse the instant. Reads and deletion never invoke the clock. A first declaration can run against an empty snapshot before initialisation and again under the lock after recovery. Both evaluations use the same value. A new invocation takes a fresh reading.

Use a small time module with a private representation and a constructor from a supplied instant. Use the Rust `time` crate with formatting and parsing enabled for UTC conversion and calendar checks. Pin a release compatible with the repository toolchain in Cargo.lock. Only the shell reads the system clock. Tests supply fixed instants through the same conversion. No environment override is needed.

Emit exactly four year digits, two each for month, day, hour, minute and second, literal punctuation and a terminal Z. Discard subseconds. A clock outside the representable four-digit year range returns `Error::Clock` with an operational diagnostic and exit 1 before any write. An invalid caller cutoff still returns exit 2. Never substitute the epoch or clamp to the prior value. The recorded second identifies the command's clock reading. Lock contention and clock changes can reverse the order in which those readings appear on disk.

Under DEC-001, `Reject` always means invalid caller input. Change the shell trait to `fn recompute(&mut self, snapshot: &Snapshot) -> Result<Computed<Self::Value>, Error>`. Both calls in `Store::run` already propagate `Error` with `?`. The pure declaration and selection functions still return `Reject`. Use the existing `From<Reject>` at the command boundary, wrapping a fallible tail expression in `Ok(...?)` where needed. Add the clock variant to the operational arm of the exit mapping and implement its display. The empty-store precheck fails before initialisation on an invalid instant. A bad clock on an existing store leaves the requested batch uncommitted.

### Refuse caller operations before merging (DEC-054)

Use one case-sensitive reserved-name check. In `declare::fold`, check each field before merging its operation. All declarations, including generated roots and nested entities, reach this loop. Reject set and drop alike, including null or an identical stored value. In the append and replace constructors check the target beside the identity guard, so a missing target or incompatible value cannot mask the refusal. Leave extraction and ordinary embedded data alone. A refusal names the field, exits 2 and cancels the batch.

Never scan arbitrary stored keys for forbidden writes. A declaration inherits old fields from the snapshot. Those inherited values are legitimate inputs to the comparison.

### Decide once per folded entity (DEC-057)

The comparison decides whether the sampled instant reaches disk.

```mermaid
flowchart TD
    A[Normalise and validate caller operations] --> B[Fold by entity id]
    B --> C[Apply operations to a copy of the old fields]
    C --> D{Already stored?}
    D -->|No| E[Set both times and enqueue creation]
    D -->|Yes| F{Candidate equals stored entity?}
    F -->|Yes| G[Report unchanged and enqueue nothing]
    F -->|No| H[Set update time and enqueue replacement]
```

Pass the reading through the shared receipt helper into the pure core.

```rust
pub fn apply(store: &Entities, batch: Batch, at: &CommandTime)
    -> Result<Outcome, Reject>
```

Keep the equality branch in `declare::apply` ahead of stamping. Its candidate already includes the old times because the fold starts with a clone and callers cannot target those keys. Compare the whole candidate with the old entity using existing structural equality. Stripping times from only one side would turn repeats into updates.

On creation, insert both strings. On update, replace only `rec_updated`, retaining the exact prior creation value or its absence. For the receipt, copy the old entity and remove just the two root keys from the copy. Compact receipts still omit the whole old-value list. A plain reference never updates its target. A hoisted child whose body changes can therefore advance while its parent retains the same reference and stays unchanged.

The ordinary write set carries the stamped bytes into the same journal as the content. A failure before commitment leaves neither change visible. Recovery after commitment publishes the prepared values without sampling a new time. Deleting and later recreating an id starts a new pair of times.

The clock is sampled on evaluation. In an existing store this follows lock acquisition. The initial empty-store check precedes locking, so another writer can still delay publication across a cutoff. An accurate clock cannot guarantee that a time filter sees every later commit.

### Write witnesses

- **Two evaluations, one reading.** Drive a first write through the empty-store precheck and locked pass. Count one clock sample and compare the stored times across a mixed batch with the injected value.
- **No-op after a clock tick.** Reapply the original input at a later instant. Require an empty write set, unchanged counts and identical file bytes. Repeat on a legacy entity, then change it and require only an update time.
- **Ties and rollback.** Edit twice at the same second and once at an earlier second. Check the actual content, status, receipt and persisted fields at every step. Include append and replace.
- **Atomic refusal.** Put a forbidden nested declaration after a valid edit. Check exit 2 and unchanged stored bytes. Exercise each reserved name with each writer, including a drop, plus an ordinary embedded object that must round-trip.
- **Recovery.** Interrupt after commitment, reopen under a different clock and compare both fields with the prepared batch. Replay a legacy batch with an arbitrary reserved value and verify explicit access.
<!-- doctrine:section sec-3 -->
## Finding changes and reading the result

These calls request the same changed entities, including changes at midnight on 29 December UTC. Each returns the id, body and update time.

```sh
receptacle q --since 2026-12-29 --order rec_updated:desc --select body,rec_updated
receptacle query '{
  "where": {"rec_updated": {"$gte": "2026-12-29T00:00:00Z"}},
  "order": [{"field": "rec_updated", "direction": "desc"}],
  "select": ["body", "rec_updated"]
}'
```

Both examples return at most 100 entities by default. With 101 matches the oldest falls outside this newest-first page. Check `truncated` and `truncation_reasons` before advancing a cutoff. If the result limit was hit, rerun with a larger `--limit` or JSON `limit` until the answer is complete. Only a declaration that observed an absent store can sample before taking the lock. Another command can initialise the store and a reader can see it before that declaration commits with its earlier reading. With an existing store, a reader waits on the same lock as the writer.

Remove the filter for the newest 100 entities across the store. The existing sort visits missing times last in either direction and breaks ties by ascending id. A date starts at UTC midnight. A caller working in Melbourne must convert local midnight to UTC before supplying a full time. An inclusive boundary can repeat an entity seen in the last second. A clock that went backwards can place a later edit before the cutoff. There is no reliable change cursor here.

### One predicate for both interfaces (DEC-058)

Add an optional string to the shared selection arguments and DSL flags for q and r. Include it in the existing whole-specification exclusivity check for `-j`. Accept a single `--since` and pass its original spelling to the filter builder. Preserve the existing meaning of positional words and shell punctuation.

Accept exactly `YYYY-MM-DD` or `YYYY-MM-DDTHH:MM:SSZ`. Check ASCII widths, separators and real Gregorian dates using the same calendar module as the writer. Hours run from 00 through 23 and seconds from 00 through 59. Reject invalid dates, local datetime strings, offsets, fractions, whitespace and trailing text before store access with exit 2 and both accepted shapes in the diagnostic. Expand a date to midnight and emit a string operand. The JSON operators take ordinary strings verbatim.

Insert the bound alongside the other conditions in `dsl::Filter`. For example, `--has rec_updated --since 2026-12-29` emits one field object containing both `$exists: true` and `$gte`. The argument parser refuses a repeated `--since` with exit 2, before store access. Reuse the filter's existing diagnostics for a conflict with another condition on the field. DEC-046 routes the combined filter to `where` for an ordinary query and `keep` for a walk. A walk can therefore reach a recently changed child through an older parent. The new flag spends no traversal budget of its own.

### Range semantics

Represent a bound as a direction, an inclusive bit and a number or string operand in the parsed field condition. Map `$gt` and `$gte` to open and closed lower bounds and `$lt` and `$lte` to open and closed upper bounds. Refuse any other operand type for these operators at parse time, including inside a negation. The predicate core receives values only.

| Field and bound | Comparison |
| --- | --- |
| Two numbers | Use `numeric::compare` for exact ordering of the represented values (DEC-006). |
| Two strings | Compare UTF-8 bytes in lexical order, as ordering already does. |
| Absent field, mixed types, null, boolean, array or object field | The individual condition fails. Existing logical operators act on that result. |

For example, `{"score":{"$gte":1,"$lt":2}}` accepts 1.0 and excludes the string "1". Structural equality still distinguishes 1 from 1.0. The predicate must never infer a range match from the cross-type ranks used for sorting. Fixed-width UTC strings sort chronologically. An arbitrary legacy string participates lexically even when it spells an impossible date.

### Refusing impossible conditions

Extend the existing per-field contradiction check under DEC-027. Preserve its demand rules through logical connectives, existing diagnostic precedence and store independence. Check the new cases in fixed operator order so rearranging keys cannot change the explanation.

1. Keep empty `$in`, empty `$refers` and `$exists:false` checks first. For a pinned `$eq` value, check `$ne`, `$in`, `$contains`, `$refers`, then `$gt`, `$gte`, `$lt`, `$lte` in that order. Use `Condition::holds` and the existing wording, for example `$gt is not satisfied by the $eq value`.
2. With `$in` alone as the finite bound, remove members excluded by `$ne`, retaining its existing refusal if none survive. Test each of `$contains`, `$refers`, `$gt`, `$gte`, `$lt`, `$lte` independently against the survivors in that order. Use the first failed operator, for example `$gte is not satisfied by any value $in lists`. Different members may witness different conditions.
3. Stop there. Without equality or membership, contradictory bounds such as `{"n":{"$gt":8,"$lt":2}}` parse and match nothing. With `{"n":{"$in":[1,9],"$gt":2,"$lt":8}}` each bound has a witness and the result is also empty with exit 0. A demanded `{"n":{"$eq":2,"$gt":2}}` fails with exit 2 before store access. Under a single negation this last contradiction is allowed.

### Which values reach the caller (DEC-055)

Filtering and ordering use the complete stored map. Apply visibility only to the final response. Share a field-selection helper between JSON projection and Markdown. With no field list, it admits identity and all ordinary fields. With a list, it admits identity and each named field that exists. Never strip keys recursively.

- Plain get and query use the default projection. Explicit selection can return either time. Selecting only a missing time leaves the id. A direct field read retains the existing absent-field refusal.
- Markdown enumerates attributes independently. Suppress implicit time attributes even when showing fields. Naming a time as the heading counts as an explicit request for that heading only. An explicit selection still limits the heading. TSV keeps its existing default of id and `title`, and emits an empty cell for a requested missing field.
- A traversal's `edges` name the field each reference sits under, reserved or not. Only a store that already used a reserved name can show one there, because receptacle's own values hold no references.
- Ordering, existence and range predicates never add output fields. Keep the envelope and compact behaviour under DEC-019. Leave the stored entity untouched when constructing projections and receipts.

### Query witnesses

- **Result cap.** With 101 qualifying entities at distinct seconds check the default 100, the omitted oldest id, the truncation reason and the complete answer at limit 101.

- **Two spellings, one answer.** Seed a legacy note, two tied updates, an older edit and a later edit. Compare JSON and short answers at the exact cutoff and a UTC date, then remove the filter and check descending order, id ties and the legacy tail.
- **Strict and inclusive endpoints.** Exercise all four operators on both domains, absent fields, null, mixed types, negative numbers, integers around 2^53 and equivalent numeric spellings. Compare results to hand-written expected ids. Check separate witnesses and pinned equality above. Preserve exit 0 and an empty answer for `{"v":{"$in":[["x",{"rec_id":"a"}],["y",{"rec_id":"b"}]],"$contains":"x","$refers":"b"}}`.
- **Parsing before access.** Use a missing store with invalid leap days, offsets, malformed operands, equality violating a bound, a repeated flag and a JSON override beside the flag. Check named input errors. Accept leap day in 2024 and reject it in 2026.
- **Walk through a legacy root.** Compare the short directed query with JSON keep and show that moving the predicate to where loses the path.
- **Visibility.** Compare default JSON, receipts, Markdown and TSV against existing fixtures. Request each field explicitly in each applicable format and check a nested ordinary object with the same names.
<!-- doctrine:section sec-4 -->
## Code impact and evidence

The storage and query layers meet at the entity map. The writer inserts two strings before commitment. The predicate sees the same strings as an explicit read. Default projection is the last step, after selection has used the complete entity.

### Design targets

| Files | Responsibility |
| --- | --- |
| `Cargo.toml`, `Cargo.lock`, `src/lib.rs`, `src/timestamp.rs` | Register the time library, command value, fixed UTC formatter and cutoff parser. Share calendar checks and constants. Keep real clock access at the shell boundary. |
| `src/main.rs`, `src/cli.rs`, `src/error.rs`, `src/store/mod.rs` | Change the command trait and its probe, and propagate operational errors. Pass the clock and cache its first reading, handle clock errors and reserved-field refusals, carry the shared short flag and its diagnostic. |
| `src/entity.rs`, `src/declare.rs`, `src/append.rs`, `src/replace.rs` | Guard operations, stamp the final write set and copy caller-visible old values. Update direct core callers and generators to pass a controlled time. |
| `src/select.rs`, `src/render_markdown.rs` | Keep system times out of implicit projections, including the Markdown attribute iterator. Preserve explicit access and heading selection. |
| `src/dsl.rs`, `src/predicate.rs` | Lower the shortcut, parse and evaluate bounds, and refuse contradictory field conditions. |
| `src/learn.rs`, `docs/cli.md`, `README.md`, `receptacle-implementation-brief.org` | Teach the two calls, show a date boundary and a full-time example, explain missing values, ties, rollback and field ownership. In both `learn` and `docs/cli.md`, explain that crossed ranges without equality or membership and different members of `$in` witnessing separate conditions can silently yield no matches (DEC-027). Show the 100-row cap, truncation check and clock rollback alongside the examples. Update the operator list and the default projection contract. |
| `docs/store-format.md` | Specify format 3 additions, optionality, compatibility, recovery and the effects of an older writer. |
| `tests/**` | Extend existing write, query, rendering, compatibility and recovery suites and their shared fixtures. Keep the existing default-output expectations. |

Run fixed-clock command witnesses in process. Use subprocesses to check CLI output and disk invariants that do not depend on a specific second. In `tests/roundtrip.rs` inject a fixed instant through `Request::run` and compare the whole reloaded entity, including both expected literal times on creation. Keep the public projection assertions separate. Update the command implementations in `tests/concurrency.rs` and `tests/durability_crash.rs` to return `Error` and retain their existing interleaving and crash checks. Inject an instant in UTC year 10000 into a valid declaration and require exit 1, an operational diagnostic and no store creation. Repeat on an existing store and verify unchanged bytes. Use an invalid cutoff as the exit-2 control. In `src/main.rs` pass a counting clock with two distinct instants through dispatch and reject any second read on the initial write. Use an existing-store lock barrier to check that evaluation samples only after acquiring the lock.

### Boundaries and alternatives

Time fields need no special branch in the sorter. Reuse `src/numeric.rs` directly in predicates and leave the missing-value and id rules in `src/order.rs`. The JSON specification already delegates both predicate positions to the same parser. TSV and direct field reads already use explicit keys. The journal receives complete entity bytes through the existing write set. The store propagates command errors. It never samples the clock or transforms a recovered time. The journal and index retain their layouts.

The one deliberate change to the core calling convention is the required time input. Update every direct caller, including property tests. In particular, compare permutations using the same instant, then repeat an applied batch with a different instant. Comparing two calls with the same instant alone would miss accidental restamping on a no-op.

### Evidence needed for acceptance

Use the write and query witnesses above together with these cross-boundary checks.

| Contract | Evidence and failure signal |
| --- | --- |
| Compatibility | Load an untouched 0.5.0 fixture, read it, edit one entity and open it again. Check untouched files byte for byte. Inspect the changed file directly for the one update key. A default query alone would hide a spurious backfill. |
| Recovery and durability | Construct a committed format 3 manifest with the older entity shape and another with a colliding name. Recover before the first read, check final bytes and journal removal, then reopen again. Exercise the existing fault-injection suite with a stamped payload. |
| Complete replies | Freeze the prior default query and get envelopes and the compact and ordinary receipts. Verify the old-value entry can be resubmitted and preserves the surviving entity's original creation time. A restored body is a fresh edit. |
| Accurate clock | Convert supplied instants just before and after UTC midnight, including a pre-epoch fractional instant, leap day and year rollover. Verify fixed-width output and round-trip each full emitted string through the flag parser. Use fixed expected literals independent of the formatter. |
| General comparisons | Run the same bounds on ordinary user fields, creation time and update time. Compare filtered results with independently enumerated ids. An entity missing rec_updated fails every range on it, including $lt. |
| Portable evidence | Run `just check` with default and fault-injection tests. Follow STD-003 for resolved temporary paths and UTF-8 filenames. Check the examples against the built binary and compare guide output with the documented JSON. |

### Governing changes and limits

ADR-001 and DEC-047 need the amendments in the storage section before implementation relies on the new exceptions. DEC-019 continues to protect default JSON. DEC-027 applies to demanded field conditions, including the new bounds. STD-001 and STD-002 apply to stored files and recovery. STD-003 governs test portability.

No additional design question is deferred. The observed legacy sample cannot establish compatibility for every store. Older writers can leave the last update stale. If a store carries a pre-existing object or array under a reserved name, ordering by that field can trigger the ordinary unsortable-value refusal. Copying the store preserves its bytes. Re-declaring a default projection into a new store creates new times there.
