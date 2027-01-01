# IMP-034: Subcommand help: syntax, defaults, two or three examples, and a pointer to the guide section

Source: the 2027-01-01 critical review of receptacle 0.7.0's agent help (see
ISS-012). This item is its third priority, the `--help` half.

Size: one agent session. clap help text (the argument definitions) and tests
that the printed examples run.

## Problem

Top-level help is good. Subcommand help is thin where an agent needs it.
`query --help` says only "One specification object; `-` reads stdin"
(confirmed on 0.7.0).

The reviewer's list of what is missing. Confirm each against the 0.7.0 help
output before writing; only the `query` and `f --edges` rows were re-checked
here.

| Help entry | Missing |
|---|---|
| `q` | `!=`, `~`, comma lists, literal coercion, combining conditions |
| `--follow`, `--backlinks` | comma-separated fields, `any`, default depth |
| `--order` | the syntax, e.g. `title:desc` |
| `--limit` | the defaults, 100 and 10 |
| `--budget` | the default, 10,000, and what an expansion is |
| `--edges` | what is returned and when it is useful |
| `--from` | why it exists; that it is given once |
| `declare` | patch semantics, generated identities, `DROP`, how references are read |
| `replace` | exactly one match required; edits apply in sequence |
| `delete` | reply shape, missing targets, exit code |

`f --help` offers `--edges` (confirmed), though the guide says the flag has no
effect on `f`. Either hide it there or say so in its help.

## Proposal

Each major subcommand's help gains:

- the missing syntax and defaults from the table;
- two or three examples (clap's `after_help`);
- one line naming its guide section: `receptacle learn <command>`.

Do not copy the guide into help. Defaults printed in help must come from the
constants the code uses, not from retyped numbers.

The root warning for `--follow` and `--backlinks` is ISS-012's; if that item
has landed, keep its wording.

## Sequencing

Needs IMP-033: the pointer `receptacle learn <command>` only works once
command names select sections.
