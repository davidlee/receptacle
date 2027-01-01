# IMP-031: Test a predicate on one embedded object: $elemMatch

Split from IDE-004 on 2027-01-01. Two reviewers (a Claude session and a Codex
session) agreed this design that day, and David agreed the split. It is not
scheduled.

**Start condition: waived by David on 2027-01-01.** RFC-002's trigger asked
for a store that holds embedded objects and needs to filter on them. David's
reason for the waiver: a workload may be kept outside receptacle because
receptacle cannot query it, so waiting for a store to hold such data can
exclude the very workloads the limit discourages. The Codex session proposed
this wording for the trigger, and the waiver rests on it:

> A real workload produces or consumes structured data for which embedded
> objects are a natural representation, and requires a query that existing
> predicates cannot express without restructuring the data or external
> filtering.

The workload need not already live in receptacle.

## The examples to build against

**1. Metanoia's scoring sheet (a real schema).**
`~/dev/metanoia/trials/retrieval-rationale/scoring.md` defines one JSON sheet
per run. Its `captured` field is an array of objects, and each holds a
`reason` array whose members carry `fidelity` and `source`:

```json
{"captured":[{"place":"record","reason":[{"quote":"...","fidelity":"as given","source":"unattributed"}]}]}
```

The question: which runs recorded a reason faithfully but lost its
attribution? Both values must sit on one reason, inside one capture:

```json
{"where":{"captured":{"$elemMatch":{"reason":{"$elemMatch":{"fidelity":"as given","source":"unattributed"}}}}}}
```

This is the nested case: the inner `$elemMatch` selects a second object.

| Run | `captured` | Matches |
| --- | --- | --- |
| r1 | one capture, one reason: as given, unattributed | yes |
| r2 | one capture, two reasons: as given and attributed correctly; altered and unattributed | no: the values are on different reasons |
| r3 | two captures: one reason as given and attributed correctly; one reason altered and unattributed | no: different captures |
| r4 | one capture with `reason: []` | no |
| r5 | `captured: []` | no |

