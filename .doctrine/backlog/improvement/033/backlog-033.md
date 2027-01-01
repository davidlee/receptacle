# IMP-033: Command names select guide sections, and learn --help lists the sections

Source: the 2027-01-01 critical review of receptacle 0.7.0's agent help (see
ISS-012). This item is its third priority, the selector half.

Size: one agent session. Code in the section lookup of `src/learn.rs` and the
`learn` argument's help; tests in `tests/cli_contract.rs`.

## Problem

`learn SECTION` matches a heading or its first words. The headings are
gerunds and phrases, so the obvious guesses fail:

| Tried | Result | The section is |
|---|---|---|
| `learn query` | refused | `querying` |
| `learn search`, `learn find` | refused | `searching` |
| `learn declare` | refused | `declaring` |

`learn --help` does not list the sections (confirmed on 0.7.0). The first
convenient way to get an index is to ask for a section that does not exist;
the refusal lists them.

## Proposal

- Every command name selects a section: `declare`, `append`, `replace`, `get`,
  `census`, `delete`, `query`, `q`, `find`, `f`, `render`, `r`, `mint`,
  `conventions`. A test walks the command list, so a new command without a
  section fails the build.
- Today's headings stay valid as selectors.
- `learn --help` lists the sections, one line each. One source for that list,
  the refusal's list and IMP-032's index.
- Keep the refusal's listing.

The review's suggested section set, for reference (the split of "Querying"
into `q` / `query` / `predicates` / `relations` / `traversal` is IMP-036):

| Section | Purpose |
|---|---|
| `learn declare` | Identity, patching, references, receipts |
| `learn append` / `replace` | Safe amendments |
| `learn census` | Discovering an unfamiliar store |
| `learn q` | Short-form grammar and examples |
| `learn query` | JSON specification and defaults |
| `learn predicates` | Operators, missing fields, null, contradictions |
| `learn relations` | `$refers`, `$some`, `$elemMatch` |
| `learn traversal` | Direction, depth, filtering, completeness |
| `learn search` | Matching, ranking, snippets |
| `learn render` | Markdown, TSV, projection |
| `learn examples` | Executable recipes |

## Design point

Prefer an alias table from selector to section over renaming headings: it
keeps existing selectors working and lets two commands (`query` and `q`)
point at different sections before IMP-036 splits them.
