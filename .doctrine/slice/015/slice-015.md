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

David agreed the direction on 2027-01-01. The brief does not mention search, so the design
must end in a recorded decision that it fits the brief, as DEC-059 and DEC-060 did for
`$some` and `census`.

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

1. A way to give search words in a query specification, and in the short form.
2. Matching entities ordered by BM25 score, with a stated, deterministic tie-break. The
   statistics come from the whole store; the scores are given to the selection.
3. A snippet for each match.
4. A default reply for a search that is small: identity, type, title, snippet.
5. The guide (`learn`) and `docs/cli.md` updated with the code.
6. A measurement against `rg` on metanoia that shows what search finds and `rg` does not,
   and the reverse. IMP-030 sets the bar: better than `rg -l` followed by `receptacle r`.

The design settles, from IMP-030's list:

- what text an entity contributes, and whether fields are weighted
- inflection: exact tokens, prefix matching, or a stemmer
- the spelling: a specification key, and a flag or a verb in the short form
- whether a match needs every word or any word
- whether the score is printed
- how search meets `order`, `limit`, `select`, `render`, and a walk's `keep`

## Non-Goals

- No stored index, and no change to `.receptacle/`.
- No embeddings, fuzzy matching or synonym lists.
- No new dependency unless the design shows the need. The `bm25` crate is not assumed.
- `$regex` (IDE-007) is not part of this.
- A size budget for replies in general (RFC-002 row 9). This slice caps only what a search
  returns.
- Pull, steps and saved queries (RFC-002 rows 5, 4 and 10).

## Summary

One new query capability: ranked text search with snippets, composed with the existing
filter and walk, and documented in the guide.

## Follow-Ups

- RFC-002 row 9: the per-field cap may reuse the snippet code.
- Ranking by shared neighbours (RFC-002 row 7) would be a second ranker, if ever built.
