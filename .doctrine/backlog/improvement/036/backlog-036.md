# IMP-036: Split the Querying section and cut the guide's design-history prose

Source: the 2027-01-01 critical review of receptacle 0.7.0's agent help (see
ISS-012). This item is its fifth priority.

Size: one agent session. Text only, plus the tests that pin section names. If
the split alone fills the session, cut the prose in a second one.

## Part 1: split "Querying"

`learn querying` is about 140 lines (`src/learn.rs` lines 287 to 423) on
several independent subjects. Split it:

| Section | Holds |
|---|---|
| `query` | the JSON specification and its defaults |
| `predicates` | operators, missing fields, null, contradictions |
| `relations` | `$refers`, `$some`, `$elemMatch` |

"Short form" (`q`) and "Traversal" are already separate. The selectors come
from IMP-033.

## Part 2: cut prose that explains the design instead of the use

Rule: state what the command does and what to do about it. Remove why the CLI
was designed that way. Keep every operational fact.

Framing to replace with direct statements (quoted by the reviewer):

- "Three character consequences are deliberate."
- "Two warts bite here, and they are stated rather than hidden."
- "There is one more silence…"
- "Two more bite on r."
- "The debts it inherits are the limit's…"
- "That is the whole external-rendering story…"

Passages to cut or shorten:

- The history of `id` becoming ordinary caller data. Teach the current
  identity contract once.
- Why `:` was rejected as an infix operator.
- Why a second query cannot inherit completeness from the first. Keep the
  rule and one example.
- The list of which contradictory predicates are detected before the store is
  opened. Move to an advanced section or cut.
- The Mermaid roadmap sentence (`src/learn.rs` line 642; the feature is
  IMP-002's).
- Repeated statements of the long-form / short-form distinction.

Internal terms to replace with plain ones: "the recipe's projection",
"promoted specification key", "hostile id", "the complete surface".

## Keep

The depth of the reference. The review's list of strong parts is in IMP-032
under "Keep". A cut that removes a fact an agent needs is a regression;
removed history that is worth keeping belongs in a design note or ADR, not in
the guide.

## Check

Report the word count of `learn all` before and after.

## Sequencing

After IMP-033 (selectors) and ISS-012 (the corrected examples).

## Outcome (2027-01-01)

Built without a slice, on a plan David approved with three amendments from a
Codex review (all accepted).

**Split.** "Querying" is now three sections, each in `TOPICS`:

| Section | Words | Holds |
|---|---|---|
| Querying (`learn query`) | 594 | the twelve keys, validation, `where` versus `keep`, what no query can ask |
| Predicates | 449 | grammar, operators, missing fields and null, the `$` reservation, contradictions |
| Relations | 499 | `$refers`, `$some`, `$elemMatch`, and how they differ from a walk |

Predicates and Relations each open with a whole command that runs on the
tutorial's graph, so a reader who has not read Querying can use them. Relations
opens with a four-line table: `$refers`, `$some`, `$elemMatch`, and
`follow` / `backlinks`. `query --help` names both new sections.

What a search word matches, and how matches rank, moved from the `search` key
to Searching. The key keeps its interaction with order, limit and a walk, and
points there.

**A statement corrected.** The guide said a contradiction "inside an $or is not
refused and matches nothing". Only the contradictory branch matches nothing; the
`$or` still matches through its other branches, and a `$not` of a contradiction
matches every entity. Predicates now says so, and
`tests/predicates.rs` (`a_contradiction_inside_or_and_not_and_across_and_clauses_is_not_refused`)
holds the behaviour, which had no test. DEC-027's other limits are kept.

**Cuts.** Every passage in Part 2's lists is cut or restated. Also cut: "a
precedence rule nobody wrote", "documented rather than silently
reinterpreted", "the difference matters", "the machine verbs". Kept as facts:
`session:1` is read as a root id; edges are cut by `limit` and need both ends
returned. Added on the Codex review: edges are derived from whole stored
entities whatever `select` returns.

The `id` history in References is replaced by the current contract. ADR-001
records the history.

**Pins.** No pin was removed without a replacement. Two were reworded with
their sentence (the `:` operator, the contradiction scope); the search pins
moved to Searching and the `$elemMatch` pins to Relations.

**Word count of `learn all`:** 7,122 before, 6,954 after. No target was set:
the two new sections gained openings and the table. Short form went from 864
to 741, Traversal 764 to 696, Filtering 537 to 478, References 173 to 138.

Not touched: "Labels and rendering", whose advice overlaps the conventions
(IMP-038 is the place to decide it).

## After the Codex review of 99b4682 (2027-01-01)

Both findings reproduced and fixed in Predicates, with the behaviour added to
the test in `tests/predicates.rs`:

- A contradiction is refused only where it must hold. Two `$not`s cancel, so
  `{"$not":{"$not":…}}` is refused; anywhere inside an `$or` it is not.
- A field no entity carries matches every entity under `$exists` false or
  `$not`. Predicates warns of it, and Short form says the same of `--missing`.
