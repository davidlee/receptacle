# Notes SL-015: Search: find entities by the words they contain, ranked, with a snippet

Durable per-slice scratchpad — tracked in git. The place to lift anything from a
disposable phase sheet (`.doctrine/state/.../phase-NN.md`) that must survive
`rm -rf` before the slice close-out audit harvests it.

## Harvest
<!-- single-copy: updated in place each harvest; ids only, never restated content -->
fresh-as-of: 2027-01-01 · audit, before reconcile · f4fbcc2

### Produced

- DEC-063, DEC-064; `design.md`; RV-041
- `plan.toml`, `plan.md`, `commitment-ledger.toml`; RV-042, RV-043 (plan reviews)
- PHASE-01 `bca74be`: 'The bar' · PHASE-02 `13f7a21`: `src/search.rs` · PHASE-03 `3133131`:
  the `search` key and `--search` · PHASE-04 `d0d72d2`: `find`, `f` and the documents
- RV-044 (audit), with its reconciliation brief; "The measurement"; corrections to
  `docs/cli.md` and the guide

### Learned

- nothing for the memory store

### Open

- RV-044's reconciliation brief: F-3, F-6, F-8
- STD-003 on macOS: CI, after a push
- DEC-063: field weight, with new evidence in RV-044's synthesis

## Design surface triage, 2027-01-01

The questions are the design run's inquiry graph (`doctrine design show 15`), `inq-1` to
`inq-17`. This section says where each stands and why.

### Shaping decisions (David, 2027-01-01, in conversation)

| inquiry | decision |
| --- | --- |
| `inq-2` | A verb `find`, short form `f`, with its own reply of hits. It compiles to a `search` specification key, which `query`, `q` and `r` also accept with their replies unchanged. |
| `inq-3` | Any word matches. A query word matches a token it is a prefix of. |
| `inq-4` | Beside a walk, search filters and ranks what was reached, as `keep` does. |
| `inq-5` | An explicit `order` replaces the ranking. `rec_position` is IDE-010, not this slice. |
| `inq-6` | No field weight and no printed score at first. To be revisited. |
| `inq-7` | An entity's text is every string at any depth and its own `rec_id`; not the ids it refers to, not the timestamps. |

### Open questions (agent-proposed, for the design to settle)

`inq-8` the key's value and its refusals · `inq-9` the reply of `find` · `inq-10` how
`find` and `f` split, and how `f` tells a search word from a root id · `inq-11` where
ranking enters `select::run` · `inq-12` punctuation in a query word, minimum prefix length,
document count under prefix matching · `inq-13` how the snippet is chosen · `inq-14` a
platform-independent order, and the BM25 constants · `inq-15` the decision that search
fits the brief · `inq-16` the guide and the measurement against `rg` · `inq-17` what is
taken from doctrine.

### Constraining governance

research.md, Thread 1. The ones that shape the design most:

- DEC-007 and DEC-012: nothing derived goes inside an object in `objects`. This is why
  the snippet has a reply of its own (`inq-2`).
- DEC-019: `search` must be a key that is refused today, and existing replies keep their
  shape.
- DEC-006: a total order ending at `rec_id` ascending.
- DEC-034, DEC-038, DEC-039: the short form compiles to the specification and adds nothing.
- STD-003: the same order on macOS and Linux.
- The brief: a recorded decision that search fits it.

### Risks

- **Float scores across platforms.** `ln` may differ in the last bit. A near-tie could
  then order differently. (`inq-14`)
- **`f` is the third reader of one grammar.** A bare word is a root id in `q` and `r`. If
  it is a search word in `f`, the same token means two things. (`inq-10`)
- **A second reply shape.** `find` adds an envelope beside the query envelope; IMP-009
  already records agents confusing the members of one.
- **Sites that enumerate verbs, flags and keys.** About a dozen tests fail until the
  guide, the usage text and the tests agree (research.md, Thread 2).
- **The bar.** If search does not beat `rg -l` then `receptacle r` on metanoia, IMP-030
  says to document `rg` instead.

