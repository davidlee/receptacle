# IMP-024: declare has no short receipt, so callers cut the reply and can lose 'missing'

`--compact` drops `previous` but still prints one entry per entity, then repeats every
id. Callers want to know how many were created or updated, and whether any reference
is missing.

## Evidence

Counts come from the 2026-12-30 usage sample: 397 shell commands that call receptacle, across five projects. RFC-001 § *Usage sample* gives the method and limits. 141 commands declare; 82 of them cut, reshape or discard the reply:

- 27 send it to `/dev/null`;
- 24 cut it with `head`, typically `head -c 200`;
- others count statuses and print `missing` with `jq` or Python.

The first two are a hazard. The reply's members are ordered `changes`, `ids`,
`missing`, so a cut reply loses `missing` first. That member is the only sign of a
mistyped reference.

## Shape

A flag that answers with counts by status and the full `missing` list, still as one
JSON object. `ids` is needed only when receptacle generated some, so list just those.

`declare` keeps its default reply and `--compact` keeps its bytes. DEC-027 forbids
success-path stderr, so the receipt goes on stdout.

A cheaper partial cure, moving `missing` ahead of `changes`, changes bytes that
existing callers may have pinned.

## Built (2026-12-30)

Without a slice, on a shape that replaces the one above: DEC-047 records it. The receipt
is the default reply rather than a flag, `previous` stays in it and is printed last, and
`--compact` omits `previous`. `ids` and `changes` are gone from both forms, so `--compact`
does not keep its old bytes.

The guide, README and brief teach the new reply. The next release carries a breaking
change.
