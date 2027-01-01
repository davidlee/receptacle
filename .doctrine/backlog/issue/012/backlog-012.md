# ISS-012: The guide teaches four calls that return wrong results without an error

Source: an agent's critical review of receptacle 0.7.0's help (`receptacle
learn`, subcommand help, conventions), given to David on 2027-01-01. This item
is the review's first priority. The review's other points are IMP-032 to
IMP-038.

Size: one agent session. Guidance text and its tests; no engine change.

## The four faults

### 1. An empty id list selects the whole store

`src/learn.rs`, section "Filtering what a walk reached", teaches:

```sh
receptacle q IDS status=open --ids
```

`IDS` stands for the ids an earlier reply returned. When that reply returned
none, a program that expands the list runs `receptacle q status=open --ids`,
which answers every open entity at exit 0 with `"truncated": false`.

Reproduced on 0.7.0, 2027-01-01, in a store of three open entities: the
rootless call returned all three. The JSON form with `"from":[]` returned
none.

Do:

- Say that an empty id list must stop the recipe, or be sent as JSON with
  `"from":[]`.
- Show one executable example that carries ids from one call to the next.
- `IDS` stands for different things in the two example lines (a word list in
  `q`, a JSON array in `query`). Say so, or use two names.

### 2. A walk without a root narrows nothing

```sh
receptacle q --follow questions status=open
```

reads as "open questions reached through `questions`". With no root and no
`where`, every entity is a root, so every open entity is returned.

Reproduced on 0.7.0, 2027-01-01: an unrelated open entity `z` was returned at
depth 0 beside the two related ones.

Do: put a warning beside `--follow` and `--backlinks`, in the guide and in the
flags' help text:

> Without an explicit root or a JSON `where` condition, every entity starts as
> a root. Following references will not narrow the result.

Open question for the session: should a walk with no root and no `where` be
refused or warned about by the CLI? That is a behaviour change. Raise it with
David; do not decide it in this item. Neighbour: ISS-006 (a filter beside a
traversal tests the root).

### 3. Unquoted operator examples are redirections in a shell

"Short form" (`src/learn.rs`, near line 275) says `priority>=3` and
`priority<=3` are refused and `priority>3` is read as a bare word. That
describes the argument parser. The reviewer reports that in Bash
`receptacle q priority>=3` queries the id `priority` and writes stdout to a
file named `=3`, and that zsh rejects the line. Not re-run here; it follows
from shell redirection syntax.

Do: remove the unquoted examples, or quote them, and show the working JSON
form next to them.

### 4. The Workflows example makes a dangling reference

"Workflows" ends its amendment example with:

```sh
receptacle append receptacle questions --refs q-limit
```

`q-limit` is never declared in the example (confirmed in the source). The
reviewer reports the write succeeds with `"missing":["q-limit"]`.

Do: declare `q-limit` first, or explain the `missing` entry on the spot.
IMP-035 replaces these examples with one graph; this item makes the smallest
fix that stops the example misleading.

## Tests

The guide's examples are tied to fixtures in `src/learn.rs`'s tests and
`tests/cli_contract.rs`. Each fix lands with a test that runs the example as
printed: red first.

## Done, 2027-01-01

Guidance and tests only; no engine change.

1. **Empty id list.** The example in "Filtering what a walk reached" now names two
   real ids, so there is no `IDS` placeholder. Its JSON form uses `from` and not
   `$in`, so both spellings denote one specification and `"from":[]` selects
   nothing. The guide says to stop when there are no ids. (The old JSON form was
   already safe: an empty `$in` is refused at exit 2.)
2. **Walk without a root.** The warning is in "Short form", "Traversal" and the
   help of `--follow` and `--backlinks` on `q`, `r` and `f`.
3. **Ranges.** The unquoted examples are gone, and the JSON form is shown.
   Confirmed by running: bash writes the reply to a file named `=3`; zsh stops
   with `3 not found`.
4. **Workflows.** `q-limit` is declared before it is referred to.

`docs/cli.md` carries the same corrections for 1 to 3.

Tests: `tests/fixture.rs` runs the examples and both traps,
`tests/readme_example.rs` runs the Workflows commands in order and requires an
empty `missing`, and `src/cli.rs` checks the flag help.

Decided by David, 2027-01-01: the CLI neither refuses nor warns about a walk with no
root and no `where`. It is a legitimate way to get `edges` and `dangling` for a
whole store.

Left to IMP-035: the carried-ids example runs as printed, but the guide does not
declare the two entities it names.
