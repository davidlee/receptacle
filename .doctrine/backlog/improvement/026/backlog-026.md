# IMP-026: Entities carry no created/updated time (split from IMP-003)

Split from IMP-003 (cluster 2) so it can be ranked by itself. An entity stores only
declared fields, so nothing in receptacle can answer "what changed since last session" or
"newest first".

## Evidence

- First-use store: `finding-receptacle-09` (see IMP-003).
- Agents write dates by hand: 25 of 205 metanoia entities and 22 of 84 orrery entities
  contain a full date; 42 metanoia bodies say "session N".
- metanoia's handover lists "David's newest directions" as five hand-picked ids,
  because the store cannot be asked for them.

Version control gives history per commit when the store is committed, but filenames
are hashes (IMP-003 cluster 3), so mapping a commit to entities takes a lookup.

## Decide first

- Where the times live. As ordinary fields they collide with callers' own `created`
  and `date` fields; metadata beside the entity needs its own way to `select` and
  `order`.
- Whether an `unchanged` declaration moves `updated` (recommended: no).
- What existing entities report: absent, never invented.
- Whether time alone is enough, or authorship is wanted too. metanoia puts
  `claimed-by` on 194 of 205 entities by hand, but that names whose claim it is,
  not who wrote the record.

## Cost

This changes the store format. STD-001 (review `docs/store-format.md`) and STD-002 (a
stricter stored-validity rule needs a version bump) both apply, and DEC-022 offers no
migration: a bump makes existing stores unreadable. Prefer a design old stores satisfy
without a bump. If one is unavoidable, batch it with other format changes.
