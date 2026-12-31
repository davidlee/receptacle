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
