# A predicate that cannot hold is refused

## Two rules

**Decidability.** One field's condition list is checked after parsing and before any
store access. If the conditions *bound* the field — to one value, or to a finite set —
the question is decidable by evaluation, and a false answer is refused by name:

    receptacle: field status cannot be satisfied: $eq and $ne are given the same value

| what the conditions bound the field to | how it is decided |
| --- | --- |
| nothing, with `$exists:false` beside anything else | absence and presence cannot both hold |
| one value — `$eq v` present | evaluate every other condition on `v` |
| a finite set — `$in S` present | each other condition must hold of some member of `S` (corrected 2027-01-01, below) |
| nothing at all — neither `$eq` nor `$in` | nothing is provable |

**Position.** A proof about one field is not yet a proof about the query. The check is
made only where the predicate **demands** the field:

- the root is demanded;
- `And` passes demand to every child — a conjunct must hold if the `And` must;
- `Not` flips demand;
- `Or` determines its children only when the `Or` is itself demanded *false*;
- a `Field` is judged iff it arrives demanded.

So a contradiction is refused wherever demand reaches the field — at the root, under
`$and`, and through `$not`s that flip it. It is not refused inside an `$or` that
must hold, nor under an odd number of `$not`s, because the query still has an answer
there. Measured on 0.2.0: `{"$not":{"status":{"$eq":"open","$ne":"open"}}}` returns the
whole store, and `{"$or":[{…contradiction…},{"type":"question"}]}` returns rows. Refusing
either would reject a correct query.

Parity alone is *not* the rule, and this is worth stating because the shorthand invites
the error: `{"$or":[{"$not":{"$not":{"f":{"$eq":1,"$ne":1}}}},{"g":2}]}` wraps the
contradiction in two `$not`s and is still satisfied by any `g: 2` entity, because the
demanded `$or` stops the walk. A must-hold `$or` hands its children nothing, which also
means a one-element `$or` around a contradiction is accepted, even though a one-element
`$or` means what its disjunct means. Closing that one shape would imply the rest of `$or`
is analysed; it is not, and `{"$or":[]}` staying legal (false, selecting nothing) is part
of the same decision. An `$or` that must *not* hold is the other case: it hands its
children `false`, so a further `$not` beneath it restores demand and the field is
judged.

Because a condition object carries each operator at most once (a repeated key is refused
in any object, at any depth, as `src/input.rs` reads it; DEC-001 rule 1 makes that exit
2), a field has at most five conditions and the decidability test is four steps, not a
lattice. A `Field` always carries at least one condition — a value without `$` keys
parses to one `Eq`, and a `$`-only object yields one condition per key — so a judged
field is never vacuously true and a *not*-demanded field never needs a refusal.

## The branches

Seven, and every one is false for every store:

| branch | why it cannot hold |
| --- | --- |
| `$in []` | no value is a member of nothing |
| `$exists:false` beside any other condition | absent fails the other; present fails `$exists:false` |
| `$eq v` with `$ne v` | one value, two incompatible requirements |
| `$eq v` with `$in` not holding `v` | the pin excludes every listed value |
| `$eq v` with a `$contains` that `v` does not satisfy | the pin fixes the value the test applies to |
| `$ne v` with `$in` all of whose members equal `v` | every listed value is excluded |
| `$contains c` with `$in` where no member satisfies `c` | the list is the whole candidate set, and none survives |

Nothing else is checked, and a contradiction spanning `$and` clauses is out of scope.

## Amended 2026-12-31: a `$not` of what every entity satisfies

Added by ISS-005 (`{"$not":{}}` answered empty at exit 0), agreed with the operator.
The rules above judge fields, and this shape has none:

    receptacle: $not cannot be satisfied: every entity matches the predicate it negates

An `And` that must not hold needs one false child. It is refused when no child can be
false, and an `And` of nothing, which is always true, is the base case. So
`{"$not":{"$and":[{},{"y":2}]}}` is accepted: its second child can be false. The rule is
also sound for a double negation of a contradiction inside a negated `$and`, which it
refuses naming the field.

`{"$or":[]}` stays legal although it too selects nothing. This check never looks inside
an `$or` that must hold, and that boundary is part of this decision; it already walks
through `$not`, so nothing excused the silence there. That a program may build an empty
list does not separate the two: an empty `$in` is refused.

## Amended 2026-12-31: `$some`

Added by IMP-028, which gives predicates a clause about an entity's neighbours (DEC-059).

- **Demanded true**, `$some` passes demand to its own `where`: with no entity able to
  satisfy that, there is no neighbour to find. The refusal is the inner one, unchanged,
  so it names the inner field.
- **Demanded false**, it is never refused, whatever its `where` says. Any entity may have
  no neighbour, so `$some` can always be false. That includes a `where` every entity
  satisfies: `{"$not":{"$some":{"follow":"*","where":{}}}}` asks for entities that refer to
  nothing stored.

