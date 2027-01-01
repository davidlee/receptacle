# Search: find entities by the words they contain, ranked, with a snippet

## User Impact

An agent can ask the store "which entities mention these words?" in one call. The reply
lists the best matches first, each with its id, type, title and a short excerpt around the
match. The agent no longer lists the whole store to read titles, or greps the files.

The search combines with what a query can already say: a filter, and a walk.

`receptacle learn` says how to search, and that the store's files are not a query surface.

## Context

IMP-030 holds the case and the sketch; RFC-002 holds the order (row 8) and the usage
sample behind it. In short: in 191 sampled commands agents never used `field~word`, listed
the whole store eight times, and cut 25 replies by bytes. Metanoia's own trial records
agents grepping the store's files.

David agreed the direction on 2027-01-01. The brief does not mention search; DEC-064
records his decision that it fits.

Binding on this slice:

- DEC-019: an existing query keeps its meaning and its reply keeps its shape. Search
  arrives under a name that is refused today.
- DEC-027: nothing is written to stderr on success.
- DEC-034 and DEC-038: `receptacle query` is the complete surface; the short form compiles
  to the same specification and adds no meaning.
- STD-003: the tests pass on macOS. A float score must not make them platform-dependent.
- RFC-002's rule: an incomplete search cannot prove absence.
- The store format does not change, so STD-001 and STD-002 do not apply.

## Scope & Objectives

DEC-063 and DEC-064 fix the shape. The slice delivers:

1. A `search` key in the query specification: one nonempty string of words.
2. A verb `find`, which takes a specification holding `search`, and its short form `f`,
   which takes words. Their reply is a list of hits, each an entity beside a snippet,
   ten by default.
3. `--search "words"` on `q` and `r`, whose replies keep their shape.
4. Matching: any word; a token matches a word by equal stem, or by beginning with it.
5. Ranking by BM25 as one step after `keep` and before `order`, with a platform-independent
   order that ends at `rec_id`. An explicit `order` replaces it.
6. A snippet for each hit.
7. One new module for the tokenizer, the scorer and the snippet.
8. The guide (`learn`) and `docs/cli.md` updated with the code, including a sentence that
   the store's files are not a query surface.
9. A measurement against `rg` on metanoia, made by hand at audit: what `find` returns
   first for the research round's 13 words and 7 phrases, against `rg -l`. IMP-030 sets
   the bar.

## Non-Goals

- No stored index, and no change to `.receptacle/`.
- No embeddings, fuzzy matching or synonym lists.
- No scoring dependency: BM25 is written here, and the `bm25` crate is not used. The one
  new dependency is the stemmer, `rust-stemmers` 1.2.0 (DEC-063).
- `$regex` (IDE-007) is not part of this.
- A size budget for replies in general (RFC-002 row 9). This slice caps only what a search
  returns.
- Field weights and a printed score (DEC-063: not at first).
- Text output from `find`; it replies in JSON only.
- A switch for stemming, and any language but English.
- `rec_position` and document order (IDE-010).
- Pull, steps and saved queries (RFC-002 rows 5, 4 and 10).

## Summary

One new query capability: ranked text search with snippets, composed with the existing
filter and walk, and documented in the guide.

## Follow-Ups

- RFC-002 row 9: the per-field cap may reuse the snippet code.
- Field weight and a printed score, which David wants revisited (DEC-063).
- A later version of `rust-stemmers` than 1.2.0, read before it is taken.
- Ranking by shared neighbours (RFC-002 row 7) would be a second ranker, if ever built.
