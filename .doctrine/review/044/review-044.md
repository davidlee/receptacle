# Review RV-044 — reconciliation of SL-015

Adversarial-review ledger. Structured findings live in the sister
ledger toml; this prose companion carries the reviewer's framing.

## Brief

Conformance audit after the four phases. Surface: `main`, code range `bca74be..d0d72d2`, in the
primary checkout. Self-audit: one agent drives both roles. A fresh agent that had not read the
slice's notes reread the documents.

Lines of attack:

- **The bar** (RV-041 F-4, commitment C-52). Does `find` beat `rg` on metanoia, by the frozen
  table and David's two rulings?
- **Replies that existed.** They must not move (DEC-019).
- **Absence.** No hits from a walk that was cut short must say so (RFC-002).
- **The documents.** The corrected text had no second fresh reading. README.md says less than
  the guide.
- **The rules of `search.rs`** against design sec-2 and sec-4, repeated stemming included.
- **Conformance** and the leads in the slice's "For the audit".

## Synthesis

**Search earns its place.** By the rule fixed before any search code existed, `find` beats
`rg -l` followed by `receptacle r` on metanoia in both groups: 11 wins, no loss and 2 ties among
the 13 words; 5 wins, 1 loss and 1 tie among the 7 phrases. IMP-030's alternative, documenting
the `rg` recipe instead, is not triggered. The per-row costs, the cause of the loss and the
limits of the evidence are in the slice's notes, "The measurement".

**The code does what the design says.** The audit read `src/search.rs` and the diff of every other
source file. Search is one step between `keep` and `order`, scored over the whole store; `f` and
`find` meet in one constructor; `src/order.rs` and the four suites that pin existing replies are
unedited. The one departure is that `find` stems the words of its shown hits a second time (F-8).
It costs about half a millisecond at the default limit, and the code's shape is better than the
design's sentence.

**The documents needed the second reading.** It found six older sentences that `f` or `search` had
made false (F-1) and five facts that neither full document stated (F-2). All are corrected, and
the corrections were themselves reread.

Three findings (F-4, F-5, F-7) were withdrawn for faulty raising and raised again as F-8, F-9
and F-10.

Risks that stand:

- **macOS is unproved** (STD-003). CI runs it after a push.
- **The evidence is narrow**: one store, 20 queries, and a rule that counts entities to read. Six of
  the seven phrases already had a target in the prototype's first five; the seventh is the loss.
- **A verb can miss its noun.** `publish` and `disclose` found no target. The guide now says so.
- **No field weight.** For `merge`, `standing` and `vocab` the target's own id holds the word, and it
  ranked sixth, fifth and sixth. DEC-063 marks field weight for a second look; this is evidence.

Accepted: F-9, the loss on `merge scope`, which follows from matching any word and from a
reference's id not being text.

`doctrine design show 15` marks RV-041's pass stale. All five design sections read as reviewed and
`design.md` has not changed since the lock commit, so the audit raised nothing on it.

## Reconciliation Brief

### Per-slice (direct edit)

- **F-3** · `design.md` sec-5, "Design targets", the row for `docs/cli.md` and `README.md`: split it.
  `docs/cli.md` states the same facts as the guide; `README.md` introduces search and links to them.
- **F-8** · `design.md` sec-2, "Cost": "Each search tokenizes the whole store and stems each distinct
  token once." Say that ranking stems each distinct token once, and that `find` stems the words of
  each shown entity again for its snippet.
- **F-6** · `doctrine slice selector rm 15 tests/readme_example.rs`, which is what conformance reads.
  Mirror it in `design.md` sec-5: that file runs the documents' console blocks and needs no edit.

### Governance/spec (REV)

None. No finding touches an ADR, a standard, or DEC-063 and DEC-064.

## Reconciliation Outcome

David, 2027-01-01: "reconcile and close", given after the audit's report described these three
corrections.

### Direct edits applied

- F-3 · `design.md` sec-5, "Design targets": `docs/cli.md` states the guide's facts; `README.md` is an
  introduction that links to both.
- F-8 · `design.md` sec-2, "Cost": ranking stems each distinct token once; `find` stems a shown
  entity's words again for its snippet, and why.
- F-6 · selector `tests/readme_example.rs` removed from the slice, mirrored in `design.md` sec-5.
  `doctrine slice conformance 15` now lists nothing undelivered. Its one undeclared path is
  `notes.md`, which F-6 accepts.

### REVs completed

None; the brief had no governance or spec item.

### Fixed in the audit, tolerated, aligned or withdrawn

- F-1, F-2: fixed in the audit (`f1419f9`).
- F-9: tolerated. F-10: aligned. Rationale in each disposition.
- F-4, F-5, F-7: withdrawn, and raised again as F-8, F-9 and F-10.
