# IDE-004: Receptacle has no edge attributes: a reference is an id and nothing else

Raised 2026-11-02 while designing the epistemic-records conventions set (SL-006).
It is an idea, not a request: nothing below is a proposal to build.

## The fact

In receptacle a relation is a field whose value is `{"id": ...}` or an array of them.
There is no edge table, no edge identity, and no way to say anything *about* a
relation. Worse than absent, it is actively disambiguated away: `learn` states that
"an object with an id plus other fields is declared, and its occurrence becomes a
plain reference" — so `{"id": "ev-1", "reliability": "low"}` does not annotate an
edge, it re-declares entity `ev-1`. There is no spelling of an annotated edge.

## Is it a problem?

The pressure showed up twice while designing a 40-line conventions set, and both
times it had a home without edge attributes:

| what wanted to live on an edge | where it went instead |
| --- | --- |
| `reliability` of a report ("Paul's on record but unreliable") | a field on the evidence record, because a report's standing is a property of the report |
| the role of a `references` edge (doctrine's `implements` / `originates_from` / `concerns`) | promoted into the label name, or stated in the body |

Doctrine has had attributes available for years and uses them barely: a `[[relation]]`
row is `label` + `target`, a role is folded into the label, and free-text qualification
lives in `--descriptor` on exactly one edge kind. That is weak evidence that the
pressure is real but low.

The honest counter-argument: the reason nobody has missed edge attributes may be that
everyone writing stores under receptacle is writing small ones, where an attribute is a
sentence in a body. A graph database without edge attributes is unusual, and "we
copied a permissive document store and drew arrows in it" may be the actual design.

## Is it fixable?

Mechanically there are three shapes, and they differ in what they cost:

1. **A reserved escape on the reference object.** Something the parser already
   reserves — `$` is reserved inside a *condition*, not inside an entity — so a new
   rule such as "a reference carrying a reserved key is an annotated edge" would need
   the same disambiguation the current rule already makes, with one exception added.
   Cheapest to write; every traversal, `select`, `backlinks` scan and render path
   then has to decide what to do with the extra keys.
2. **A separate edge collection.** Entities and edges both addressable, edges with
   their own ids, amendable and deletable. This is the real graph-database answer and
   the largest change: `backlinks` currently scans fields, `delete` currently leaves
   dangling references by design, and an edge with identity needs its own lifecycle
   and its own dangling-reference contract.
3. **A label whose name carries the attribute.** Not a fix; it is what the conventions
   set already does, and it is worth naming here so the idea does not get built twice.

## What would have to be decided first

- Does an edge have identity (can it be amended, deleted, cited)?
- Are edge attributes queryable (`where` on an attribute, `order` by one)?
- Does an attribute change traversal cost, or is `backlinks` still a field scan?
- Anything that changes the wire format lands with a version bump and the same
  recovery contract STD-002 names.

## Related

- SL-006 (the conventions set whose grammar forced the question)
- ADR-001 (identity is `rec_id`, not `id`) — the nearest precedent for a format break
- IDE-005 (the actors set, where "reliability on the report" was decided)

## Update, 2026-12-31: a fourth shape, with no format change

From the review behind RFC-002. A reference can already sit inside an ordinary object,
beside other data:

```json
{"evidence":[{"source":{"rec_id":"paper-1"},"confidence":0.8,"page":17}]}
```

The inner object has no `rec_id`, so it is plain data, and a walk follows the reference as
`evidence`. The data about the edge is stored today. Only the query is missing: no
predicate can test `confidence` for the reference beside it.

The question to settle is which object counts as the one around a reference, when objects
nest. This changes no stored bytes, so STD-002 (recovery against a changed format) does not
apply. It gives an edge no identity of its own.

## Update, 2027-01-01: the shapes judged by querying, and a proposal

David's direction: storage is only part of the question, and the shape has to be chosen
with querying in mind. Checked on 0.6.2 in a scratch store. David agreed the proposal
below on 2027-01-01. Nothing here is scheduled.

### A fifth shape: the edge as an entity

The list above omits the shape that needs no new query surface. The relation is stored as
its own entity:

```json
{"rec_id":"cite-1","type":"citation","of":{"rec_id":"claim-3"},"source":{"rec_id":"paper-1"},"confidence":0.8}
```

These work today:

- Filter on an attribute. The claims with a citation of confidence 0.5 or more to a
  discredited paper:
  `{"where":{"$some":{"backlinks":["of"],"where":{"confidence":{"$gte":0.5},"$some":{"follow":["source"],"where":{"status":"discredited"}}}}}}`
- Walk across it: `{"from":["claim-3"],"backlinks":["of"],"follow":["source"],"depth":2}`
  reaches the paper and returns `cite-1` with its `confidence`.
- Order, select, census, amend, append and delete all apply, because the edge is an entity.

### What each shape can answer

| need | 4 embedded, today | 4 with an edge condition | 5 as an entity, today |
| --- | --- | --- | --- |
| walk owner to target | yes, under the top-level field | yes | yes, in two hops |
| filter by an edge attribute | no | yes | yes |
| walk only the edges that pass a condition | no | needs a second new key | partly: `keep` filters the answer and not the path |
| return the attributes | yes, inside the owner | yes | yes |
| order by an attribute | no | no | yes |
| census lists the attribute names | no | needs work | yes |
| amend one edge | declare the whole list again | the same | patch one entity |
| add one edge | `append --refs` cannot | the same | declare one entity |
| the edge is deleted with its owner | yes | yes | no: the citation is left behind |
| the author's order is kept | yes | yes | no: backlinks answer in id order |

For shape 4 today, `follow: ["source"]` answers nothing at exit 0, because a label is a
top-level field name. `{"evidence":{"$contains":{"confidence":0.8}}}` matches nothing,
because `$contains` on an array tests whole members.

### Proposal

1. **Shape 5 is the standing answer** when an edge needs identity, amendment, ordering or
   a filter. It costs no code. The conventions guidance should say so.
2. **Shape 4 gets an edge condition only when RFC-002's trigger is met** (a store holds
   such data and needs to filter on it). The design for that day is below.
