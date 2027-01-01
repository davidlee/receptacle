# IMP-037: Guide gaps: removing a reference, and a reply example beside each operation

Source: the 2027-01-01 critical review of receptacle 0.7.0's agent help (see
ISS-012). This item is part of its sixth priority.

Size: one agent session. Guide text and example tests.

## 1. How to remove a reference

Adding a reference has a command (`append --refs`). Removing one has no
recipe. The guide should say:

- `DROP` removes the whole field.
- To remove one reference from an array, declare the array that should
  remain.
- Deleting the target leaves the reference dangling; it does not remove it.
- Read-then-redeclare can lose an update made between the two calls.

Show one executable recipe. State the lost-update limit plainly: it is a limit
of the mutation interface, and a reader should know it exists.

If the session concludes a removal verb is warranted, file that as its own
backlog item; do not build it here.

## 2. A reply example beside each operation

The reply shapes are documented but scattered:

- `get`'s JSON reply is described under "Traversal".
- `delete`'s reply appears to be absent from the guide (reviewer's claim;
  check with `receptacle learn | grep deleted`):

  ```json
  {"deleted":["x"],"missing":["y"]}
  ```

Put a short reply example beside each operation, first for `query`, `find`
and `declare`, then `get` and `delete`. Each printed reply is asserted by a
test against the fixture graph.

Neighbour: IMP-009 (the query envelope's six flat members are learned from
prose). This item documents the envelope as it is; it does not change it.

## Sequencing

After IMP-035, so the recipe and replies use the one example graph. After
IMP-036 if the sections these land in are being split.

## Note from the IMP-033 and IMP-034 review (2027-01-01)

`receptacle learn delete` prints "Opaque ids", which has one sentence about delete and not
its reply. `delete --help` shows the reply and ends by naming that section, so
the pointer leads to less than the help says. Adding delete's reply to the guide
fixes it; if delete gets a section of its own, move its name in `TOPICS`
(`src/learn.rs`).

## Outcome (2027-01-01)

Built without a slice, in one session.

**Removing a reference.** References now holds a recipe that runs on the
tutorial's graph: read the list, declare what should remain, `DROP` for the
whole field. It ends with the graph as the tutorial left it. It says that a
reference added between the read and the declare is lost without an error, and
how to recover: the receipt's `previous` shows the list as it stood just before
the write, so a reference the caller had not seen can be put back with
`append --refs`.

No removal verb was filed. The loss can be detected and repaired from the
receipt, unless `--compact` was used; a verb would prevent it. Reconsider if
callers hit it.

**Replies.** The sections for `declare`, `delete`, `get`, `query` and `find` each
show a whole reply. The reviewer was right that `delete`'s was absent.
`delete` has its own section, Deleting, so `learn delete` no longer prints
Opaque ids. `append` and `replace` answer with `declare`'s receipt, which Batch
responses already says.

**Tests.** `tests/readme_example.rs` runs Declaring (but for `mint`, whose ids are
random), References, Deleting and Querying after the tutorial, with the three
sections it ran already, and compares each result. Another test requires a whole
reply in each of the five sections.

**Word count of `learn all`:** 7,012 before, 7,286 after.
