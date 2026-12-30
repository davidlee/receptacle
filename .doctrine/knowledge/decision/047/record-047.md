# DEC-047: declare answers with a receipt: counts, generated, missing, and previous last

Agreed by David on 2026-12-30 ("yes"), on the shape set out in the choice. David also said
there are no old scripts in their own usage that read `ids` or `changes`.

A `--full` flag for the removed per-entity status was considered and left out: the sample
notes on IMP-024 name no caller that needs it. It can be added later without breaking
anything, so reconsider it if one appears.

`changes[]` was also where DEC-027, IMP-008, IMP-010 and IMP-011 would put a future
authoring advisory. If one is revived it needs a new home in the receipt.


> **Amended 2026-12-30 (DEC-055, for SL-013).** `previous` omits the root fields
> `rec_created` and `rec_updated`; it held each updated entity in full before. Receptacle
> maintains both and refuses them from callers, so an entry printed with them could not
> be declared again. The same names inside an embedded object are kept.
