# IMP-031: Test a predicate on one embedded object: $elemMatch

Split from IDE-004 on 2027-01-01. Two reviewers (a Claude session and a Codex
session) agreed this design that day, and David agreed the split. It is not
scheduled.

**Start when** RFC-002's trigger is met: a store holds embedded objects and
needs to filter on a field inside them. Before building, check that store's
real queries against the semantics below. If they do not fit, this is design
work again.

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

## Acceptance checks

Give a fresh agent `learn`, the project sources and local conventions. With
p credible and q and r discredited, ask for owners whose source is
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

Estimated at one agent session, at the upper end, so below David's threshold
for a slice. The comparator is `$some` (IMP-028): one commit, 17 files, about
900 lines, 437 of them tests. This work touches fewer files. Only
`src/spec.rs` matches on predicate variants outside `src/predicate.rs`.

Three things could enlarge it:

1. The resolved form of `$some`. Today it is a set of entity ids, tested
   against the candidate's own `rec_id`. An embedded object has none, so a
   local `$some` must resolve to the member keys and the matching target ids,
   then scan the object. That changes `Predicate<S>`.
2. The property test in `src/predicate.rs` that a refused predicate holds of
   no entity. Its generator needs the new operator.
3. The workload check named under "Start when".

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
