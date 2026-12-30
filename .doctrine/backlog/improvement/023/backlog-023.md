# IMP-023: Append to a field: extending a body or a reference list means resending the whole value

`declare` replaces a field wholesale. Adding a paragraph to a body, or one reference
to a list, means reading the value, editing it in another language, and sending all
of it back.

## Evidence

Counts come from the 2026-12-30 usage sample: 397 shell commands that call receptacle, across five projects. RFC-001 § *Usage sample* gives the method and limits.

- 19 commands fetch a body, edit it in Python, `jq` or `sed`, and declare it again.
  10 of them touch a `handover` entity, the running log a session leaves for the next.
- The usual shape is
  `receptacle get X | python3 -c '… o["body"]+add …' | receptacle declare -c -`.
- For lists, the first-use store records the failure: a caller meaning to add a
  reference replaced the list, three times in one session (IMP-003, `finding-receptacle-20`).
  The reply says only `updated`. With `--compact`, which most callers use, the old
  value is not shown either.

Inference, not observed: two agents doing this to one entity can lose an update. The
lock covers each command, not the read-edit-write between them, and metanoia's
handover records two sessions working in one checkout.

## Shape

A verb, for example `receptacle append ID FIELD`, taking text on stdin for a string and
references for a list, in one locked write. That keeps new operators out of stored
values, which is what `finding-receptacle-08` argued against.

## Decide first

- Separator for text: none, newline, or blank line.
- List semantics: whether adding a reference already present is a no-op (recommended).
- Whether a single reference object is promoted to an array when a second is added.
- Whether removing one list element belongs here. There is no evidence for it yet.
- Whether replacing part of a body belongs here. Several of the 19 used `.replace(…)`
  rather than appending; count them before widening the scope.

IMP-003 keeps the other half of its silent-loss cluster, the unstorable `"DROP"`.

## Resolved, 2026-12-30

Built as `receptacle append` without a slice, on the shape David agreed in DEC-048, which answers
the *Decide first* list. Counting the replacements showed they outnumber appends (19 of 27
commands include one), so they are IMP-027.

`src/append.rs` turns an append into an ordinary declaration of the new value, so
`declare::apply` stays the only write path. Tests: `tests/append.rs`.
