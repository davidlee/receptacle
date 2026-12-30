# ISS-007: A field that holds a reference cannot be filtered by its target id, and the natural spelling answers empty

A relation is stored as `{"rec_id": …}` or an array of them. Comparing such a field
with an id compares an object with a string, so it matches nothing, at exit 0:

```
❯ receptacle r concerns=ide-040 --ids          # nemesis, 2026-11-21: empty
❯ receptacle q basis~d-reference-first --ids    # metanoia: empty; d-internal-value has that basis
```

The full specification has a spelling, but it depends on the stored shape:

| stored value | `$eq {"rec_id": X}` | `$contains {"rec_id": X}` |
| --- | --- | --- |
| one reference object | matches | nothing |
| array of references | nothing | matches |

Real stores mix the shapes. In metanoia `basis` is an array in 106 entities and an
object in 2; `bears-on` is an array in 139 and an object in 4. Either spelling alone
silently drops rows.

`--backlinks concerns` from the target does answer the question, and since ISS-006 it
combines with a filter. It answers for one target at a time, returns the target as well
as what refers to it, and cannot be negated.

## Cure

One predicate operator meaning "this field holds a reference to X", true for both
shapes, with a short-form spelling. A list of ids should be accepted, as `$in` does.

Negated, it also gives "does not refer to X". It does not cover "nothing refers to
this entity", which is a question about incoming edges (IDE-009, IMP-012).

## Decide first (settled 2026-12-30, see Built)

- The short-form spelling. Making `field=ID` match references would change what `=`
  means according to the stored value, the ambiguity `~` already has (IMP-012).
- Whether a reference nested below the top of the field counts. Traversal says yes:
  a nested reference is labelled by its top-level field.

IMP-016 is done, so a sixth operator joins one list.

## Built (2026-12-30)

Without a slice. David agreed the operator, the short form, nested references and the
waiver.

- **`$refers`** takes an id or an array of ids, and holds of a field that refers to any
  of them: one reference, an array, or one nested deeper. It reads references through
  `entity::references`, which `scan_refs` now uses too, so a filter and a traversal agree
  on what refers. The target need not be stored.
- **Short form: `--refers field=id[,id]`**, a flag like `--has`. `=` keeps comparing
  values. `field:id` would make ids containing `:` unusable as bare roots and would
  collide with the step spellings an IDE-009 pipeline might want.
- **One `--refers` per line**, as with every other flag. Two fields need `-j`.
- **Contradictions**: an empty list, or an `$eq` or `$in` beside it that refers to none
  of the ids, is refused as the other operators' are.
- **Still silent**: `concerns=ide-040` answers empty at exit 0. The guide and README now
  say so and name `--refers`.

`tests/refers.rs` holds the behaviour and `tests/dsl.rs` the short form.
