# IMP-028: Relation predicates: ask whether anything matching points at an entity, or is pointed at by it

Row 1 of RFC-002, split from IDE-009. **The design was agreed by
David on 2026-12-31 (DEC-059), to be built without a slice.** This section stands in for the plan.

## The problem

A predicate sees one entity's own fields. "Which questions have no answer?" is about other
entities, so it has no spelling. The nearest one, `{"answers":{"$exists":false}}`, tests a
field that questions never carry, and returns every question at exit 0. RFC-001 measured
this: 11 returned where the truth was 6.

## Design

One new clause, `$some`, beside `$and`, `$or` and `$not`:

```json
{"where":{"type":"question","$not":{"$some":{"backlinks":["answers"]}}}}
```

It holds of an entity that has at least one matching neighbour.

| member | meaning |
| --- | --- |
| `follow` or `backlinks`, exactly one | the direction and fields, read as the query keys are: an array of names, or `"*"` |
| `where`, optional | a predicate the neighbour must satisfy; absent means any |

The review behind RFC-002 wrote `in` and `out`. `backlinks` and `follow` are the words
agents already use here, with the same rules, so there is nothing new to learn.

More examples:

```json
{"type":"project","$some":{"backlinks":["about"],"where":{"type":"question","status":"open"}}}
```

Projects with an open question. Clauses nest, which covers a different relation per hop:

```json
{"$some":{"follow":["justified-by"],"where":{"$some":{"follow":["derived-from"],"where":{"status":"discredited"}}}}}
```

### Rules

- **A neighbour is a stored entity.** A dangling reference is not one, because there is
  nothing to test. `$refers` remains the test that ignores whether the target is stored.
- **References are found as a walk finds them**, at any depth of a field, through
  `scan_refs`. An entity that refers to itself is its own neighbour.
- **The whole store is searched**, whatever `from` says. No budget applies, so an answer of
  "none" is always complete.
- **It works in `where` and `keep`.** Neighbours are tested and not returned; the reply
  keeps its shape.
- **Contradictions**: `$some` whose `where` can never hold is refused where the predicate
  requires it, by extending `refusal` in `src/predicate.rs` (DEC-027).
- **Refused, naming the member**: no direction, both directions, an empty field list, an
  unknown member.

### What is left out

- `$none` is `{"$not":{"$some":…}}`. `$every` is `$none` of the opposite condition. A second
  spelling of each would add to the guide and no power.
- `$count` needs numbers and not a yes or no. It is row 3 of RFC-002.
- Short-form spelling. `q -j` accepts the JSON (DEC-034). Add a flag when use shows which
  question is common.

### How it is evaluated

Each clause becomes a set of ids before any entity is tested, innermost clause first:

```mermaid
flowchart LR
  A[neighbours that satisfy the inner where] --> B[one scan of the store's references]
  B --> C[set of ids with such a neighbour]
  C --> D[existing per-entity evaluation: is this id in the set?]
```

- Cost is one pass over the store for each clause, however many entities are tested and
  however deep clauses nest.
- No index is needed. Testing entity by entity would need one, or would rescan the store
  for each.
- `src/predicate.rs` parses and evaluates without reaching the store. Building the sets
  needs all entities, still in memory and with no file access. That step belongs in its
  own small module, called by `retain` in `src/select.rs`.

## Settled (DEC-059)

- **It fits the brief**: one clause in an existing grammar, for a measured wrong answer.
  The brief's predicate section changes with the code.
- **A misspelled relation is taught, not refused.** `{"$not":{"$some":{"backlinks":["anwsers"]}}}`
  is true of every entity. The guide must say so, and advise running the clause without
  `$not` first. Refusing would reject the right question in a store with no answers yet.

## Where it lands

- `src/predicate.rs`: the clause, its parser and its contradiction rule.
- `parse_fields` in `src/spec.rs` and `Fields` in `src/walk.rs`: shared with the clause, so
  one rule reads field lists. `spec` already depends on `predicate`, so the shared parser
  has to move somewhere both can use without a cycle.
- A new module for the sets; `src/select.rs`, `retain`.
- `src/error.rs`: the refusals.
- `receptacle learn`, `docs/cli.md`, the brief's predicate section, and DEC-027.

## Done when

- On the interview fixture, questions that nothing answers are the 8 expected: `q-audit-cost`,
  `q-channel-fix`, `q-fix-order`, `q-impact-query`, `q-more-friction`, `q-promotion`,
  `q-split` and `q-variance-mechanism`. (Computed independently from the fixture's data.)
- A nested clause answers a question with a different relation per hop.
- The soundness property test in `src/predicate.rs` generates `$some` too.
- A property test compares the result with a direct check of every pair of entities.
- A dangling reference, a self-reference and a reference nested in a field behave as above.
- Every existing query test passes unedited, and `just check` is clean.

## Built 2026-12-31

- `src/fields.rs` holds `Fields` and its one parser. `spec`, `predicate` and `walk` use it,
  so there is no cycle. It returns what was expected, and each caller names the key.
- `Predicate` is generic over what a `$some` clause carries: the `Neighbour` asked for when
  parsed, a set of ids once resolved. Only a resolved predicate has `holds`, so testing an
  unresolved one does not compile, and `src/predicate.rs` never sees the store.
- `src/relation.rs` resolves the clauses, called by `retain` in `src/select.rs`.
- Each clause costs two linear passes and not the one estimated above: one finds the
  neighbours that satisfy `where`, one scans the references.
- `tests/some.rs` holds the behaviour and the pairwise property test, whose expected answer
  comes from the generated edges and never from `scan_refs`. `tests/fixture.rs` pins the 8
  unanswered questions.
- Unit tests in `src/predicate.rs` changed in two places: the `field` helper became generic,
  and the soundness property now tests entities in a store. No existing query test changed.
