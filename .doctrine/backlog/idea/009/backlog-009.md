# IDE-009: A staged query: each step walks, filters, and hands its set to the next

A specification has one walk and one filter. Any question with two relation types, or
a filter between hops, needs several calls with ids carried by hand.

## Questions that need it

- **A different relation per hop**: "sources behind the open questions in this
  section". `follow` and `backlinks` each accept several fields, but every hop uses
  the same set. RFC-001 measured up to three calls for such questions.
- **Nothing points here**: "participants with no adverse event". RFC-001 records the
  field test answering 11 where the truth was 6.
- **Combining sets**: in this section but not already answered.

## Reference point

cairn (surveyed in metanoia's `pa-cairn`, a summary I have not checked against its
source) threads a source through steps, with union, intersect, minus, transitive
closure and quantifiers. Unknown names error with the nearest match, where receptacle
answers empty.

## Sketch, not a design

An ordered list of stages. Each takes a set of ids, optionally walks one direction,
optionally filters, and passes on what remains. ISS-006 option 2 is the one-stage
case. Set difference and "nothing points here" could be stage kinds later.

A JSON pipeline keeps one parser and no new syntax. The short form would cover one
stage and leave the rest to `receptacle query`, as DEC-034 already arranges.

## Why it is only an idea

- The usage sample shows little demand: 9 of 397 commands walk deeper than one hop,
  and I saw none chaining relation types. That is weak evidence against, since agents
  may avoid what the tool makes awkward.
- The brief excludes a "general query language" (`receptacle-implementation-brief.org:10`),
  and DEC-016 prefers two calls to a wider language.

## Revisit when

ISS-006 has shipped and agents still carry ids between calls. Settle ISS-006's key
with this in mind, so it need not be replaced.

IDE-001 covers cordage as an engine. This item is about what a caller can ask.

## Update, 2026-12-31: one part split out

"Nothing points here" is now IMP-028, a predicate clause. The clause nests, so it also
covers some questions with a different relation per hop, where only the starting entities
are wanted. Steps are still needed to return what was reached. RFC-002 holds the order and
the evidence that would start this item.
