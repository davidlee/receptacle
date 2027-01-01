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
