# Implementation Plan SL-013: Entities record when they were created and last updated

Prose companion to `plan.toml`. The phase list, criteria and verification live
in the TOML.
<!-- Reference forms: `lib:reference/glossary.md` § reference forms. -->

## Overview

```
PHASE-01  reserve + hide names ───────────────────────┐
PHASE-02  range operators ────┐                       │
PHASE-03  UTC value ──────────┼─► PHASE-04  --since ──┼─► PHASE-05  stamp ─► PHASE-06  evidence ─► PHASE-07  guide
                 └────────────┼───────────────────────┘
```

## Sequencing & Rationale

**Hide before stamping.** A stamp changes every default reply and receipt that
prints a whole entity, about twenty existing tests by reading.
With hiding and refusal in place first, those tests stay unedited and act as the
control for PHASE-05. Nothing in the tree uses either name today, so PHASE-01
disturbs nothing. A throwaway patch that hid and stamped broke 17 tests, all of
which compare whole stored entities; every default-output test stayed green. Until PHASE-05 the names are reserved but unwritten; that
window closes inside the slice.

**Query before writing.** Range operators need only the predicate module.
`--since` needs a range operator and the calendar. Neither needs a stamped store:
hand-built stores with literal times give exact expectations that a real clock
cannot. It also means the one routed design-review finding, RV-038 `F-2`
(demonstrate one clock reading across both evaluations of a first write), has its
exit-2 control, a bad cutoff, when the writer lands.

**PHASE-05 is the risk.** It changes the command trait, the entry point and the
core calling convention. The trait's error type changes first, in its own commit
under unedited assertions, so a behaviour change cannot hide in it. Stamping and
its document land together (STD-001).

**PHASE-06 is evidence only.** Upgrade, crash and lock tests use different
harnesses from PHASE-05's in-process tests and should need no production change.
Crash evidence goes through the real writer: the suite's own commands implement
the store trait directly and bypass the clock, so they would prove nothing.

**PHASE-07 is last because its examples run.** They run against literal times. A
batch declared through the binary shares one second, so a filter or sort that did
nothing would still pass there.

## How this plan reads the design

The design was checked against the tree before planning. No premise fails. These
points were loose, and the plan fixes a reading for each:

- **TSV default.** The design says TSV keeps its id default. The code prints id
  and `title`. The plan keeps the code's behaviour.
- **Repeated `--since`.** The design reuses the filter's repeat diagnostic. The
  argument parser refuses a repeated single-value flag before the filter sees it.
  Either way the exit is 2, before store access.
- **Operator order beside `$in`.** That step follows key order today, so the
  design's fixed order needs code.
- **Other whole-entity tests.** The design names tests/roundtrip.rs. Two tests in
  tests/concurrency.rs also compare entities a subprocess stamped.
- **"0.5.0 fixture".** None exists in the tree. PHASE-06 creates one with the
  published 0.5.0 binary and records the commands.
- **`time` features.** Formatting and parsing are enabled as the design says. A
  probe showed that neither is strictly needed, and that parsing alone accepts
  signed years, so width checks come first.

## Risks

- **A panic where the design wants exit 1.** The `time` crate's own conversion
  from `SystemTime` panics out of range. PHASE-03 requires checked arithmetic.
- **Compiler silence.** The contradiction check does not match exhaustively, so
  an omitted bound compiles. PHASE-02 asks for a mutation probe per property.
- **Hidden values hide test failures.** The shared test helpers `field` and
  `assert_refused` read through a default `get` and cannot see the times. Tests
  about times read the file or name the field. Seeding goes through the on-disk
  helper PHASE-01 adds, because the CLI refuses the names.
- **User approval in PHASE-01.** Amending ADR-001 needs the user's approval of a
  revision. An unattended run stops there unless it is given beforehand.
