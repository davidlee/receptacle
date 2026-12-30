# REV REV-004 — Reserve rec_created and rec_updated at entity roots (SL-013)

Revision — a pending revise-intent against authored governance/spec
truth. The structured `[[change]]` payload lives in the sister `revision-NNN.toml`;
this prose companion carries the rationale and the free-text before/after excerpts
for prose-body section edits.

## Rationale

SL-013 stores two times on each entity. DEC-052 keeps them as root fields, which
extends the reservation ADR-001 limits to `rec_id`. The ADR must say so before the
code relies on it. DEC-054 forbids caller writes to the two names.

Unchanged: `rec_id` as the only identity key, format version 3, and bare `id` as
ordinary data.

DEC-047 also needs an amendment. It is a decision record, so no revision can carry
it; SL-013 PHASE-01 amends it with `doctrine knowledge edit`, as DEC-055 directs.

## Change to ADR-001

A paragraph is added to the end of § Decision, a boundary to § The boundaries this
leaves, and a line to § Status. The paragraph is the text the user approved:

> `rec_created` and `rec_updated` are also reserved, at the root of an entity only.
> Receptacle maintains them and callers cannot write them. `rec_id` remains the only
> key that identifies an entity or a reference. Inside ordinary embedded objects,
> both names stay the caller's data.

## Approval

David approved this text on 2026-12-30 ("yes, do the ADR"), in reply to a message
that quoted it in full and asked for approval to amend ADR-001.
