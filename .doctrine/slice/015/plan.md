# Implementation Plan SL-015: Search: find entities by the words they contain, ranked, with a snippet

Prose companion to `plan.toml`. The phase list, criteria and verification live
in the TOML; the design's commitments and where each is met are in
`commitment-ledger.toml`.
<!-- Reference forms: `lib:reference/glossary.md` § reference forms. -->

## Overview

```
PHASE-01  fix the bar ─► PHASE-02  search.rs ─► PHASE-03  the key, --search ─► PHASE-04  find, f ─► audit
   │                       (pure)                  (query, q, render, r)          (hits, guide)       ▲
   └────────────────────── table and rule, judged by hand against rg ─────────────────────────────────┘
```

## Sequencing & Rationale

**The bar comes first, in a phase of its own.** The design review's fourth finding
(RV-041 `F-4`) asks how the audit will decide whether search beats `rg`. Its answer
needs a table of needs and targets written before anyone can see what search returns.
The finding says "before `find` exists". This plan is stricter: `q --search` in PHASE-03
already shows a ranking, so the table precedes all search code. The commit order is the
proof.

**The table's author must be a fresh context.** Whoever wrote this plan, or reads the
research folder, has seen the prototype's top five for the phrases, and the design shows
one of them. So the author gets a brief and the store, and returns text.

**Judging per group.** David's rule asks for a majority of wins among the words and among
the phrases. `rg` lists more than ten files for most of the words, so `find` loses those
only by missing; a pooled count could hide a poor result on phrases.

**The pure module next.** `search.rs` holds every rule that is easy to get subtly wrong:
spans, stems, statistics, rounding, character boundaries. Alone, each has a unit test
with no store and no binary. The stemmer's test is the phase's first, because the match
rule depends on it.

**Then the key, before the verbs.** `find` is a third printer of a selection that
`query` and `render` already print. With the key in place first, the unedited reply
suites show that existing replies did not move, and PHASE-04 adds only a printer and a
reading of the line.

**The guide is not a phase.** A test fails when a verb, flag or key is missing from the
guide, so each phase documents what it adds.

**No phases run in parallel.** Each of PHASE-02 to PHASE-04 needs the one before it.
PHASE-01 touches no code, but must be committed first.

## Left to the audit

The measurement itself: F-4's steps 2 to 5, by hand, at the metanoia commit the table
records. A verdict that search does not beat the baseline is an audit finding, and
IMP-030's alternative (teach the `rg` and `jq` recipe instead) then goes to David.

macOS (STD-003) is proved by CI after a push, not by a phase on this host.

## How this plan reads the design

The design was checked against the tree before planning. No premise fails.

- **The stemmer's API is no longer unknown.** A scratch crate built against
  `rust-stemmers` 1.2.0 during planning: `Stemmer::create(Algorithm::English)`, then
  `stem(&str) -> Cow<str>`. Every stem the design cites came out as it says. The design
  gives the check to the plan's first phase; here it is the first step of the first phase
  that has code (PHASE-02).
- **Lowercasing can change a token's length in bytes.** The design asks for spans; the
  plan fixes them to the original text.
- **The place of `--search` in the flag order** is not in the design. It is read last in
  `dsl::compile`. Its refusal comes from `spec::parse`, which reads keys alphabetically.
- **The module's visibility.** `src/lib.rs` makes a module public only when something
  outside the library uses it. `search.rs` has no caller at all until PHASE-03, so the plan
  names the lint expectation that lets PHASE-02 end green. It fails by itself once unused.
- **`find`'s "Searching" section** sits outside the stretch of the guide that a test reads
  as the list of keys.
