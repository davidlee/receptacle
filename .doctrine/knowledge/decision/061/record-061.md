# DEC-061: `receptacle mint` hands out ids and stores nothing

Agreed by David on 2026-12-31 ("yeah"), with a build that needs no slice. ISS-003 holds
the design. The direction, and the accepted risk of a taken id, date from 2026-11-01.

There is no evidence yet of how often callers want this. The need is David's observation,
and a caller who chooses ids can already write a graph in one call.

The largest count is 1000, and more is refused with exit 2. David chose it on 2026-12-31,
when the command was built.
