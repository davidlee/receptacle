# IMP-035: One example graph through the guide's introductory material

Source: the 2027-01-01 critical review of receptacle 0.7.0's agent help (see
ISS-012). This item is its fourth priority.

Size: one agent session.

## Problem

The guide's examples use more than one small graph, and they disagree:

- "Workflows" declares `receptacle` with an embedded `questions` array: the
  container holds the reference to its parts.
- The traversal tutorial uses `part-of` in the opposite direction: the part
  holds the reference to its container. (Reviewer's reading; the `part-of`
  examples near `src/learn.rs` line 500 are consistent with it.)
- "Workflows" refers to `q-limit`, which nothing declares (ISS-012 patches
  that).

An agent that follows the examples in order cannot run them against one
store, and meets two containment conventions without being told which to use.

## Proposal

One small graph for the introductory material. Declare it, amend it, traverse
it, search it, render it. Every example runs against that graph as printed,
and the guide shows the expected result.

- Choose one containment direction and use it throughout. Check
  `src/conventions/hygiene.md`'s advice on modelling relations first; the
  guide must agree with it.
- Reuse the existing fixture machinery (`tests/fixture.rs`, `tests/fixtures`,
  the `EXAMPLE_*` constants in `src/learn.rs`). One fixture, not a second
  beside the first.
- Include the carried-ids example in "Filtering what a walk reached": it names
  `cluster-mind` and `q-split`, which only the test fixture holds.
- Each printed result is asserted by a test, so guide and behaviour cannot
  drift.
- Add a `learn examples` section if IMP-033's selectors have landed.

## Sequencing

After ISS-012 (its fixes are the starting text). After IMP-032 if the
onboarding page's minimal example should be the first step of this graph.
