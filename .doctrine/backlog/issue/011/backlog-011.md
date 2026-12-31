# ISS-011: declare with DROP on a new entity loses the field and reports created

Split from IMP-003, cluster 1. Reproduced on 0.6.0: `declare
{"rec_id":"a","x":"DROP","y":1}` on a new entity reported `created: 1`, exit 0, and stored
no `x`.

`"DROP"` as a top-level field value removes that field (DEC-002). Only the case above was a
defect:

| the store holds | `DROP` does |
| --- | --- |
| the entity, with the field | removes it; `previous` carries the old value |
| the entity, without the field | nothing, so a removal can be repeated safely |
| no such entity | **was:** created the entity without the field. **now:** refused, exit 2 |

The literal string stays unstorable at the top level, as documented.

**Cost, accepted by the operator 2026-12-31:** a declaration that may create or update its
entity can no longer carry a `DROP`. The implementation brief and DEC-002 allowed that on
purpose; both are amended.
