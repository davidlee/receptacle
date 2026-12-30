# Notes SL-013: Entities record when they were created and last updated

Durable per-slice scratchpad — tracked in git. The place to lift anything from a
disposable phase sheet (`.doctrine/state/.../phase-NN.md`) that must survive
`rm -rf` before the slice close-out audit harvests it.

## Harvest
<!-- single-copy: updated in place each harvest; ids only, never restated content -->
fresh-as-of: 2026-12-30 · ready, no phase started · ffd926e plus REV-004

### Produced

- SL-013 — design.md and its code-impact selectors
- RV-038 — adversarial review and writer integration evidence requirement
- plan.toml, plan.md — seven phases; RV-038 F-2 is transcribed as PHASE-05/EX-5
- REV-004 — ADR-001 amended to reserve the two names
- ISS-008 — flake fileset omits docs/ (outside this slice)

### Learned

- DEC-027 — limits on contradiction diagnostics for range predicates
- DEC-001 — distinction between invalid input and clock failure

### Open

- DEC-052 through DEC-058 — design commitments for planning
- DEC-047 — amendment for the receipt projection, in PHASE-01
- RV-038 F-2 — demonstrate the injected clock across both command evaluations

## Design triage

David agreed to the seven proposed answers with the refinements below.
He assumes his existing stores use neither rec_created nor rec_updated at
entity roots. We have not checked. A legacy field there, including one
replayed from a committed journal, would be interpreted as metadata and
could be hidden or overwritten. Document this for other stores.

1. Keep both fields on entity roots for query reuse. Keep format 3 and
   permissive loading. Amend ADR-001. Update store-format.md with the change
   (STD-001) and explain why recovery accepts every prior batch (STD-002).
2. Refuse explicit writes, drops, append and replace targeting either field
   with exit 2. Ordinary embedded objects retain their keys. Receptacle
   maintains times on writes. File edits and older writers can change them.
3. Show only on explicit selection or field read. Preserve DEC-019 and omit
   both from `previous` for replay. Amend DEC-047.
4. Sample UTC once per command outside the pure core, inject whole seconds
   as YYYY-MM-DDTHH:MM:SSZ. Break ties by identity. Revise the slice criterion
   to allow identical timestamps on successive changes. Use portable clock
   fixtures (STD-003).
5. Record clock rollback as observed.
6. Set both on creation, only rec_updated on actual changes. Legacy entities
   start with neither. Preserve any creation time. No-op writes stamp nothing.
7. Add $gt, $gte, $lt and $lte for like-type numbers or strings. Missing and
   mismatched values fail. Keep DEC-027. Specify contradiction checks during
   drafting. The short form `--since` accepts a real UTC date at midnight or full UTC
   timestamp, inclusive on rec_updated. Boundary repeats are possible.

The collision assumption settles the additional compatibility concern within
inq-1 and inq-6. The remaining work is to specify and verify these choices.

## After the third RV-038 pass

Opus verified all eight findings. The remaining clock question requires
running code. During writer integration, demonstrate one reading across
both evaluations and exit 1 for a bad clock versus exit 2 for a bad cutoff.
When adding Error::Clock, update the comment above Error in src/error.rs
to distinguish three variants from the two exit classes. A further prose
pass would not establish the runtime behaviour.

## Planning, 2026-12-30

Four Anthropic subagents checked the design's premises, mapped which tests each
change breaks, and reviewed the draft plan for coverage and feasibility. No
design premise failed. plan.md lists the loose points and the reading chosen.

Evidence from a throwaway patch in a scratch copy, run by a subagent: with times
hidden and stamped, 17 tests failed, all comparing whole stored entities (11 in
src/declare.rs, 4 in tests/roundtrip.rs, 2 in tests/concurrency.rs).

Evidence from probes of `time` 0.3.47 on the pinned toolchain: its conversion from
`SystemTime` panics at year 10000, checked arithmetic does not, and its year
parser accepts a sign. Building a year-10000 `SystemTime` was not run on macOS.

The user approved the ADR-001 amendment; REV-004 landed it. That half of
PHASE-01/EX-1 is met.

## Implementation run

User rulings, 2026-12-30:

- Execution runs under `/super-orchestrator` with **Anthropic subagents as the
  workers**. This replaces that skill's default of quotient pi workers at every
  tier, including the `sub-orchestrator` agent, whose own file defaults to pi.
- ADR-001 is amended as approved (REV-004). DEC-055, accepted by the user, directs
  the DEC-047 amendment, so making it in PHASE-01 needs no further approval.
- The `time` crate is an accepted new runtime dependency: the locked design names
  it. Any other new dependency is the user's decision.

Facts checked at the slice base:

- Slice base for PHASE-01/EN-2: `ffd926e`. `just check` exits 0 there, on the host,
  in both feature configurations. Host gate command: `just check`.
- `receptacle` on PATH is the published 0.5.0 from crates.io, at
  `~/.cargo/bin/receptacle`. PHASE-06/EX-1 needs it to write the fixture, so do not
  install over it. To try new behaviour use `target/debug/receptacle`.
- The tree was clean apart from this slice's planning files.

Seat preflight, 2026-12-30:

- `just check` exits 0 on the host at `b41e67a` (about 10 s warm). No quotient forms are needed.
- Background tasks are not disabled: spawns run in the background and wake the parent.
- No other writer was active and the tree was clean at the start.
- Standing exclusions: no push, no `doctrine install`, no install over the PATH `receptacle`.

## Autonomy log

One line per envelope decision: phase, what, why, tier (decided / deferred / escalated).
