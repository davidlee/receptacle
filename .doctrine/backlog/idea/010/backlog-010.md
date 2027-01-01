# IDE-010: Document order: rendering a set of entities in an order their author chose

Raised by David on 2027-01-01, during the design of SL-015 (search).

## The wish

`receptacle r` should be able to print a real document, with its sections in a sensible
order. David's sketch: an optional reserved key, `rec_position`, used as the default order,
with a flag to ask for it where another order (such as search's ranking) is the default.

## What works today

A walk keeps the order of a list of references. Checked on 0.6.5:

```console
$ receptacle q doc --follow sections --ids     # doc.sections = [s-zebra, s-apple, s-mango]
["doc","s-zebra","s-apple","s-mango"]
$ receptacle q doc --backlinks part-of --ids   # each section points at doc
["doc","s-apple","s-mango","s-zebra"]
```

So a parent that lists its parts renders them in that order now. A child that points at
its parent, which is how metanoia is written (`part-of`), comes out by id.

Any field can also be named in `order`, so `--order position` works with an ordinary field.

## Why not `rec_position` yet (Claude's view, not a decision)

- **Position belongs to a place in a document, not to an entity.** An entity in two
  documents needs two positions. A list on the parent gives that; one number on the child
  does not.
- **A reserved key is a format change.** It brings STD-001's review, and STD-002 if a
  stored value can be invalid. `rec_position` is ordinary caller data today, so reserving it
  can change what an existing store means (ADR-001 is the precedent).
- **A default order changes existing queries**, which DEC-019 forbids unless no current
  store is affected.

## Cheaper steps first

1. Say in `learn` and in the conventions that a walk keeps list order, and that a document
   should list its parts. **Done 2027-01-01** (uncommitted at the time of writing): `learn`'s
   Traversal section, item 4 of the `hygiene` conventions, and an executed transcript in
   `docs/cli.md` § "The order a walk answers in". The advice sits in item 4 because
   `tests/conventions.rs` pins the set at eight items.
2. `append --refs` already extends such a list. Inserting at a place, or moving an item,
   has no verb: the whole list is declared again. That may be the real gap.

## Found while documenting (2027-01-01)

A walk is breadth-first, so list order holds within one level only. At `--depth 2` every
section comes before every subsection: `r doc --follow sections --depth 2` is not an
outline. A nested document is read in order one container at a time. Rendering a nested
document in document order in one call would need a depth-first walk, which is a second
gap beside the insert/move verb.

## Revisit when

A store needs order and cannot keep a list on the parent: for example many writers adding
children at once, or an order that must hold across every query and not only a walk.
