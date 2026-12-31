# A census reports a store's vocabulary

Agreed by David on 2026-12-31 ("yes"), with a build that needs no slice. IDE-003 holds the
design; RFC-002 holds the theme and the order.

David proposed treating one-word values as a field's common values. Measured on the
interview fixture and two stores in use, metanoia (210 entities) and vigil (3), that found
the real vocabularies and also file paths, a hash and one-word titles. Requiring two uses
of each value on average removed all of those:

| field | different values / uses | listed |
| --- | --- | --- |
| metanoia `status` | 14 / 127 | yes |
| metanoia `epistemic` | 5 / 199 | yes |
| metanoia `report` (paths) | 22 / 23 | no |
| metanoia `ref` (paths) | 16 / 16 | no |
| metanoia `title` | 5 / 5 | no |
| fixture `status` | 7 / 28 | yes |
| fixture `severity` | 10 / 14 | no |

Accepted cost: a small or varied vocabulary is not listed, as `severity` above and vigil's
`status` (2 / 3). Its field name still is.