So inside a negated `$and`, a `$some` is always the child that can be false.

A relation name no entity uses is the same case as a field no entity carries, and is
decided the same way: taught, not refused.

## Amended 2027-01-01: `$elemMatch`, and what `$in` requires

Added by IMP-031, whose `$elemMatch` tests a predicate on one object embedded in a field.

**Position.** A demanded `$elemMatch` passes demand to its own predicate, as `$some` does.
One that need not hold is never refused on that account: a field may hold no object.

**Decidability narrows.** Beside `$eq` or `$in`, an `$elemMatch` is evaluated on the given
values like any other condition, unless its predicate holds a `$some` at any depth. Then it
is left out of that check, because only the store can answer for a neighbour. The other
conditions on the field are still checked. So this can never hold, and is not refused:

    {"x":{"$eq":[{"n":1}],"$elemMatch":{"n":2,"$some":{"follow":["r"]}}}}

Catching it needs partial evaluation through the predicate's Boolean structure, which the
diagnostic is not worth. Soundness is unchanged: nothing refused can hold in any store.

**The `$in` row, corrected.** The table above said, and this record's `choice` field
still says, that some member of `S` must satisfy every other condition. SL-013 (range operators; its design, "Refusing impossible conditions",
step 2) replaced that, and this record was not updated. The rule in force: members equal
to `$ne` are removed, then each other condition needs a witness among those left. Different
members may be witnesses for different conditions, so `{"n":{"$in":[1,9],"$gt":2,"$lt":8}}`
is accepted and matches nothing. `learn` teaches this.

## Why refuse rather than diagnose

The alternatives were a diagnostic member on the envelope and a warning on stderr.
Both are worse than the mechanism already present:

- **stderr is failure-only today** — one call site, on the error path — and the
  brief's own rule for rendering is that incompleteness must not be hidden in
  stderr alone, i.e. advisory content belongs in the payload. A success-path
  warning would also break `stderr.is_empty()`, asserted on success in nine places.
- **a top-level envelope member amends DEC-019**, whose pin is "the five 0.1
  members plus exactly one conditional member". That is a far larger decision than
  this friction justifies, and it answers a complaint about envelope width with more
  envelope.
- **a refusal reuses the path the store already has**, costs one variant and one
  message, and cannot widen anything.

## The rationale, corrected

`MixedPredicateObject` refuses a value mixing literals and operators *because the
design gives it no behaviour*. A false conjunction does have behaviour — false — so
this refusal needs its own rationale rather than borrowing that one: **a condition
that cannot hold is a typo, not a question.** Two classes, each stated once, is
honest; stretching one rationale over both is not.

## The two neighbours, decided the other way

- **A `where` naming a field that no scanned root carries: teach, never refuse.**
  Filtering by a field is how a caller discovers whether a store carries it, and
  refusing would punish that. The check is also only sound when the roots are
  store-wide; with `from`, two roots saying "no such field" is weak evidence about the
  other thirty-two. A diagnostic that fires inconsistently is worse than silence.
  The cure is a guide clause: a field no entity carries fails every operator exactly
  as a missing field on one entity does.
- **A declaration carrying `kind` but no `type`: neither refused nor warned.** Its
  cause is delivery of advice, cured by the conventions surface. If it is ever
  revived it is an advisory inside `changes[]` — where `previous` already lives —
  and never stderr.

## What this commits us to

- **The guide must scope the guarantee**, naming the silences that remain:
  `$contains` with neither `$eq` nor `$in` beside it; anything outside demanded
  position; and the fact that a must-hold `$or` stops the walk, so its contents are
  not analysed there.
- **Runtime-composed predicates move from exit 0 to exit 2.** A caller templating
  `$eq`/`$ne` from variables can synthesise a contradiction deliberately, and a
  computed `$in` list that happens to be empty now refuses. `from: []` remains the
  documented spelling for an intentional empty result.
- **`$and`-spanning contradictions stay silent**, by design rather than by oversight.

## Compatibility

Nothing here reaches a 0.1 caller: `where` is a 0.2 key, so no 0.1 query can express
a predicate at all. DEC-019's additivity property — an unchanged 0.1 response — is
untouched.

## Provenance

Reached in five corrections, kept because each names a defect a reader would otherwise
reintroduce: an enumeration of six forms, two of which could not be written; a rule that
called `$contains` undecidable whenever `$eq` was absent, although `$in` also bounds the
value; a position-blind per-field check that would have refused contradictions inside
`$or` and under a single `$not`; a "crossed `And` only" rule that missed the
double-negated shape; and a parity shorthand that is false wherever an `$or` interrupts
the negations — and too narrow where an `$or` that must not hold sits above a `$not`,
which restores demand. Demand propagation is what all five reduce to.
