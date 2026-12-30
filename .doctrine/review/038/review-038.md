# Review RV-038 — design of SL-013

Adversarial-review ledger. Structured findings live in the sister
ledger toml; this prose companion carries the reviewer's framing.

## Brief

Subject: `design.md` of SL-013, read against DEC-052 to DEC-058, DEC-004, DEC-006, DEC-019,
DEC-027, DEC-046, DEC-047, ADR-001, STD-001 and STD-002, and against the source it names.

Lines of attack:

- Does each rule follow from an accepted decision, or extend one without saying so?
- Can the stated witnesses be written against the code's real seams?
- Can "what changed since T" omit a change without telling the caller?
- Does any query that works today change its answer?
- Is a rule enforced in more places than it needs?
