---
summary: general structure and relations
---
# Conventions: general hygiene

Structure is what makes a store queryable later. These are the habits worth
forming before there is much to query. They are advice, not a schema: receptacle
prints them and never checks them.

1. Give every entity `type` and `title`. The discriminator is what makes `where`
   usable later, and a title is what makes a rendered result readable.
2. Give anything with a lifecycle a `status`, and record the values in use
   somewhere the store can show you.
3. Usually, store a relation in one direction. Choose it by the question
   you ask most often. Use `backlinks` for the inverse.
4. Model containment explicitly. Use `part-of` on the parts to name their
   container. When order matters, also list the parts on the container.
   A walk with `follow` visits them in list order, while `backlinks` answers
   in `rec_id` order. Keep both directions in sync when moving a part.
5. Keep the label vocabulary to a handful, define each in one line, and normalise
   when adding one.
6. State whose claim a claim is.
7. Distinguish a withdrawn record from a replaced one. `retracted` means the
   content is withdrawn and kept as a record of its own error; `superseded` means
   something newer replaced it, and `supersedes` is the edge that makes it so. A
   store that says `superseded` retired something "with its retraction intact"
   has collapsed the two, and a `where` on either status then lies — the store
   this release is built from does exactly that, and its own `vocab` is the
   evidence that it was needed.
8. Render in bounded chunks. Render is a human channel; tool output is not.

When a link needs its own entity

  Use a plain reference when the field name says enough. For detail that
  belongs only to the owner, put the reference and the detail together in
  an embedded object. You read that object with its owner, and `$elemMatch`
  finds owners by the fields inside it.

  Give the link its own entity when you need to refer to it, sort it or amend
  it independently, or to start from its target and filter by the link's own
  fields. For example, a claim can list citations in `evidence`.
  Each citation records `confidence` and points to a paper via `cited-source`.
  A walk applies every selected label at every hop. Using `cited-source`
  avoids following an unrelated `source` on the claim itself.
  Give each citation its own `rec_id` if confidence varies by claim. Editing
  a shared citation affects every claim using it. Deleting a claim leaves
  its citations in the store. Check `backlinks` before removing them.

Seeding a set

  `receptacle conventions hygiene --format json` prints this set as one entity
  declaration, and piping it into `receptacle declare` stores it under the fixed id
  `conventions-hygiene`, so running the pipe again updates that entity instead of
  adding another. Re-installing replaces every field the seed supplies — `body`
  included — and leaves the fields you added alone. The seeded body is therefore
  advice, not a record: keep an amendment by editing under a different id or by
  keeping it outside the seeded fields, or expect the next install to replace it.
  The replacement is reported rather than warned about: the reply to that
  `declare` carries the entity as it stood before the batch, `body` included,
  in `previous`, and `--compact` drops that list.

The recipe for filtering what a walk reached lives in `receptacle learn filtering`,
together with the completeness guard for carrying ids from one call to the next.
This set states principles and does not repeat the recipe.

`epistemic-records`, a domain-specific second set, is deferred rather than
shipped: its open questions are content decisions for one narrow domain, not
mechanism for this release. Until it exists, naming it is refused by name.
