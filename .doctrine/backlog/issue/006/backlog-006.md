# ISS-006: A filter beside a traversal tests the root, so 'open questions under X' answers empty at exit 0

`where` filters the roots of a walk, never what the walk reached. The natural way
to ask for open items under a container therefore tests the container, fails, and
answers empty with `truncated: false` and exit 0.

Measured on the metanoia store (205 entities, receptacle 0.3.0), which holds 14 open
tensions, all in one section:

```
❯ receptacle q sec-tensions --backlinks part-of status=open --ids
{"dangling":[],"missing":[],"objects":[],"traversal":{…},"truncated":false,…}
❯ receptacle q $IDS status=open --ids | jq '.objects|length'   # IDS from a first call
14
```

## An agent hit it

A nemesis session (2026-11-21, receptacle in the short form) wanted open and settled
records concerning `ide-040`. It tried `concerns=ide-040` (empty: ISS-007), then
`ide-040 --backlinks concerns --depth 1 status=open` (empty). It expected the filter
to apply "to the result set after traversal". It then read the guide, concluded that
"a status-filtered traversal isn't expressible", and kept hand-written id lists in
its document. It never tried the two-call recipe.

The guide already says `where` is roots-only. The agent read that after the empty
answer, so another sentence is unlikely to be a sufficient cure.

## The two-call recipe is not what agents do

Counts come from the 2026-12-30 usage sample: 397 shell commands that call receptacle, across five projects. RFC-001 § *Usage sample* gives the method and limits. 40 of the 397 commands walk backlinks. I found no clear instance of the
recipe (walk for ids, then filter those ids). The search was by pattern, so an
unusual spelling could be missed. What agents do instead is print a whole section
and cut it with `grep`, `head` or `tail`.

## Options

1. **Refuse in `q`/`r`** when a condition sits beside an explicit root and a
   direction, naming the spelling that works. Smallest change; ends the silent
   wrong answer. DEC-039 (the short form refuses only what the specification cannot
   spell) has to give way for this case.
2. **Add a specification key that filters what the walk reached**, applied after
   discovery and before `order` and `limit`. It uses the existing predicate parser.
   The walk still passes through entities that fail it. `where` keeps its meaning, so
   existing JSON calls are unchanged (DEC-019).

Option 2 was chosen; see the design below.

## Design (agreed by David, 2026-12-30)

Recorded as DEC-046, which supersedes DEC-016. David also directed that this be built
without a slice, unless it turns out to need several sessions. This section stands in
for the design and plan.

- **New specification key `keep`**: a predicate with the same grammar as `where`. It
  filters the entities the walk reached, before `order` and `limit`. The walk still
  passes through entities that fail it. Without a walk it filters the selection, which
  is then what `where` does.
- **Roots are subject to it.** The section in the example has no `status`, so it drops
  out and the answer is the 14 tensions. This also removes the root that callers
  subtract by hand (IMP-009).
- **In `q` and `r`, a condition always filters the answer**: it compiles to `keep` when
  a direction is present, and to `where` otherwise, where the two mean the same.
- **Provenance**: `depths` and `edges` describe returned objects, as now. `frontier`,
  `dangling` and `traversal_budget` describe the walk, unfiltered.

`where` and every existing JSON call are unchanged (DEC-019).

What it costs: `receptacle q type=section --backlinks part-of` now selects roots by type, and
would instead return the sections reached. Choosing roots by filter for a walk would
need `-j`. The usage sample contains no use of that form.

Lands with the code: a `keep` row and pipeline step in
the brief, and the guide's recipe rewritten as one call. The brief already allows this:
it defers "query pipelines" until "concrete use demonstrates the need" (line 225).

## Where it lands

- `src/spec.rs:137` parses the keys. `src/predicate.rs:78` names `where` in its refusal,
  so a malformed `keep` would be reported against the wrong key unless that is passed in.
- `src/select.rs`, `run`: the filter goes between the walk and `order::sort_ids`. The
  comments there and in the module header say nothing filters the walk's result.
- `src/dsl.rs:215-223` emits the predicate. Route on `--follow` or `--backlinks`, not on
  `--edges`: with `--edges` alone, `keep` would put rejected roots in `frontier`.
- `src/learn.rs`: the key count ("ten keys") and list are pinned at 472 and 796, and
  "roots-only" at 523. Its two-call examples are executed by `tests/fixture.rs`.
- `README.md:313,472`, the brief's key table and pipeline (lines 107-121), and the
  hygiene conventions if they state the two-call principle.
- Tests that pin roots-only for `where` (`tests/predicates.rs:339`) must still pass
  unchanged: they are the check that `where` did not move.

## Done when

- The metanoia-shaped case answers in one call, in `q`, `r`, `query` and `render`.
- An entity that fails `keep` is still walked through to one beyond it that passes.
- `limit` counts kept entities, and `traversal_budget` is still reported.
- A malformed or contradictory `keep` is refused as `where` is, naming `keep`.
- Every existing JSON test passes without edits; `just check` is clean.

## Neighbours

IDE-009 (staged query) generalises this; `keep` should be its one-stage case.

## Built (2026-12-30)

As designed; no design point changed. `tests/keep.rs` holds the behaviour and
`tests/dsl.rs` the short form's routing.

- **Contradictions**: the refusal for a contradictory or malformed condition names the
  field or operator, for `where` and `keep` alike, so `keep` gives the same sentence.
  Only the "must be a predicate object" refusal names a key, and it now names the right
  one.
- **Re-cut tests**: the key list in `src/learn.rs` (ten to eleven), the recipe heading and
  hot-path list there, and the one `q` line in `tests/cli_contract.rs` that put a condition
  beside `--follow`. The acceptance table in `src/spec.rs` gained a row. JSON query tests
  are unedited.
- **The guide keeps the second call** for ids a caller already holds, with the
  completeness guard. It now follows the one-call recipe.