3. **Shapes 1 and 2 are dropped.** Shape 1 answers the same queries as shape 4 and costs
   a format change. Shape 2 is shape 5 with a second lifecycle to build.

### The innermost rule

This settles the question the 2026-12-31 update left open.

Start at the reference and step outward. The first plain object met is the edge object,
unless that object is the entity itself. An array is stepped through and does not count.

| case | example | edge object |
| --- | --- | --- |
| one object around the reference | `"evidence":[{"source":{"rec_id":"p1"},"confidence":0.8}]` | the object holding `source` and `confidence` |
| none: the reference is directly in a top-level field | `"answers":{"rec_id":"q1"}` | none; every edge condition fails |
| two objects around the reference | `"evidence":[{"confidence":0.9,"support":{"source":{"rec_id":"p2"},"page":3}}]` | `support`; `page` can be tested and `confidence` cannot |
| several references in one object | `"evidence":[{"sources":[{"rec_id":"p1"},{"rec_id":"p2"}],"confidence":0.8}]` | the same object for both edges |

The predicate language names a field by a flat key and has no path syntax, so the innermost
object is the only choice that is one rule and needs no paths. The outermost object would
leave the data nearest the reference untestable. Merging every enclosing object would need
a precedence rule for a key that two levels share.

The cost falls on the author: an attribute must sit in the same object as its reference.
That is a convention on how a store is written, so it belongs in the conventions guidance
as well as in the query's definition.

### The edge condition

`$some` gains an optional condition on the edge object, beside `where`. The key name `edge`
is a proposal:

```json
{"$some":{"follow":["evidence"],"edge":{"confidence":{"$gte":0.5}},"where":{"status":"discredited"}}}
```

- The evaluator in `src/predicate.rs` tests any JSON object, so the edge object can be
  passed to it unchanged. The work is in `scan_refs` (`src/entity.rs`), which yields only
  a label and a target today.
- `$refers` inside `edge` tells the member that holds the reference from a sibling
  reference in the same object. The inner key therefore needs no path syntax.
- Still unanswered after this: ordering by an attribute, amending one edge, and appending
  one edge. Filtering a walk by its edges needs its own key, applied at every hop.
