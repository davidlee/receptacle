# Notes SL-015: Search: find entities by the words they contain, ranked, with a snippet

Durable per-slice scratchpad — tracked in git. The place to lift anything from a
disposable phase sheet (`.doctrine/state/.../phase-NN.md`) that must survive
`rm -rf` before the slice close-out audit harvests it.

## Harvest
<!-- single-copy: updated in place each harvest; ids only, never restated content -->
fresh-as-of: 2027-01-01 · slice `ready`, plan approved by David · 4912ed1

### Produced

- DEC-063, DEC-064 (accepted); `design.md` (locked); RV-041 (done)
- `plan.toml`, `plan.md`, `commitment-ledger.toml`; RV-042, RV-043 (plan reviews, done)

### Learned

- nothing for the memory store: the review's corrections are in `design.md`

### Open

- the measurement in RV-041's F-4 (verified): the audit runs it by PHASE-01's table
- the verdict rule: ruled on by David (see "Planning"); PHASE-01 copies it into 'The bar'
- `rust-stemmers` 1.2.0 API: probed at planning (see "Planning"); pinned by test in PHASE-02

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

## Autonomy log