What is and is not established, checked 2027-01-01: the schema is real. No
filled sheet was found under `results/`, `tally.py` does not read `fidelity`
or `source`, and the metanoia store holds 217 entities with no embedded
plain object (the Codex session's scan). So nobody is known to have needed
this query. Why the sheets are kept outside receptacle is not established.

**2. Two invented walkthroughs**, in [use-cases.md](use-cases.md), written by
the Codex session and run on 0.6.5 with `jq` computing the expected answers.

- "Trace a finding across a codebase" is the primary one. A finding lists
  several source locations, with no references. A location needs no
  identity, so the entity shape is not a natural answer, and it is the case
  that reaches the contradiction rule below.
- "Compare alternatives against requirements" tests the binding of a local
  condition to a followed reference. IDE-004's guidance would store an
  assessment as an entity, which already answers it, so it argues less for
  the operator. Its reverse question needs an incoming link qualified, which
  is out of scope here.

All three become tests, with their tables of matches and near misses.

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

Not established. Planned as three sessions; see the plan below. Estimate again at the trigger; David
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

## Plan

Agreed with David on 2027-01-01. Three sessions in order, no slice and no
orchestrator. Each ends with `just check` green, a commit, and notes appended
here under "Progress", so the next session starts from this item.

| | S1: engine | S2: proof | S3: teaching |
| --- | --- | --- | --- |
| model | Fable | Opus | Opus |
| delivers | the operator, working through `where` and `keep` | the contradiction rule, and the property test extended | a fresh agent can use it from `learn` alone |

A Codex review follows S1 and S2, before the next session starts.

**S1: engine.** Everything under "Semantics to preserve", test-first from the
examples and the acceptance checks: which objects are candidates, nesting,
local `$some` with `follow`, local `backlinks` refused at parse, the full
predicate restored in the neighbour's `where`, and a demanded `$elemMatch`
whose inner predicate cannot hold refused. S1 leaves `$elemMatch` out of the
bounded-value check. That is sound and incomplete: nothing satisfiable is
refused.

**S2: proof.** The rule under "Contradictions beside `$eq` and `$in`", with
its three witnesses. The property test that a refused predicate holds of no
entity gets embedded objects in its store and generates by scope. If that
test shows a flaw in S1's types, S2 stops and reports; it does not redesign.

**S3: teaching.** `learn`, `docs/cli.md`, the hygiene sentence that becomes
false, the predicate sections of the brief, the narrowed completeness
recorded against DEC-027, RFC-002's row, and this item resolved. Then the
fresh-agent check under "Acceptance checks", run with a cheap model given
only `receptacle learn`. The two walkthroughs in use-cases.md are candidates
for `docs/use-cases/`; David decides whether they are published.

Release waits for S3. After S1 the operator works and is undocumented.

## Progress

### S1: engine (2027-01-01, Fable)

Built test-first. `just check` is green. The operator works through `where`
and `keep` and is undocumented: `learn` and `docs/cli.md` are untouched.

**What was built**

- `src/predicate.rs`: `$elemMatch` is the eleventh field operator,
  `Condition::ElemMatch(Box<Predicate<S>>)`. `Condition` now takes
  `Predicate`'s parameter `S`, and `map_some` reaches into a field's
  conditions. So the operator sits among the field's conditions, where the
  contradiction check can see it.
- Candidates are one function, `embedded_objects`: the value when it is a
  plain object, or the plain objects that are immediate members of its array.
  A reference is told from a plain object by `entity::reference_id`, the
  existing definition.
- The parser carries a `Scope` (`Entity` or `Embedded`). `$and`, `$or` and
  `$not` pass it on, `$elemMatch` enters `Embedded`, and the `where` of a
  `$some` returns to `Entity`. In `Embedded` scope, `backlinks` is refused at
  parse with the new `Reject::EmbeddedBacklinks`.
- The resolved form of `$some` is the new `predicate::Resolved`. `Follow`
  holds the field list and the ids of the matching stored neighbours, and is
  tested by scanning the candidate's own references with `scan_refs`.
  `Backlinks` holds the ids of the entities referred to, tested against the
  candidate's `rec_id` as before. `src/relation.rs` builds both.
- `refusal` passes demand from a demanded field into the predicate of each
  `$elemMatch` on it, as it does for `$some`. A field that need not hold is
  never refused on that account.
- `tests/elem_match.rs`: 18 tests. They cover the c1/c2/c3 table, the five
  metanoia runs, both walkthroughs, and the rest of the acceptance list.
  Every answer is asked through `where` and `keep`, which must agree.

**What I chose**

- One evaluation path for `follow`. A stored entity and an embedded object
  are tested the same way, by scanning the candidate. Before, a `follow`
  clause was resolved to the ids of the entities that hold it, so a test was
  one set lookup. Now each test scans that candidate's references. The
  passes over the store per clause are unchanged. The reason: two paths for
  one direction would be a parallel implementation.
- Refusal wording, all provisional:
  - `backlinks in $some is not available inside $elemMatch: an embedded
    object has no rec_id for a reference to name, so only follow can hold of
    it`
  - `$elemMatch must be a predicate object`
  - in object scope, a `$some` without a direction is told `$some must be an
    object with follow, and an optional where`.
  - `$elemMatch` beside the fields gets the existing misplaced-operator
    sentence.
- An object whose `rec_id` is malformed is not a candidate. No stored value
  has one. Only a caller's `$eq` or `$in` operand can, so this matters to S2.
- Test helpers `selected` and `refusal` moved from `tests/some.rs` to
  `tests/common`, so the new file shares them.

**Checked by mutation**

Nine single-line mutations of `src/predicate.rs`, each run against
`tests/elem_match.rs`. Eight failed at least one test. The ninth (scope not
passed through `$and`) survived. A case was added, and the mutation now
fails it.

**For S2**

- `contradiction` does not judge `$elemMatch` beside `$eq` or `$in`:
  `Condition::rank` returns `None` for it, and the placeholder `unjudged`
  answers "may hold" for an embedded predicate. S2 gives the operator a rank
  and replaces `unjudged` with an evaluation when the predicate holds no
  `$some`. `Predicate::map_some` visits every `$some` at any depth, so it
  can answer that question.
- Until then the first witness
  (`{"x":{"$eq":[{"n":1}],"$elemMatch":{"n":2}}}`) is accepted and answers
  empty at exit 0. No test pins that.
- The property test in `src/predicate.rs` is unchanged apart from passing
  `Scope::Entity` to `parse_predicate`. Its generator still puts `backlinks`
  anywhere, which is legal because it never generates `$elemMatch`.
- `Predicate::holds` now calls `scan_refs` on the candidate, which panics on
  a malformed `rec_id`. Stored data cannot hold one. A caller's operand can,
  so S2 must not evaluate a predicate with `$some` against a bounded value.
  The settled rule already excludes that.

**Codex review of 9fe8e0b (2027-01-01)**

No findings against S1 and no review ledger opened. The reviewer reports 72
CLI comparisons through `where` and `keep` beyond the committed tests. It
raised one point for S2, which predates S1:

- Beside `$in`, `contradiction` lets each condition find its witness in a
  different listed value (the comment in step 4 of `contradiction` says so).
  DEC-027's table says some one member must satisfy every other condition.
  The two disagree.
- So giving `$elemMatch` a rank is not enough to refuse this, which no
  stored value can satisfy:
  `{"x":{"$in":[[{"n":1}],[{"n":2}]],"$contains":{"n":1},"$elemMatch":{"n":2}}}`
- S2 should pin that case, and state which rule holds when it records the
  change against DEC-027. I confirmed the code comment. I did not check the
  reviewer's citation of SL-013's design.

**Open**

- `Condition::map_some` copies seven variants to change one. Splitting the
  value conditions from `ElemMatch` would remove it, at the cost of
  rewriting most `Condition::…` constructions in the unit tests. Not done.
- The module doc of `src/predicate.rs` says eleven operators and `learn`
  says ten. S3 owns `learn`. No test pins the count.
- The refusal table in `src/error.rs` grew from 42 to 43 rows. S3 should
  check whether any document lists the refusals.

### S2: proof (2027-01-01, Opus)

Built test-first. `just check` is green. S1's types needed no change. Still
undocumented: `learn`, `docs/cli.md` and DEC-027 are untouched.

**What was built**, all in `src/predicate.rs`

- The bounded-value rule. `Condition::rank` gives `$elemMatch` the last place
  after the range operators, or none when its predicate has a `$some` at any
  depth (`Predicate::has_some`). `holds_locally` replaces S1's `unjudged`: it
  resolves the `$some`-free predicate and evaluates it as a query would.
- Two sentences, in the existing form: `$elemMatch is not satisfied by the $eq
  value` and `$elemMatch is not satisfied by any value $in lists`.
- The property test. Its store gains seven entities with an `x` that
  `$elemMatch` tells apart. Its generator takes a `Scope`, so `backlinks` is
  asked only of an entity, and puts `$elemMatch` alone or beside `$eq` or
  `$in`. The test of pairs of operators gains `$elemMatch` too.
- Five tests in `tests/elem_match.rs`: the three witnesses at the root, under
  `$not` and under `$or`, with their controls and the split witness below.

**The split witness is accepted, by an existing decision**

The Codex review's case, where `$contains` and `$elemMatch` are met by
different values that `$in` lists, answers empty at exit 0. SL-013's locked
design ("Refusing impossible conditions", step 2) tests each operator
independently and says "Different members may witness different conditions",
with an accepted example for `$contains` beside `$refers`. I read that text.
`$elemMatch` follows it, and a test pins the case. DEC-027's table ("some
member of `S` must satisfy every other condition") is the stale half. To
refuse the case for every operator would reopen SL-013: David's call, and
not needed for S3.

**Checked by mutation**, in a scratch copy

Ten mutations of `src/predicate.rs`; each failed at least one test. At first
the property test missed the one that matters most, a `$some` inside a bounded
`$elemMatch` judged as though there were no neighbours. Only the example tests
caught it. The generator is now weighted towards that shape and runs 4096
cases (about half a second), and the property test caught it in three runs
of three.

**For S3**

- Record two things against DEC-027: completeness narrows, because a bounded
  `$elemMatch` with a `$some` at any depth is not judged; and its `$in` row
  should say that each condition needs a witness, not the same one.
- An outer refusal is reported before an inner one. In
  `{"x":{"$eq":[{"n":1}],"$elemMatch":{"n":{"$eq":1,"$ne":1}}}}` the sentence
  names `x` and the `$eq` value, and not the contradiction on `n`. Both are
  true. Not pinned.

**Codex review of 5404818 (2027-01-01)**

Passed: no satisfiable predicate found refused, no route to the
`unreachable!`, and the same reading of SL-013. No review ledger opened. Two
low-priority findings, both reproduced and fixed in the commit after it:

- Coverage. Neither property test could see a bounded `$refers` inside
  `$elemMatch`, nor a value that meets `$contains` and `$elemMatch` together.
  A leaf, a pool value and an example were added. Each of the reviewer's two
  mutants now fails a property test.
- Cost. The embedded predicate was copied once per candidate object.
  `contradiction` now resolves the field's conditions once, without those that
  hold a `$some`, and evaluates the rest. 16,000 objects against a list of
  16,000 went from 2.5 s to 0.014 s (debug build).

The second fix supersedes two details above: `holds_locally` is gone, and
`Condition::rank` no longer looks for a `$some`. `Condition::holds` now exists
only for a resolved condition, so S1's `selects` closure is gone too.

### S3: teaching (2027-01-01, Opus)

`just check` is green. No behaviour changed.

**What was written**

- `learn`, "Querying": the operator, which field to name at each scope, the silent empty
  answer from naming the outer field again, and when contradictions are looked for. Two
  examples, printed from constants (`EXAMPLE_ELEM_MATCH`, `EXAMPLE_ELEM_MATCH_SOME`) that
  `tests/elem_match.rs` runs. The false limit is gone. In its place: no query can sort by a
  value inside an embedded object, or return that object alone.
- `docs/cli.md`: a section, "Testing an embedded object", whose examples are executed. Its
  "Filtering on a relationship" also said a predicate cannot test a page inside an embedded
  object, which the handover's table missed. Corrected.
- The hygiene set: give a link its own entity to refer to it, sort or amend it, or to start
  from its target and filter by the link's own fields. Filtering from the owner is no
  longer a reason.
- The brief, RFC-002's row and paragraph, and DEC-027's amendment (narrowed completeness,
  and the corrected `$in` row).
- No document lists the refusals, so the new one in `src/error.rs` needed no other edit.

**What I chose.** The `$some` example in `learn` is the candidate that fails a mandatory
requirement, and not the discredited source with a confidence bound. The fresh-agent check
asks the second, and would otherwise have tested copying.

**The fresh-agent check: passed.** Three runs of `deepseek-flash` through quotient, each
told to use only `learn` and given the store of the acceptance table. They were not told
which operator to use. Each ran `census`, then `query '{}'`, then one `$elemMatch` query,
which answered `c3`. None named `evidence` again inside it, and none tripped on the
spelling. Limits of the evidence: one model, one question, and a store small enough to read
whole. Four earlier runs are not counted, because quotient's jail hid the binary (three)
or mounted the store read-only (one), and receptacle must open its lock to read.

**What the check found.** `census` lists top-level fields only, while the guides say its
names are complete, so `confidence` looked unused. Both guides now say that an embedded
object's fields are not listed. Whether `census` should list them is not decided.

**The walkthroughs.** David decided on 2027-01-01: publish "Trace a finding across a
codebase", and not the other, whose example `learn` and `docs/cli.md` already use. It is
`docs/use-cases/trace-a-finding.md`, and its commands are executed.

**The refusals, reviewed with David on 2027-01-01.** Every refusal the operator can give
was triggered and read. Two changed, and the rest stand, as does the name:

- `backlinks` inside `$elemMatch` now ends by saying to use `follow`.
- A field operator directly inside it, as `{"$elemMatch":{"$gte":5}}`, has its own sentence
  (`Reject::EmbeddedOperator`). MongoDB allows that form for an array of plain values. The
  general sentence suggested adding a field, which on such an array answers empty at exit 0.

Both guides now say that no query can range-test the plain values in an array.

**Left to David**

- The release and the push.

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
