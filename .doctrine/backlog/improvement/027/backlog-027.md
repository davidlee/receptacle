# IMP-027: Replace part of a text field: changing one sentence of a body means resending the whole body

`append` (IMP-023, DEC-048) covers adding to a field. Changing a sentence still means
reading the body, editing it in another language and declaring all of it back.

## Evidence

Local Claude, Codex and pi transcripts on 2026-12-30, matched more loosely than RFC-001's
usage sample and classified by hand, so the counts are rough. 27 commands edited a stored
body: 11 replaced part of it, 8 only appended, 8 did both. So 19 of 27 involve a
replacement, more than involve an append.

The usual form is `body.replace(old, new)`. Several scripts first assert that the old text
is present; others do not, and those change nothing silently when it is absent.

## Decide first

- What happens when the old text matches zero times, or several (refuse both is the
  conventional answer).
- How two texts are supplied without shell quoting trouble.
- Whether it is a verb of its own or shares one with `append`.
- Whether an empty replacement, which deletes text, is allowed.
- Whether several replacements in one call are needed; many of the scripts made more than one.

## Resolved, 2026-12-30

Built as `receptacle replace` without a slice, on the shape David agreed in DEC-050, which
answers the *Decide first* list.

`src/replace.rs` turns the replacements into an ordinary declaration, as `src/append.rs`
does; the two share `Decl::set` and `declare::stored_entity`. Tests: `tests/replace.rs`.
