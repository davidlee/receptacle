# IMP-031: Test a predicate on one embedded object: $elemMatch

Split from IDE-004 on 2027-01-01. Two reviewers (a Claude session and a Codex
session) agreed this design that day, and David agreed the split. It is not
scheduled.

**Start when** RFC-002's trigger is met: a store holds embedded objects and
needs to filter on a field inside them. Before building:

1. Record one real example from that store in this item: the stored shape,
   the intended query, the entities that must match and the near misses that
   must not.
2. Confirm that the semantics below give that answer. If the query must
   qualify an incoming reference, reopen IDE-004's `edge` and `via` design
   and do not build this as written.

## Why

A field can hold a plain object, or an array of them, beside other data:

```json
{"rec_id":"c","evidence":[{"source":{"rec_id":"p"},"confidence":0.8,"page":17}]}
```

On 0.6.5 no predicate can test `confidence` there. `$contains` compares whole
array members, and a field is named by a flat key. The need is general: it
applies to any array of objects, with or without a reference inside. IDE-004
records when to store such data as an entity instead, which needs no new
operator.

## The operator

Optimise for a fresh agent learning the store. Reuse the predicate language.
The provisional field operator is `$elemMatch`. A possible entry in `learn`:

> Test a predicate on a single embedded object or on any one object in an
> array. All conditions must hold on the same object. Name fields relative
> to that object.

For the embedded example, a walk from c names `evidence`. Inside the selected
object, `follow` names `source`.

```json
{"where":{"evidence":{"$elemMatch":{"confidence":{"$gte":0.5},"$some":{"follow":["source"],"where":{"status":"discredited"}}}}}}
```

The same operation answers questions about data without references.

```json
{"where":{"measurements":{"$elemMatch":{"unit":"kg","value":{"$gt":50}}}}}
```

## Semantics to preserve

- Consider a lone plain object or immediate plain object members of an array.
  Skip references, scalars, nulls and nested arrays. Missing fields and empty
  candidate sets fail. `$not` around the test negates the whole existential.
  Nest another `$elemMatch` to select another object.
- In object scope, `$some` requires `follow` (named fields or explicit `"*"`).
  Reject local `backlinks` at parse time even under negation. An embedded
  object has no identity. The neighbour's `where` tests a stored entity and
  regains the full predicate language, including backlinks. Dangling targets
  cannot satisfy `$some`.
- Bind the selected object, named field subtree and matching stored target.
  Scanning a field still finds references at any depth. If `source` contains
  both `paper` and `reviewer`, select the `source` object and follow `paper`.
  For a list of targets put `rec_id` and status together in the neighbour's
  `where`. A separate `$refers` can match a different target.
- AND sibling field operators as usual. Apply the existing `$exists:false`
  conflict rule. Infer no new value bounds from `$elemMatch`. As for
  `$some`, reject a detected contradiction in a required inner predicate.
  An impossible inner predicate is legal when the existential must be false.
- Reuse the reference scanner. Resolve matching neighbour IDs once per clause
  and test outgoing references from the selected object. Today's resolved
  `$some` tests the candidate's own `rec_id` (src/predicate.rs, src/relation.rs).
  Applying it unchanged to an embedded object would silently fail.

## Contradictions beside `$eq` and `$in`

Raised by the Codex review of 79103f7. David settled it on 2027-01-01.

DEC-027 refuses a demanded field whose conditions cannot hold. When `$eq` or
`$in` bounds the field, it evaluates every other condition on the bounded
value, before any store access. The rule for this operator:

> When `$eq` or `$in` bounds a field, evaluate `$elemMatch` against the
> bounded values if its predicate contains no `$some` at any depth.
> Otherwise, omit it from bounded-value contradiction checking. All other
> applicable contradiction checks remain in force.

The last sentence matters: a `$some` inside one `$elemMatch` must not
suppress a contradiction that is detectable without it.

Three witnesses, to become tests, under `$not` and `$or` as well:

```json
{"where":{"x":{"$eq":[{"n":1}],"$elemMatch":{"n":2}}}}
{"where":{"x":{"$eq":[{"r":{"rec_id":"p"}}],"$elemMatch":{"$some":{"follow":["r"]}}}}}
{"where":{"x":{"$eq":[{"n":1}],"$elemMatch":{"n":2,"$some":{"follow":["r"]}}}}}
```

- The first can never hold and is refused.
- The second holds when p is stored and fails when it is not. Nothing
  decides it without the store, so it is not checked.
- The third can never hold, and is still not refused, because it contains a
  `$some`. This is accepted: catching it needs partial evaluation of mixed
  local and neighbour predicates through their Boolean composition, and the
  diagnostic is not worth that.

What this does to DEC-027: its soundness holds, since nothing refused can be
satisfied by any store. Its completeness for bounded conditions narrows, by
the third witness. Record that against DEC-027 when this is built.

For `learn`: receptacle checks local contradictions before it opens the
store. Conditions that involve neighbours are evaluated against the store.

The contradiction check must see the operator. How the operator is
represented in the parsed predicate is left to the implementation.

## Acceptance checks

Give a fresh agent `learn`, the project sources and local conventions. Store
p, q and r as entities: p with status credible, q and r with status
discredited. Ask for owners whose source is
discredited and confidence is at least 0.5. Only c3 should match.

| Owner | Embedded evidence, using IDs as shorthand |
| --- | --- |
| c1 | One object with source p, reviewer r and confidence 0.8 |
| c2 | One object with source q at 0.2 and another with source p at 0.9 |
| c3 | One object with source q at 0.9 |

Watch for a silent empty answer from naming `evidence` again inside
`$elemMatch`. If agents routinely make that mistake, revisit the spelling or
explanation. Also test nested roles, multiple targets in one field, dangling
references, singleton and mixed values, negation, contradiction handling
and the change in backlink legality on entering neighbour scope.

If `$elemMatch` ships, update the embedded-object limits in `learn`, the
built-in hygiene set and the CLI guide. Show which field to name at each
scope and keep the same-neighbour example for relationship entities.


## Size

Not established. One agent session is plausible once the workload is
checked. Estimate again at the trigger; David
slices work above one session.

The comparator is `$some` (IMP-028, commit 4bcca6f): 17 files, 903 lines
added, 437 of them in `tests/some.rs`. A commit's size does not show how many
sessions it took.

What the work must cover:

1. Parsing the operator within a field's conditions, its refusals, and the
   contradiction rule above.
2. The resolved form of `$some`. Today it is a set of entity ids, tested
   against the candidate's own `rec_id`. An embedded object has none, so a
   local `$some` must resolve to the member keys and the matching target ids,
   then scan the object. This reaches `map_some` and `relation::resolve`.
3. The property test in `src/predicate.rs` that a refused predicate holds of
   no entity. Its store holds no embedded object, and its generator allows
   `backlinks` anywhere. Both need changing, or the new coverage is empty or
   malformed: add entities with embedded objects that match, and generate
   by scope.
4. Tests through both `where` and `keep`.
5. `learn`, `docs/cli.md`, the hygiene set, and the predicate and operator
   sections of `receptacle-implementation-brief.org`.

## Not in scope

- Qualifying an incoming reference by a field of the embedded object around
  it. This operator cannot correlate the target with the member. IDE-004
  records the design that would reopen (`$some` with `edge` and `via`).
- Filtering a walk hop by hop (IDE-009).
- Any change to stored bytes. No stored validity rule changes, so STD-002
  does not apply.

## Related

- IDE-004: the modelling question this came from, and the retired designs.
- RFC-002: the trigger, and where this sits in the order.
- IMP-028, DEC-059: `$some`, which this extends into object scope.
