# DEC-048: append extends one stored field, text or references, in one locked write

Agreed by David on 2026-12-30 ("yes"), on the shape set out in the choice, together with
building IMP-023 without a slice and filing partial replacement separately (IMP-027).

Settled while building, not put to David:

- Text whose result would be exactly `"DROP"` is refused, because `declare` cannot store it
  (DEC-002).
- A reference nested inside a list element does not count as already listed.
- `--refs` adds to any array, whatever its other elements are.
