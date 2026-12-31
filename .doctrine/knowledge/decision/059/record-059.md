# `$some` asks about neighbours

Agreed by David on 2026-12-31 ("y", "agreed"), with a build that needs no slice. IMP-028
holds the design; RFC-002 holds the theme and the order.

Accepted cost: `{"$not":{"$some":{"backlinks":["anwsers"]}}}` is true of every entity, so a
typo or the wrong direction returns everything at exit 0. The guide has to say so, and to
advise running the clause without `$not` first.
