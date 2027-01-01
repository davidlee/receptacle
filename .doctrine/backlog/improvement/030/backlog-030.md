# IMP-030: Search: rank entities by the words they contain, and answer with a snippet

Raised 2027-01-01 from the usage sample recorded in RFC-002. David agreed the direction
that day; nothing here is designed.

## The gap

No query can ask "which entities mention this?". `field~word` needs a field name and does
not rank. In the sample (191 commands, metanoia, 29 and 30 December 2026) agents never
used `~`. They dumped the whole store as id, type, status and title eight times and read
the titles, and they cut 25 replies by bytes with `head -c` or `cut`.

Metanoia's own trial (`r-retrieval-rationale` in that store, 35 runs) records that agents
"list the repository, see the store as files, and grep it".

## Why rank

In metanoia `merge` is in the text of 26 of 217 entities, `erasure` in 19 and `standing` in
53 (corrected 2027-01-01 by SL-015's research; the first counts included ids in references). An
unranked filter on a common word returns a quarter of the store, at about 800 characters a
body. Ranking, a snippet and a limit are what would make this better than `rg`.

## The bar

`rg -l WORD .receptacle` followed by `receptacle r` is the baseline. Search is worth
building only if it beats that. `rg` has three limits here:

- A file is named after its id only when the id is plain; otherwise the index is the only
  map from id to file.
- A body is a JSON string, so a phrase that spans a line break or holds a quote does not
  match.
- It cannot rank, and cannot combine with a type filter or a walk.

David, 2027-01-01: if `rg` with `jq` serves well enough, `receptacle learn` should document
that recipe instead. Either way `learn` should say which it is.

## Sketch, not a design

- **BM25, written here.** The formula is about 40 lines over a map of term counts. The
  `bm25` crate that doctrine uses is built around hashed embeddings and would be a seventh
  dependency. Our own code also fixes the summation order and the tie-break.
- **Taken from doctrine** (`~/dev/doctrine`, GPL-3.0-only, as receptacle is): the
  tokenizer with byte spans (`src/lexical.rs`, `tokenize_with_spans`) and the snippet
  window (`src/search.rs`, `snippet`). About 85 lines together.
- **No index.** The store is in memory and metanoia's bodies total 164 KB. The brief
  defers secondary indexes, and none is needed.
- **A filter and an order together.** Keep the entities that match at least one term;
  order by score unless `order` is given. It composes with `where` and with a walk.
- **Statistics from the whole store, scores for the selection**, so a score does not move
  when a filter is added. Doctrine chose the same.
- **The reply** defaults to `rec_id`, `type`, `title` and a snippet, not bodies.

## To settle in design

- **An entity's text.** Suggested: every string value at any depth, and its own `rec_id`,
  but not the ids it refers to. Otherwise a search for `c-merge` returns all that cite it,
  which is what `$refers` is for.
- **Field weight.** There is no schema, so the title is not known. Start unweighted and
  measure; a short field already scores higher for each match.
- **Inflection.** The tokenizer does not stem: `merge` misses `merged`, where
  `rg -i merg` does not. Prefix matching is cheap and adds noise (`pin` matches `pinch`).
  Measure recall against `rg` on metanoia before choosing.
- **Spelling.** A bare word is a root id in the short form. Search needs a flag
  (`--search "merge scope"`) or a verb (`receptacle find merge scope type=tension`).
- **Determinism.** Float `ln` can differ between platforms and STD-003 requires the tests
  to pass on macOS. Break ties by `rec_id`; keep near-ties out of the tests; decide whether
  the score is printed at all.
- **Absence.** Search reads the whole store, so "no match" is a sound answer (RFC-002,
  rules for every row). A `limit` that cuts the result must still say so.
- **The brief.** It does not mention search. This is a new capability and needs a product
  decision before a slice.

## Related

- RFC-002: the order this sits in, and the usage sample.
- IDE-007 (`$regex`): search removes most of its motive.
