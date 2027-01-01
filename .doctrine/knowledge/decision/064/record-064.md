# Search: the reply, the short form, the pipeline, and the brief

Proposed by Claude and accepted by David on 2027-01-01 ("yes"), during SL-015's design.
DEC-063 holds the shape David set first; this record holds what followed from it.

## The key

`search` takes one nonempty string. It is split into words by the tokenizer that reads
the store, so `c-merge` is the words `c` and `merge`. A value that is not a string, or
that holds no word, is refused at exit 2 before the store is read.

## The reply of `find`

```json
{"hits":[{"entity":{"rec_id":"d-merge-scope","type":"direction","title":"…"},
          "snippet":"…scope multiple writers to one corpus before any merge…"}],
 "missing":[],"truncated":false,"truncation_reasons":[]}
```

- `entity` is the object `query` returns, built by the same projection. `select` defaults
  to `type` and `title`.
- The snippet sits beside the entity, so it cannot collide with a stored field.
- There is no `dangling` and no `traversal`. A caller who wants a walk's provenance uses
  `query` with `search`.
- The default limit is 10, where `query` has 100.

## `find` and `f`

`find [JSON]` takes a specification, which must hold `search`. `f` takes words: a bare
word is a search word, `field=value` is a filter, the flags are `q`'s, and a root is given
only as `--from=ID`. `q` and `r` gain `--search "words"`. All compile to the one
specification (DEC-038).

## The pipeline

One step in the selection, after `keep` and before `order`: drop what does not match;
then, if no `order` was given, sort by score descending and `rec_id` ascending. The
statistics are taken over the whole store, so a score does not move when a filter is
added. A word's document count is the number of entities holding any token it matches. A
repeated query word counts once.

## The score

BM25 with k1 = 1.2 and b = 0.75, fixed. Before two scores are compared, each is rounded to
a whole number of millionths; equal numbers order by `rec_id`.

## The snippet

Taken from the entity's string value that holds the most matches, the first in stored
order on a tie: 80 characters each side of the first match, cut on character boundaries,
with an ellipsis where text was cut. A match is found by the search's own rule. The
snippet is empty when the only match is in `rec_id`.

## The brief

The brief excludes "a general query language" and says of deferred features: "Add only
when concrete use demonstrates the need." Search is one key and one verb that read the
whole store. The sample of 2027-01-01 (RFC-002) is the concrete use: agents listed the
whole store eight times and cut 25 replies by bytes, and metanoia's own trial records them
grepping the files.

## Accepted costs

- A second reply shape beside the query envelope.
- `f` reads a bare word as a search word, where `q` and `r` read it as a root id.
- `ln` may differ in its last bit between platforms. After rounding, a different order
  needs a score within about 1e-16 of a rounding boundary. A hand-written `ln` would be
  exact and was not chosen.

## Made precise by SL-015's design, 2027-01-01

A review of the draft asked what two phrases above mean. The design answers; neither
answer changes the decision.

- **"A repeated query word counts once."** Query words with the same stem are one term.
  `agree agreed` scores as `agree` does, in either order, and still finds `agreement`.
  Words with different stems are separate terms, and one token may count for each.
- **"The first in stored order."** The order is by field name, as the store's JSON map
  iterates, with an array's items in their own order. It is not the order the caller wrote
  the fields in, which the store does not keep.