### Assumptions

- Tokenizing the whole store on each search is fast enough at the sizes receptacle is
  used at. Measured: 8 ms in Python for 217 entities and 30,484 tokens. Not measured: a
  store of tens of thousands of entities.
- Agents will reach for `find` once the guide shows it. The sample cannot show this.
- Prefix matching is enough for English inflection. Measured on 13 words in one store.

## Proposed answers to the open questions, 2027-01-01 (Claude; awaiting David)

Not yet decisions. Recorded here so that a fresh context can resume.

- `inq-8` **The key.** `search` takes one nonempty string. It is split into words by the
  same tokenizer that reads the store. A value that is not a string, or holds no word, is
  refused at exit 2 before the store is read.
- `inq-9` **The reply of `find`.** `{"hits":[{"entity":{…},"snippet":"…"}],"missing":[…],
  "truncated":…,"truncation_reasons":[…]}`. `entity` is the object `query` would return,
  built by the same projection, with `select` defaulting to `type` and `title`. The
  snippet sits beside it and not inside it, so it cannot collide with a stored field
  (DEC-012). No `dangling` and no `traversal`: a caller who wants a walk's provenance uses
  `query` with `search`. Default limit 10, where `query` has 100.
- `inq-10` **`find` and `f`.** `find [JSON]` takes a specification, which must hold
  `search`. `f` takes words: a bare word is a search word, `field=value` is a filter, the
  flags are `q`'s, and a root is given only as `--from=ID`. `q` and `r` gain `--search
  "words"`. All three compile to the one specification (DEC-038).
- `inq-11` **The pipeline.** One new step in `select::run`, after `keep` and before
  `order`: drop what does not match; then, if no `order` was given, sort by score
  descending and `rec_id` ascending. The statistics are taken over the whole store.
  `find`, `query` and `render` are three printers of the one selection.
- `inq-12` **Words.** The query is tokenized as the text is, so `c-merge` is `c` and
  `merge`. A query word of three or more characters matches any token it begins; a shorter
  one matches only itself. A word's document count is the number of entities holding any
  token it matches. A repeated query word counts once.
- `inq-13` **The snippet.** Taken from the entity's string value that holds the most
  matches (the first in stored order on a tie), 80 characters each side of the first
  match, cut on character boundaries, with an ellipsis where text was cut. Empty when the
  only match is in `rec_id`.
- `inq-14` **Order on every platform.** Scores in `f64`, constants k1 = 1.2 and b = 0.75,
  fixed. Before comparing, a score is rounded to a whole number of millionths; equal
  numbers order by `rec_id`. `ln` may differ in its last bit between platforms, and the
  rounding makes a different order require a score within about 1e-16 of a rounding
  boundary. Tests keep clear margins.
- `inq-15` **The brief.** One key and one verb, reading the whole store, is not a general
  query language; the 2027-01-01 sample is the "concrete use" the brief asks for. To be
  recorded as a decision by David.
- `inq-16` **The guide.** A "Searching" section, the two verbs in the commands table,
  `--search` in the short-form table, one executed recipe, and a sentence that the files
  are not a query surface and why. The bar is measured by hand at audit: for the research
  round's 13 words and 7 phrases, `find`'s first ten against `rg -l`, on metanoia.
- `inq-17` **From doctrine.** The tokenizer with spans, adapted; the snippet rewritten
  (doctrine's cuts on byte offsets and returns nothing when a cut lands inside a
  character). One new module, `src/search.rs`: tokenizer, scorer, snippet, all pure.

## Stemming, measured 2027-01-01 (David asked whether it should be an option)

Snowball English against prefix matching, on metanoia. Entities matched:

| query | exact | prefix | stem | substring |
| --- | --- | --- | --- | --- |
| merge / merged | 26 / 2 | 27 / 2 | 27 / 27 | 27 / 2 |
| agent / agents | 47 / 31 | 66 / 31 | 66 / 66 | 69 / 33 |
| decide / decided | 5 / 3 | 14 / 3 | 20 / 20 | 15 / 4 |
| policy / policies | 39 / 4 | 39 / 4 | 41 / 41 | 39 / 4 |
| cite / citing | 10 / 7 | 20 / 7 | 27 / 27 | 21 / 7 |
| retrieve / retrieval | 0 / 11 | 1 / 11 | 12 / 12 | 1 / 11 |
| vocab | 5 | 36 | 5 | 36 |
| identity | 44 | 44 | 51 (adds `identical`) | 44 |
| corpus / corpora | 58 / 26 | 58 / 28 | 58 / 26 | 58 / 28 |

Prefix matching works only when the query is the shorter form. Given the inflected form
it is no better than exact. Stemming gives the same answer for both forms. It misses
abbreviations (`vocab`), which prefix catches, and it merges some unrelated words
(`identity` with `identical`).

Script: `research/raw/stemming.py` (needs `snowballstemmer`; run with `uv run --with`).
Claude's proposal, replacing the first half of `inq-12`: a token matches a query word when
their stems are equal, or when the token begins with the word (three characters or more).
Always on, no switch. Open: a crate or a port (`inq-17`).

## Changes to the proposed answers after DEC-063, 2027-01-01

- `inq-12`, first half, is now decided: stem equality, or a prefix of three characters or
  more (DEC-063). Still proposed: the query is tokenized as the text is; a word's document
  count is the number of entities holding any token it matches; a repeated word counts once.
- `inq-17`: the stemmer is `rust-stemmers` 1.2.0. Every token of the store is stemmed on
  each search; on metanoia that is 30,484 tokens, 3,652 distinct, so stem each distinct
  token once.
- The snippet (`inq-13`) must find a match by the same rule as the search, stem or
  prefix, or a hit could have no snippet.

## After the design review (RV-041), 2027-01-01

RV-041 raised four findings; all are answered, and F-1 to F-3 are verified. The design
changed in sections 2, 4 and 5 (run revision 25). The scope and the design-target
selectors did not move.

**A further pass: none is needed before planning.** The pass covered overlapping terms,
nested data, snippet selection, incomplete walks, explicit ordering and the strength of
the evidence. What it did not and could not probe is the `rust-stemmers` 1.2.0 API, which
the design leaves to the plan's first phase.

**For the plan: RV-041's F-4 is open by design.** It is routed `control`, so its criterion
is on the ledger and not in `design.md`. Read it with `doctrine review show RV-041 -f F-4`
and turn it into phase criteria:

- a table of need, target ids and `rg` pattern for the 13 words and 7 phrases, committed
  in a phase that ends before any phase in which `find` exists;
- the measurement against `rg -l`, `jq` and `receptacle r`, by hand at audit, judged by
  the rule the response states.

The raiser verifies F-4 after `doctrine slice phases`, against those criteria. The verdict
rule (wins outnumber losses) is Claude's proposal; David accepted the design with it
pending and has not ruled on it separately.

## Planning, 2027-01-01

- `rust-stemmers` 1.2.0, probed in a scratch crate: `Stemmer::create(Algorithm::English)`,
  `stem(&str) -> Cow<str>`. Every stem `design.md` cites is as it says. `corpus` and
  `corpora` do not share one.
- Metanoia tracks `.receptacle` in git, so a commit pins the store for RV-041 F-4.
- The plan's author has read `research/raw/measurement.txt`, so must not write
  PHASE-01's table.
- **The verdict rule (David, 2027-01-01).** Search beats the baseline when wins outnumber
  losses among the 13 words and, separately, among the 7 phrases. Both must hold. This
  replaces step 5's pooled count in RV-041 F-4; the per-row win, loss and tie are
  unchanged. Claude recommended it, because `rg` lists more than ten files for most of the
  words, so the words could hide a poor result on phrases. His reply: "your rec".

## The bar

What search must find on metanoia, and how the audit judges it against `rg`. Written in
PHASE-01, before any search code, from RV-041 F-4 (the design review's finding that the
audit needs a rule it can fail). Nothing here has been measured.

### The table

Targets were read at metanoia commit `109f96d7cd52b39091bc950e504b7ea8d5e4f407`, where
`.receptacle` matched HEAD. They were chosen by reading the whole store, 217 entities,
never from the output of the research prototype or of any ranked search. The author and the
checker were two fresh contexts that had read nothing of this slice.

A target is an entity that answers the whole need by itself. "Reused" names the targets
that were already in the prototype's first five for that phrase
(`research/raw/measurement.txt`); the mark changed no target. The prototype listed no
first five for the single words, so they have no mark.

Words:

| # | word | need | targets (`rec_id`) | `rg` pattern |
| --- | --- | --- | --- | --- |
| 1 | merge | How are records from different corpora merged, and what happens when they conflict? | `c-merge`, `l-union-unpacked` | `merge` |
| 2 | pin | When should a reference pin a version rather than float, and what does a pin tell the reader? | `l-pinned-floating` | `pin` |
| 3 | erasure | What can erasure achieve once a record has been copied to other corpora? | `l-erasure-second-set`, `t-indep-erase`, `t-erasure`, `r-case2-review-response`, `case-2-client` | `erasure` |
| 4 | publish | Whose act or policy causes something to be published outside its corpus? | `c-exchange` | `publish` |
| 5 | cite | How does a record in one corpus cite a record in another? | `c-exchange`, `c-bounded-corpus` | `cite` |
| 6 | retrieve | Do agents retrieve existing records during ordinary work, and what makes them do so? | `l-trial-retrieval`, `r-retrieval-rationale`, `r-retrieval-rationale-round-2` | `retrieve` |
| 7 | disclose | How is disclosure across a corpus boundary controlled, and what can leak in spite of it? | `l-disclosure`, `l-narrow-to-wide` | `disclose` |
| 8 | supersede | How do I record in this store that one record supersedes another? | `start-here`, `vocab` | `supersede` |
| 9 | standing | What is a standing policy, and what can it cover without a separate act for each match? | `c-standing-policy` | `standing` |
| 10 | receipt | Must a corpus create a record every time it receives something? | `c-disclosure-evidence`, `c-receipt-publication`, `c-evidence-boundary`, `case-record-shape` | `receipt` |
| 11 | grep | How well does plain grep serve agents who are looking for a record? | `r-retrieval-rationale`, `r-retrieval-rationale-round-2` | `grep` |
| 12 | identity | What gives a corpus, a record and a version its identity, and how much of that is settled? | `q-ids`, `c-id-construction` | `identity` |
| 13 | vocab | What do this store's field names, types and status values mean? | `vocab` | `vocab` |

Phrases:

| # | phrase | need | targets (`rec_id`) | `rg` pattern | reused |
| --- | --- | --- | --- | --- | --- |
| 14 | merge scope | Does the merge rule apply only between corpora, or also to competing writes inside one? | `c-merge`, `l-union-unpacked` | `merge` | none |
| 15 | pin order citing | Does a pin show when the citing record was written, or what its author had read by then? | `t-case2-pin-order`, `l-pinned-floating` | see below | both |
| 16 | receipt publication | Does receiving a record ever by itself cause a new record to be published? | `c-receipt-publication`, `c-exchange` | `receipt` | both |
| 17 | evidence not instruction | May a reader treat what a stored record says as an instruction, or only as evidence? | `l-evidence-not-instruction`, `start-here` | `instruction` | both |
| 18 | agents grep store files | Do agents go straight to the store's files with grep instead of using its command? | `r-retrieval-rationale`, `r-retrieval-rationale-round-2`, `l-trial-retrieval` | `grep` | `r-retrieval-rationale`, `l-trial-retrieval` |
| 19 | closed vocabulary relation labels | Should relation labels come from a closed vocabulary, or may a record use any label? | `pa-relation-friction` | `closed vocabular` | `pa-relation-friction` |
| 20 | who decided erasure | Has anyone decided how erasure is to be handled, and if so who? | `t-erasure`, `d-merge-accepted`, `r-revision-dispositions` | `erasure` | `t-erasure` |

Row 15's pattern, out of the table because it holds a bar:

```
\bpin(s|ned)?\b
```

### What the check changed

The checker confirmed that all 37 distinct targets the author proposed exist. Of 57
pairs of row and target it found 42 that answer the need, 14 that answer part of it and
one that does not. The 15 were read again in the store and settled by one rule: a target
that does not answer the whole need by itself comes out. 14 came out:

| row | removed | why |
| --- | --- | --- |
| 3 | `t-case2-erase-state` | one limit, in a request for tests; its `answered-by` names the answer |
| 4 | `c-receipt-publication`, `l-disclosure` | what can permit publication, not whose policy; what an act must distinguish |
| 6 | `d-capture-reuse` | that agents tend not to search; what would make them is only implied |
| 7 | `c-exchange` | the control, not the leaks |
| 14 | `d-merge-scope` | confines the problem of many writers to one corpus; does not state the merge rule or its reach |
| 15 | `r-case2-review-response`, `case-2-client` | each answers one half of the need |
| 16 | `l-receipt-publication`, `case-record-shape` | asks the question; offers a default about routine provenance |
| 17 | `pa-forgettable` | quotes another system's rule |
| 19 | `c-vocabulary-layers`, `d-vocabulary-layers`, `c-vocab-as-data` | none says whether a label may come from outside a closed set |

Row 13 keeps `vocab`, though it lists some types and status values without a meaning. It
is the store's own glossary, and explains the fields and most of the conventions.

Two removed targets, `d-merge-scope` and `l-receipt-publication`, were the prototype's
first result for their phrase. So the rule made the bar harder for search there.

### The procedure, for the audit

Everything runs in a metanoia checkout at the commit above. If metanoia has moved, use a
scratch clone at that commit. Never move or write to David's checkout.

**Baseline**, for each row, with the row's pattern in `$pattern`:

```sh
rg -l -i -g '!index.json' -e "$pattern" .receptacle | sort > files  # 1. the files listed
xargs -r -d '\n' jq -r .rec_id < files > ids                        # 2. each file's rec_id
xargs -r -d '\n' receptacle r < ids                                 # 3. read them
```

Write `files` and `ids` outside the checkout. Step 2 is needed because a file name is the
id only when the id is plain.

- Cost: the number of files listed. `rg` does not rank, so every listed entity must be read.
- Miss: no target is among them.

The research prototype's substring set (`research/raw/bm25-prototype.py`) is not a
baseline and must not stand in for these commands.

**Search**, for each row: `receptacle f` with the row's word or phrase and no other
argument, for example `receptacle f merge scope`. Use the binary built from this slice,
not the one on PATH unless it is the same build.

- Cost: the rank of the first target among its ten hits.
- Miss: no target is among them.

**Judging a row:**

| verdict | when |
| --- | --- |
| win | `find` hits, and the baseline misses or lists more files than `find`'s rank |
| loss | `find` misses and the baseline hits, or `find`'s rank is greater than the number of files listed |
| tie | every other case, both missing included |

Read the verdicts in that order. F-4's words overlap in one case: the baseline misses, and
lists fewer files than `find`'s rank. That row is a win, because the baseline never
reached an answer. The loss by rank compares two costs, so it needs a baseline that hits.

Example: `find` ranks the target tenth and `rg` lists four files that include it. Ten is
greater than four, so the row is a loss. If `find` does not return the target at all, the
row is a loss too.

**The verdict** (David, 2027-01-01; see "Planning"). Search beats the baseline when wins
outnumber losses among the 13 words and, separately, among the 7 phrases. Both must hold.
This replaces F-4's pooled count.

**What the audit records here:** both costs and the verdict for each row, each loss with
its cause, the verdict for each group, and the overall verdict. If search does not beat the
baseline, that is an audit finding, and IMP-030's alternative (document the `rg` and `jq`
recipe in `learn`) goes to David.

The table is fixed from this commit. The audit changes no need, target or pattern after
seeing a result. It records a doubt about a row beside the result.

### The measurement (audit, 2027-01-01)

Search beats the baseline in both groups, so the verdict is that **search beats `rg`**.

| group | wins | losses | ties | wins outnumber losses |
| --- | --- | --- | --- | --- |
| 13 words | 11 | 0 | 2 | yes |
| 7 phrases | 5 | 1 | 1 | yes |

Run in `~/dev/metanoia` at `109f96d`, `.receptacle` clean before and after (its modified
`flake.lock` and `flake.nix` are outside the store). Binary: `target/debug/receptacle`, built
from `src/` as of `d0d72d2`, for both sides. No need, target or pattern was changed.

`rg` cost is files listed; `find` cost is the rank of the first target in its ten hits.

| # | query | `rg` files | `rg` hits | `find` rank | verdict |
| --- | --- | --- | --- | --- | --- |
| 1 | merge | 51 | yes | 6 | win |
| 2 | pin | 35 | yes | 1 | win |
| 3 | erasure | 22 | yes | 1 | win |
| 4 | publish | 12 | no | miss | tie |
| 5 | cite | 21 | yes | 7 | win |
| 6 | retrieve | 1 | no | 2 | win |
| 7 | disclose | 16 | no | miss | tie |
| 8 | supersede | 16 | yes | 2 | win |
| 9 | standing | 57 | yes | 5 | win |
| 10 | receipt | 6 | yes | 2 | win |
| 11 | grep | 5 | yes | 3 | win |
| 12 | identity | 51 | yes | 7 | win |
| 13 | vocab | 39 | yes | 6 | win |
| 14 | merge scope | 51 | yes | miss | **loss** |
| 15 | pin order citing | 21 | yes | 1 | win |
| 16 | receipt publication | 6 | yes | 2 | win |
| 17 | evidence not instruction | 10 | yes | 1 | win |
| 18 | agents grep store files | 5 | yes | 1 | win |
| 19 | closed vocabulary relation labels | 1 | yes | 1 | tie |
| 20 | who decided erasure | 22 | yes | 4 | win |

**The loss, row 14.** `c-merge` is thirteenth of 55 matches and `l-union-unpacked` does not
match. Neither holds a word of `scope`'s stem, so each is found by `merge` alone or not at
all. `l-union-unpacked` holds neither word in its text: `rg` lists it only because it refers
to `c-merge`, and a reference's id is not text (DEC-063). The same search with `limit` 13
reaches `c-merge`.

**The two ties with no target.** Stemming does not join a verb to its noun here: `publish` does
not reach `publication`, nor `disclose` `disclosure`. `rg` misses for the same reason. Searching
the noun puts `l-disclosure` fourth, but `c-exchange` only twelfth.

**How far the result reaches.**

- Row 6 is a win by David's ruling on a baseline miss, not by a shorter list. Without it the
  words stand at 10 to 1 at worst, and the verdict holds.
- The rule counts entities to read, not time or tokens, and charges `rg` for every file listed.
  An agent that reads titles first would pay less, so the rule favours search on common words.
- Row 14 is the one phrase with no target in the prototype's first five, and it is the one
  loss. The other six are marked "reused". The author was blind, but those six were phrases on
  which ranking was already known to do well.
- One store, 20 queries, one run. Ranks are deterministic.

## Implementation run

User rulings, 2027-01-01:

- David approved the plan and the start of execution ("yes").
- Execution runs under `/super-orchestrator` with **Anthropic subagents as the workers,
  not pi**, at every tier, the `sub-orchestrator` agent included.
- The verdict rule: see "Planning".

Already settled, so not an interrupt:

- `rust-stemmers` `=1.2.0` is an accepted new runtime dependency (DEC-063). Any other new
  dependency, or another version, is David's decision.

Facts checked before the run:

- `just check` exits 0 on the host at `4912ed1` (about 12 s warm). Host gate command:
  `just check`.
- Metanoia's `.receptacle` is clean at its HEAD, `109f96d`.
- `receptacle` on PATH is 0.6.5, which has no search. New behaviour is in
  `target/debug/receptacle`.

Seat preflight, 2027-01-01:

- `just check` exits 0 on the host at `c90d5fc`; the tree was clean. Metanoia's store is
  still clean at `109f96d`.
- The quotient-forms step was skipped: no pi workers in this run.
- Background tasks are enabled, so a spawn wakes its parent by notification. Nesting is
  allowed.

**PHASE-02's base: `bca74be4821a79be710ebfbb51218d19cf79bfb8`.** `just check` exits 0 there
(host, 2027-01-01). PHASE-04/VA-2 diffs from this commit.

### PHASE-02, mutation probes (VA-1)

One edit to `src/search.rs` each, `cargo test --lib search::`, then the inverse edit. The
file's sha256 was `a3722c50…` before the first probe, after every one and at the end.

| mutation | tests that turned red |
| --- | --- |
| drop the stem test | `a_short_word_matches_by_stem_and_never_by_prefix` and 3 more |
| drop the prefix test | `words_with_one_stem_are_one_term` and 5 more |
| prefix minimum of two | `a_short_word_matches_by_stem_and_never_by_prefix` |
| exclude the reserved times at every depth | `a_reserved_time_is_text_below_the_root` and 3 more |
| n(w) from the ranked ids | `the_statistics_are_the_whole_stores` |
| k1 = 1.3 | `the_score_is_the_formulas` |
| b = 0 | `the_score_is_the_formulas`, `every_spelling_of_one_term_scores_alike` |
| compare raw scores | `scores_compare_as_whole_millionths`, `the_score_is_the_formulas` |
| drop the tie-break to `rec_id` | `equal_scores_order_by_id`, `scores_compare_as_whole_millionths` |
| count a two-term token twice | `a_token_matching_two_terms_counts_once_in_a_snippet` |

Three more, outside the criterion, were also red: the last string wins a tie; a reference is
not skipped; a window of 79.

The expected scores in `the_score_is_the_formulas` were computed from the design's formula in
decimal arithmetic before the module existed, and the code matched them unadjusted.

### PHASE-03, mutation probes

One edit each, then the inverse edit; the file's sha256 matched afterwards every time. The
first two were run by the worker and again by the orchestrator.

| mutation | tests that turned red |
| --- | --- |
| statistics from the kept entities only, without a walk | `the_statistics_ignore_the_selection`, at its filter case |
| the same, beside a walk | `the_statistics_ignore_the_selection`, at its walk case |
| rank after the limit | `limit_keeps_the_best`, `order_replaces_the_ranking` |
| rank after `sort_ids` | `order_replaces_the_ranking` |
| rank before the walk | `search_filters_what_a_walk_reached_and_leaves_its_account` and 2 more |
| `--search` read before `--from`, refusing `""` itself | `search_sets_the_key_it_names`, `a_search_without_words_is_refused_before_the_store` |

`tests/search.rs` was written after the key and the step, which the unit tests had driven. It
was seen red by making the key unknown again: all ten tests failed.

### PHASE-04, mutation probes and VA-1

One edit each by the orchestrator, then the file restored; its sha256 matched every time.

| mutation | test that turned red |
| --- | --- |
| `find` keeps the specification's default limit | `the_defaults_give_way` |
| `find`'s 10 overrides a given limit | `the_defaults_give_way` |
| the snippet is cut from the projected entity | `a_stored_snippet_field_is_the_entitys_own` |
| no refusal without `search` | `find_and_f_need_search` |
| `--search`'s words before the bare ones | `a_bare_word_of_f_is_a_search_word` |

`the_search_recipe_runs_in_both_spellings` was never red: the verbs existed before it.

VA-1's first reading, by a fresh read-only agent, failed the documents. Sentences older than
`find` had become false beside a search ("with no order, a walk answers in discovery order",
"a request that supplies follow adds `traversal`"), and both documents lacked how the string
is split, that `frontier` is not cut by search, and that a search reads the whole store.
All were corrected; the orchestrator read the corrected text against the findings.

## Autonomy log

- PHASE-01 · VA-1 · 15 disputed row/target pairs settled by one rule, "answers the whole need by itself": 14 removed, `vocab` kept in row 13; no need or pattern changed · the checker's verdict was "partly" or "no" on each, confirmed by reading the store · sub-orchestrator
- PHASE-01 · EX-3 · the procedure adds exact commands, a scratch clone if metanoia has moved, and a rule that the table is frozen from its commit · the audit must be repeatable and F-4 leaves these open · sub-orchestrator
- PHASE-01 · EX-3 · F-4's win and loss both hold when the baseline misses and lists fewer files than `find`'s rank; read as a win · F-4's win clause names a baseline miss outright, and a cost is only comparable on a hit. It favours search, so David may overrule it before the audit · sub-orchestrator
- PHASE-02 · EX-5 · "once per search" is read as once per distinct token in one `rank` call; each `snippet` call keeps its own memory of tokens, so `find` stems the words of its (at most ten, by default) shown entities again · sharing it would tie a pure function to the ranking that came before it · sub-orchestrator
- PHASE-02 · EX-5 · one function, `search::rank`, both filters and sorts · PHASE-03 runs `order::sort_ids` after it, which does nothing without keys and otherwise replaces the order totally, so no separate filter is needed · sub-orchestrator
- PHASE-03 · EX-1 · `search::Query` is `pub` inside its `pub(crate)` module, as `Predicate` is · `Spec` and `Selection` are public and hold it in public fields; nothing outside the crate can name it · sub-orchestrator
- PHASE-03 · EX-7 · the guide's `search` entry already says that an empty answer with `truncated` true is not proof of absence · the key is usable from this phase; PHASE-04 pins its own sentence and may move this one · sub-orchestrator
- PHASE-04 · EX-6 · the sentence on an empty answer with `truncated` true moved from the `search` entry to 'Searching', in the guide and docs/cli.md · one copy, where the next step is given · sub-orchestrator
- PHASE-04 · EX-6 · sentences outside 'Searching' that search made false or incomplete were corrected too, and the pin in `traversal_says_when_frontier_and_objects_differ` widened to name search · EX-7 asks the documents to agree, and the `query` half of these dates from PHASE-03 · sub-orchestrator
- PHASE-04 · EX-7 · README.md states the defaults, the bare word and "unknown, not absence", and links to docs/cli.md 'Searching' for the rest · it is an introduction; what it says agrees with the guide · sub-orchestrator

## For the audit (seat, 2027-01-01)

**F-4's overlap (David, 2027-01-01, before any measurement).** A row is a win when `find`
reaches the target and the baseline misses it, however few files the baseline lists. This
confirms PHASE-01's reading, so "The bar" stands as written. His reply: "yes".

Leads from the hand-backs that the log does not hold:

- PHASE-03: `tests/search.rs` was written after the code it covers. It was seen red by
  making the key unknown again.
- PHASE-04: `the_search_recipe_runs_in_both_spellings` passed on its first run.
- PHASE-04/VA-1: the fresh reader found defects in the documents; they were corrected, and
  the corrected text had no second fresh read. The corrected claims on order and word
  splitting have no pin.
- PHASE-04/EX-7 says README.md states "the same facts as the guide"; it omits some by choice.
- The guide's Short form sentence "the bare id, --from=ID and -j are the escapes" holds for
  `q` and `r` only.
- `f 'priority>3'` searches for `priority` and `3`, where `priority>=3` is refused. `f ""`
  gets the invalid-value refusal, not "find needs search".
- STD-003 on macOS is unproved until CI runs after a push.
- `doctrine slice conformance 15` lists `tests/readme_example.rs` as undelivered: it runs the
  documents' `console` blocks, so the new ones needed no edit there. `notes.md` is its one
  undeclared path.
- `doctrine design show 15` calls RV-041's review pass stale against the current design.
