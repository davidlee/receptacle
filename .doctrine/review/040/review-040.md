# Review RV-040 — code-review of CHR-008

Adversarial-review ledger. Structured findings live in the sister
ledger toml; this prose companion carries the reviewer's framing.

## Brief

Subject: all Rust in the crate at `ca04b04` (v0.6.4): 10.5k production lines, 12.4k inline test lines and 17.2k
integration test lines. The changes made after SL-013 without a slice or audit were read first: `$some`, `census`,
`mint`, entity file naming, and the `DROP` and `$not` refusals.

Eleven reviewers worked without seeing each other's results: correctness by region (store twice, write, query, shell),
structure, duplication, contract text, and test quality by region. Three adjudicators then tried to refute every
finding. Only what survived is raised here.

`evidence/` holds the three adjudications, with rejected findings and the reason for each, and two test patches
against `ca04b04`. The adjudications use their own keys: `BEH-n`, `ADJ-n` and `ADJ-TESTS-n`. Paths under `scratch/` in
the findings were temporary.

## Synthesis

**Overall: acceptable.** The design is sound and the code is well tested. One major defect, F-1, should be fixed before
the next release: about 1 in 9 full-precision floats changes when stored. The repair is one dependency feature.

41 findings: no blockers, 1 major, 29 minor, 11 nits.

**By area**

- **Store.** Killing the process never damaged it, in 273 double-crash runs. The open risk is power loss: recovery and
  a retried first write skip directory fsyncs that DEC-003 and DEC-004 require (F-2). The lost-data outcomes come from a
  model, not a real power cut.
- **Write.** Correct, apart from numbers (F-1, F-3).
- **Query.** Correct against an independent model on 5,000 random specifications, which did not cover `order`,
  `select`, `edges` or the short form.
- **Shell.** Minor faults, mostly refusals whose advice does not work (F-5) and `-C` with `..` or a symlink (F-8).
- **Structure.** Sound. The repairs are small deletions; applied together in a copy they removed 318 production lines
  and kept the suite green.
- **Tests.** Strong in effect and larger than they need to be. Mutation testing missed 34 of 1,135 mutants. 181 tests
  can go with no new survivor in the store, declare, predicate and select.
- **The unreviewed changes.** `$some`, `census`, `mint` and file naming have no behavioural defect. The `DROP` refusal can
  name an id the caller never saw (F-20), and the guide overstates the `$not` refusal (F-21).

**Systemic causes**

1. Stored files are read by weaker rules than requests or staged files (F-4, F-13, F-19).
2. Protocol rules reached the ordinary path but not the path that resumes it (F-2, F-30).
3. Text is pinned as a string and not checked by following it (F-5, F-9, F-11, F-21, F-37).
4. Copies and tests are added and never removed (F-12 to F-16, F-41).

**Remediation order**

| step | findings | notes |
|---|---|---|
| 1 | F-1 | one commit |
| 2 | F-30 to F-41, F-12 | tests to add, then deletions; the patches fit `ca04b04`, so apply them before other code moves. F-39 and the wording rewrites are not wholly covered by the patches |
| 3 | F-2 | two fsyncs restore accepted decisions; the third needs D1 |
| 4 | F-14, F-13, F-4, F-19, F-25 | one slice, because STD-001 and STD-002 apply; needs D2 |
| 5 | F-3 | after step 4, same parser; needs D3 |
| 6 | F-5, F-6, F-8, F-9, F-10, F-11, F-20, F-21, F-22 | messages, documents and small faults |
| 7 | F-15, then F-16, F-17, F-26; F-18, F-27, F-28, F-29 | structure, no behaviour change |
| 8 | F-7, F-23, F-24 | need D4, D5 and D6 |

**Decisions for the user**

- D1: add one fsync to every write, so that a power loss cannot leave two journal directories?
- D2: refuse duplicate keys, non-file entries and a manifest without `index.json` when loading a store?
- D3: refuse integers beyond 64 bits?
- D4: refuse `field>=value` and `field<=value` in the short form? This amends DEC-039.
- D5: refuse an empty id everywhere?
- D6: treat a regular file named `.config` as "no project conventions"?

The review recommends yes to each.

The user accepted all six as recommended on 2026-12-31 ("I'll take all 6 as recommended").

Step 4 was scoped above as a slice. The user waived the slice on 2026-12-31 ("yeah i'd waive the slice"), in reply to a
proposal to do step 4 as a direct commit on `main` and then steps 5 to 8 with one commit each.

**Not examined:** real power loss, macOS and case-insensitive file systems, a full disk, performance on large stores.

**Haiku**

> The journal holds fast.
> In the seventeenth digit
> a float slips away.
