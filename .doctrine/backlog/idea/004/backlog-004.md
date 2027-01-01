# IDE-004: A reference carries only `rec_id`

Raised 2026-11-02 during SL-006. Both reviewers agreed on this direction
on 2027-01-01 after challenging the proposal preserved in `72f38fc`.
Resolved that day: the guidance below has shipped, and the query extension
for embedded data moved to IMP-031, which is unscheduled.

**Use ordinary entities for relationships that need independent identity.**
The engine knows nothing about citations, ownership or roles. Those
meanings belong to conventions.

## Choosing a representation today

First ask what the fact describes. In SL-006, a report's reliability belonged
on the report. A role such as `implements` could be the field name itself.
Neither needed a separate relationship record. IDE-005 explores the
distinction between a report's reliability and the standing of its author.

The original review found that Doctrine rarely used its available edge
attributes. Most relations carried a label and a target. That is weak
evidence for deferring new syntax. Small stores may hide demand because
authors can put qualifications in prose and still find them by hand.

| What the author needs | How to write it |
| --- | --- |
| A link | A reference such as `{"rec_id":"p"}`, or a list of them |
| Detail that lives and dies with the owner (shape 4) | Put the reference beside the detail in a plain object |
| A relationship to cite, amend, filter by attribute in either direction, or sort independently (shape 5) | Give the relationship its own entity |

Under ADR-001, `rec_id` carries identity. `id` is ordinary data. Giving a
nested object a `rec_id` and other fields declares an entity and leaves a
plain reference at that position.

### Embedded detail (shape 4)

```json
{"rec_id":"c","evidence":[{"source":{"rec_id":"p"},"confidence":0.8,"page":17}]}
```

The owner keeps the order and all the detail. With p stored separately,
a walk follows `evidence` to p in one hop. A walk from c naming `source` misses it. On 0.6.5,
`$contains` compares whole array members. For occasional filtering, select
the list and filter it outside Receptacle. To change one entry, write the
list again. `append --refs` adds plain references only.

### A relationship entity (shape 5)

Prefer an ordered list on the owner. This single declaration includes the
relationship and its target so the queries below can run in a fresh store.

```json
{"rec_id":"c","type":"claim","evidence":[{"rec_id":"e","type":"citation","confidence":0.8,"cited-source":{"rec_id":"p","type":"paper","status":"discredited"}}]}
```

Find claims with a qualifying citation to a discredited paper.

```json
{"where":{"type":"claim","$some":{"follow":["evidence"],"where":{"type":"citation","confidence":{"$gte":0.5},"$some":{"follow":["cited-source"],"where":{"type":"paper","status":"discredited"}}}}}}
```

Find the papers from the other direction.

```json
{"where":{"type":"paper","status":"discredited","$some":{"backlinks":["cited-source"],"where":{"type":"citation","confidence":{"$gte":0.5},"$some":{"backlinks":["evidence"],"where":{"type":"claim"}}}}}}
```

Use a fresh identity for each occurrence when the detail varies by owner.
Sharing an identity means an edit affects everyone referring to it. Store
the relationship in one direction. An existing inverse convention such as
`citation.of` works too and makes independent creation easy. Mirroring both
directions risks disagreement.

- The owner's list preserves author order. Ordering citations by confidence
  sorts citation rows. It does not rank claims. A later addition can declare
  a citation and then `append --refs` to the owner in a second write.
- Reaching the paper takes two hops. A walk applies all its labels at every
  hop. Distinctive labels reduce accidental matches. Use type guards and
  nested `$some` to test a chain, or separate calls per hop to retrieve it.
- Citations contribute to listings, search, census and result limits.
  Deleting an owner leaves its citations. Inspect candidates before cleanup.

```json
{"where":{"type":"citation","$not":{"$some":{"backlinks":["evidence"],"where":{"type":"claim"}}}}}
```

Changing an existing store to shape 5 changes walks, backlinks, `$refers`
and readers that expect embedded detail. A partial conversion can hide
matches. Check for identity collisions, conflicting type conventions and
reserved root keys. On 0.6.5 an embedded `rec_created:"legacy"` is legal
but adding `rec_id` to that object makes the declaration fail.

## Filtering embedded data

IMP-031 holds the agreed design: a field operator, provisionally
`$elemMatch`, that tests a predicate on one embedded object at a time. It
waits for RFC-002's trigger.

## Designs considered and retired

A reserved escape on references (shape 1) costs a format change. A separate
edge collection (shape 2) duplicates entity lifecycle. Drop both. Field
names for roles (shape 3) remain useful.

Retire the implicit innermost-object rule and the proposed `edge` condition.
`$refers` tests membership and cannot identify the occurrence being followed.
If incoming queries must qualify embedded relationships and conversion is
impractical, reopen `$some` with `edge` and a required member selector
(`via`) bound to the same occurrence. IMP-031's object predicate alone
cannot correlate an incoming target with a qualifying member. Filtering
walks hop by hop is separate (IDE-009). No stored validity rule changes.

## Guidance available now

Every session pays the cost of reading `learn`. Its nested `$some` example
shows how to apply two conditions to the same answer. The built-in
`receptacle conventions hygiene` covers modelling choices, and
[the CLI guide](../../../../docs/cli.md#filtering-on-a-relationship)
pairs a declaration with its query. Domain vocabulary belongs in local
conventions. Before splitting guidance further, check whether a fresh
agent designing a store can find the modelling advice from `learn`.
