# IMP-035: One example graph through the guide's introductory material

Source: the 2027-01-01 critical review of receptacle 0.7.0's agent help (see
ISS-012). This item is its fourth priority.

Size: one agent session.

## Problem

The quick start calls `q-query` “Which limit?” but Workflows redeclares it
as “Query design”. Workflows lists questions on their container, while the
traversal tutorial follows `part-of` from each child to its container. The
carried-ids example assumes entities the reader has never declared.

## Scope

Use one small graph across the quick start, Workflows and the introductory
traversal, search and rendering examples. Advanced predicates, timestamps
and other specialised reference examples may keep their own data.

## Tutorial

- Make `receptacle learn examples` an alias for Workflows in the existing
  `TOPICS` registry in `src/learn.rs`. Keep `learn workflows` working and
  point to the tutorial from the quick start.
- Open Workflows with the quick start's declare and read-back commands.
  Mark where to continue if the reader has already run them. Extend
  `q-query` without changing its meaning. Reuse the answer `a-100` and its
  `answers` reference to `q-query` from `src/help.rs`.
- Put `part-of` on each child and walk down from the container with
  `backlinks`, as `src/conventions/hygiene.md` advises. Omit the reverse
  list on the container.
- Declare, amend, traverse, search and render in sequence. Show concise
  expected results beside the commands. Avoid repeating full JSON envelopes.

## Acceptance

An agent can run `receptacle learn examples` in an empty directory, follow
the printed commands in order and understand every result without another
guide section, repository files or prior setup.

Assert each printed result, including these distinctions:

- A filtered walk reaches a question through an intermediate entity that
  the filter excludes. Reversing the direction visibly changes the result.
- In “Filtering what a walk reached”, carry ids from an actual preceding
  result and filter out at least one while retaining another. If using
  `cluster-mind` and `q-split`, declare them in the tutorial. Preserve the
  completeness and empty-list safeguards from ISS-012.
- Search finds the intended entity. Rendering shows the amended text.

Run the printed commands in one fresh store using the transcript machinery
in `tests/readme_example.rs`. The printed declarations are the only setup.
Reuse the `EXAMPLE_*` constants and assertions in `tests/fixture.rs` where
applicable. Keep the 66-entity acceptance fixture and its existing coverage
intact. Do not require it for the tutorial or add a second fixture file.

## Sequencing

ISS-012 and IMP-032 are complete. IMP-033 supplied the section registry and
IMP-034 supplied the CLI help examples. Build on all four.

## Outcome (2027-01-01)

Built without a slice. `learn examples` prints Workflows, now a six-step tutorial.

- The graph uses the ids the recipe constants already name (`session`,
  `cluster-mind`, `q-split`), so the same `EXAMPLE_*` walks run on the tutorial's
  graph and on the 66-entity fixture.
- Filtering and Searching use the tutorial's graph and say so. The guide's search
  example became `limit type=question`. `tests/fixture.rs` keeps its
  `drop sentinel` search, with the text now in the test.
- Results are printed under each command. `tests/readme_example.rs` runs the
  tutorial, Filtering and Searching in one store and checks every result.
