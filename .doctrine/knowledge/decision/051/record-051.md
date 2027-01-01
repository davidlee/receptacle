# DEC-051: learn SECTION prints one section of the guide, named by its heading's first words

Agreed by David on 2026-12-30 ("yes"), on the shape set out in the choice, together with
amending DEC-028's matching rule and building IMP-008 without a slice.

Agreed in the same reply:

- The heading "The short form: receptacle q and receptacle r" became "Short form".
- The Traversal section now says when `frontier` and `objects` differ: `limit` and `keep`
  cut `objects` and never `frontier`.

Settled while building, not put to David:

- `learn` has no code for an ambiguous name or for preferring an exact match. Both need two
  headings with the same first word, which a test rules out. A conventions set is written
  by its author, so its implementation will need both.

On 2027-01-01 David approved the IMP-032 plan (“Approved, proceed without a slice”). The 0.7.0 guide had grown to 6,520 words. Callers that need the full guide now use `learn all`. Section matching stays the same.


On 2027-01-01 David approved the IMP-033 plan ("yes"). Command names select sections. One
table in `src/learn.rs` holds each section's heading, index line and command names, and
supplies the lookup, the index in bare `learn` and `learn --help`, and the refusal's list.
A test walks the commands, so a new one without a section fails. Choices in the approved plan:
`r` selects Rendering, `get` Reading only what you need, `delete` Opaque ids, `learn` Commands.


Later on 2027-01-01, after a review by another agent, David agreed ("yes") that `r` selects
Short form: Rendering does not teach `r`'s tokens or flags. The refusal now says that a
command's name works too.
