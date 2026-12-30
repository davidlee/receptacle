# IMP-025: No compact read: a one-line-per-entity listing, and one field as raw text

receptacle has two read forms: a JSON envelope, and Markdown with whole bodies. Agents
mostly want something between: a list of ids, statuses and titles, or one field's
text.

## Evidence

Counts come from the 2026-12-30 usage sample: 397 shell commands that call receptacle, across five projects. RFC-001 § *Usage sample* gives the method and limits.

- 43 commands pipe `q`, `query` or `get` into `jq` or Python. 15 rebuild a table or
  list; 9 extract one raw body (`jq -r '.objects[0].body'`).
- 31 cut the JSON with `head -c` or `tail -c`, which can split a record and hides
  `truncated`, the envelope's last-but-one member.
- 48 cut rendered Markdown with `head`, `tail`, `grep` or `sed`, three of them to
  get headings only.

Size explains it. Rendering one metanoia section costs 19–23 KB; the same section as
headings and ids is 2–4 KB (`--select title -i`). That spelling exists and agents
rarely found it.

## Shape

- **A listing format**: one entity per line, tab-separated, columns from `--select`.
- **One raw field**: `get ID --field body` prints the string alone.
- **A sentence in the guide** for the outline that already works:
  `receptacle r X --backlinks part-of --select title -i`. This part can ship alone.

## Decide first

- Where the listing reports truncation and missing ids. It has no envelope, and stderr
  on success is ruled out (DEC-027). `render` prints a notice first; do the same.
- How a tab or newline inside a value is escaped.
- How a reference prints. Ids alone, not JSON: the complaint IMP-003 makes about
  `--show-fields`. Share one formatter.

## Resolved, 2026-12-30

Built without a slice, on the shape David agreed in DEC-049, which answers the *Decide
first* list: `-f tsv` on `render` and `r`, and `get ID --field NAME`. The guide's
*Reading only what you need* section teaches both and the outline spelling.

`src/plain.rs` is the shared value formatter, `src/render_tsv.rs` the listing. Tests:
`tests/compact_read.rs`.
