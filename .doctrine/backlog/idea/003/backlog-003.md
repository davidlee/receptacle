# IDE-003: A store has no census: an agent surveys an unfamiliar store by scanning every entity

An agent's first act in a store it did not write is a survey — what classes
exist, which fields appear, which relations are used, how many of each. `receptacle`
has no verb for it. The only route is `query {}` with a `select`, then reading
keys off the objects.

Measured cost is small and scaling: three stores of 34 entities took one query
each (the default `limit` is 100), so the survey was cheap and eyeballed. At five
hundred entities it is five pages of output to answer "what is in here".

The census is also what turns a missing discriminator from a nuisance into a
blocker: with `type` populated (IMP-011), `{"where":{"type":"pipe"}}` *is* the
census for the one question that matters most.

## Open questions

- Is a census (a) a new verb, (b) a specification extension (`{"count": …}`,
  `{"fields": …}`), or (c) nothing: an idiom the guide teaches, keeping the
  surface at nine keys?
- If (a), what does it report — id classes by prefix, fields with counts,
  relation labels used, entity total? Each is a different answer to "what is in
  here", and id-prefix classing is exactly the unsound inference IMP-011
  complains about.
- Does a count belong at all, given the envelope already answers "how many" for
  a selection the caller wrote?

## Status

Idea, unscheduled. Nothing in the exercise was blocked by the lack of a census;
it is a cost, not a failure, and the ranking in RFC-001 places it last.

## Provenance

Usability exercise RFC-001: three stores, 34 entities each, surveyed by prefix and
field inspection.

## Update, 2026-12-30: observed in real use, still a cost and not a failure

At least six commands in the usage sample (RFC-001 § *Usage sample*) list the whole
store by `type` in order to survey it, usually with `--limit 500` and a `jq` or Python
tally. metanoia also keeps `start-here` and `vocab` entities by hand, which serve the
same purpose and add meaning a census could not. A listing format (IMP-025) covers
part of this.

## Update, 2026-12-31: what a census could report

RFC-002 places this second, after IMP-028. The review it draws on suggests:

- fields, how often each is present, and the kinds of JSON value seen in it
- common values of a field, with counts
- relations as *source type, field, target type, count*. On the interview fixture the
  largest is `finding`, `part-of`, `cluster`: 20
- how many references a field holds per entity, and how many dangle
- entities with no references in or out
- fields used both for references and for plain values

The relation table answers "which types link to which, and by what field", which no
listing by `type` can.

## Agreed design, 2026-12-31 (DEC-060), to be built without a slice

The shape of `relations` below was replaced the same day: see *Amended* at the end.

This section stands in for the plan. It settles the open questions above.

`receptacle census` takes no arguments and prints one JSON object:

```json
{"entities":66,
 "types":[{"type":"question","count":14,"fields":{"about":6,"body":14,"status":14}}],
 "relations":[{"source":"answer","field":"answers","target":"question","count":7}],
 "dangling":[{"source":"finding","field":"about","count":1}],
 "values":{"status":{"answered":6,"open":8,"settled":8}}}
```

(Shape only: the lists are cut, and the fixture has no dangling reference.)

### Rules

- **The whole store, always.** No filter, limit or truncation, so a type, field or relation
  that is not listed is not used.
- **`type` is only read.** An entity whose `type` is absent or not a string counts under
  `null`, as a source and as a target. Nothing is inferred from ids.
- **`fields`** counts the entities of that type carrying each top-level field, a present
  `null` included. `rec_id`, `rec_created` and `rec_updated` are left out.
- **`relations`** counts reference occurrences, found through `scan_refs`, under the
  top-level field that holds them. One answer to two questions counts as 2.
- **`dangling`** holds the references whose target is not stored, by source type and field.
  They are not in `relations`.
- **`values`** is per field over the whole store. A value is a nonempty string without
  whitespace, either the field itself or an item of its array. A field is listed when its
  one-word uses are at least twice its different one-word values, and then every one-word
  value is listed. `type`, `rec_id` and the two times are left out.
- **Order:** the three lists run by largest count, then by name. JSON objects keep the
  canonical key order.
- **Failures as other reads:** no store is exit 1 and creates nothing. Arguments are refused
  with exit 2. An empty store answers zeros and empty members.

### Where it lands

- A new pure module over `Entities`, beside `src/relation.rs`.
- `src/cli.rs`: the command, modelled on `Get`.
- `receptacle learn`, `docs/cli.md`, the brief. The guide points to the census from its
  warning about a misspelled relation under `$not`, and says that names are complete and
  values are not: a value holding a space is never listed.

### Left out

Grouping by a field other than `type`, values per type, value kinds, unlinked entities, and
a Markdown or listing form. Add one when use shows the need.

### Done when

- On the interview fixture: 66 entities, 15 types, 57 relations, the largest `finding`,
  `part-of`, `cluster` at 20, and `values` holding only `status`, with 7 values over 28 uses.
  (Computed independently from the fixture's data, outside receptacle.)
- Tests cover an untyped source and target, a non-string `type`, a reference repeated and
  nested in a field, a dangling reference, a value exactly at the average of two and one just
  under it, items of an array, and an empty and a missing store.
- Existing tests pass unedited, except pins that list the commands or guide sections.
- `just check` is clean, IDE-003 is resolved, and row 2 of RFC-002 reads "built".

## Built 2026-12-31

- `src/census.rs` is one pure function over `Entities`. `Census` in `src/cli.rs` has no
  fields and no arguments, so nothing can narrow it.
- `fields` includes `type`: the design leaves out only `rec_id` and the two times. Under the
  `null` type its count is therefore the entities whose `type` is not a string.
- Equal counts put the `null` type before the named ones.
- The guide has a new section, "Surveying a store" (`receptacle learn surveying`), and not a
  paragraph under "Querying", because the census is not a query. The name is now pinned
  (DEC-051).
- `tests/census.rs` holds the behaviour, and `tests/fixture.rs` the interview fixture's
  figures, which were recounted by a separate script and matched those above.
- The existing tests that changed are pins only: the guide's list of sections, the commands
  it names, the verbs in `--help`, and the `$not` warning, which now also has to name the
  census.

## Amended 2026-12-31: `relations` nests

David agreed ("yes") after the first census of metanoia (210 entities) came to 10 KB, 77%
of it `relations`: 114 rows over only 6 fields, each repeating four keys.

```json
{"relations":{"answers":{"answer":{"question":7}}}}
```

- The order is field, source type, target type, then the count. Every count is kept, and
  the metanoia reply falls to 4237 bytes.
- Relations are in key order, so the largest no longer comes first.
- A JSON key cannot be null, so an untyped entity is `"null"` here. A type named "null"
  shares the key, and their counts add.
- `types` and `dangling` stay lists, in the order set above.
- A flag for a shorter reply was not added: an agent new to a store would not know to ask.
