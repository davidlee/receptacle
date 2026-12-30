# ISS-007: A field that holds a reference cannot be filtered by its target id, and the natural spelling answers empty

A relation is stored as `{"smut_id": …}` or an array of them. Comparing such a field
with an id compares an object with a string, so it matches nothing, at exit 0:

```
❯ smut r concerns=ide-040 --ids          # nemesis, 2026-11-21: empty
❯ smut q basis~d-reference-first --ids    # metanoia: empty; d-internal-value has that basis
```

The full specification has a spelling, but it depends on the stored shape:

| stored value | `$eq {"smut_id": X}` | `$contains {"smut_id": X}` |
| --- | --- | --- |
| one reference object | matches | nothing |
| array of references | nothing | matches |

Real stores mix the shapes. In metanoia `basis` is an array in 106 entities and an
object in 2; `bears-on` is an array in 139 and an object in 4. Either spelling alone
silently drops rows.

`--backlinks concerns` from the target does answer the question, but it cannot be
combined with a filter (ISS-006).

## Cure

One predicate operator meaning "this field holds a reference to X", true for both
shapes, with a short-form spelling. A list of ids should be accepted, as `$in` does.

Negated, it also gives "does not refer to X". It does not cover "nothing refers to
this entity", which is a question about incoming edges (IDE-009, IMP-012).

## Decide first

- The short-form spelling. Making `field=ID` match references would change what `=`
  means according to the stored value, the ambiguity `~` already has (IMP-012).
- Whether a reference nested below the top of the field counts. Traversal says yes:
  a nested reference is labelled by its top-level field.

Needs IMP-016 first: a sixth operator is otherwise a three-site change.
