# DEC-049: Compact reads: -f tsv lists one entity per line, and get --field prints one value alone

Agreed by David on 2026-12-30 ("yes"), on the shape set out in the choice, together with
building IMP-025 before IMP-027 and building both without a slice.

Settled while building, not put to David:

- An empty array prints as `[]`, not as an empty cell.
- `rec_id` named in `--select` is not repeated: it is always the first column.
- The refusal for an unknown entity is now worded for every single-entity command,
  `append` included.
