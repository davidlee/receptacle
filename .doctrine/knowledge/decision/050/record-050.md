# DEC-050: replace changes part of one stored text field, each old text occurring exactly once

Agreed by David on 2026-12-30 ("yes"), on the shape set out in the choice, together with
building IMP-027 without a slice.

Settled while building, not put to David:

- Overlapping occurrences count: `aa` occurs twice in `aaa`, so it is refused.
- Members other than `old` and `new` are refused, and so is leaving out `new`.
- Replacing a text with itself is accepted and reports `unchanged`.
