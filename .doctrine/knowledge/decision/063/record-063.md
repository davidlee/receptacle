# Search: its shape, as David set it

Set by David on 2027-01-01 in conversation, during SL-015's design. Each row is his answer
to a question Claude put with a recommendation.

| question | answer | his words |
| --- | --- | --- |
| Where does the snippet live, and how is search spelled? | A verb `find`, short form `f`, with a reply of its own. It compiles to a `search` key that `query`, `q` and `r` also accept, their replies unchanged. | "yeah - f for short to match q & r?" |
| Every word or any word? | Any word. | "y" |
| Whole token or part? | A token matches a query word when their stems are equal, or when the token begins with the word (three characters or more). One behaviour, no switch. | "yes", after the stemming measurement |
| Beside a walk? | Search filters and ranks what the walk reached, as `keep` does. | "y" |
| Beside `order`? | `order` replaces the ranking. | "yeah" |
| Field weight, printed score? | Neither at first. | "at first. this seems like one to return to" |
| An entity's text? | Every string at any depth and its own `rec_id`; not the ids it refers to, not the timestamps. | "y" |
| A stemmer crate? | `rust-stemmers`, if it checks out. | "yes" |

## Why

- **A reply of its own.** DEC-007 keeps a reply object to stored fields, and DEC-012
  rejected a derived member inside one. A side map keyed by id was the alternative; IMP-009
  records agents misreading the one that exists.
- **Any word, ranked.** On metanoia, requiring every word returned 0 to 8 entities for
  seven phrases; any word, ranked, put the expected entity first in six.
- **Stem or prefix.** Prefix alone fails when the query is the inflected form: `agents`
  matched 31 entities where `agent` matched 66. Stemming gives 66 for both. Stemming alone
  misses abbreviations: `vocab` matched 5, and 36 by prefix.
- **No switch.** A caller cannot know in advance whether its word inflects in the store,
  and `field~text` already tests a literal.

The measurements are in SL-015's notes and research folder.

## The crate, checked 2027-01-01

`rust-stemmers`: MIT or BSD-3-Clause, one owner and publisher since 2019, 51 million
downloads. 1.2.0 (2019) depends on `serde` and `serde_derive`, which receptacle has.
1.3.0 and 2.0.0 were published on 2026-12-25, a week before this check, and make `serde`
optional. SL-015 takes 1.2.0; a later version is a separate change, read before it is
taken.

## Accepted costs

- English only. A store in another language gets prefix matching and some wrong stems.
- False merges: `identity` also matches `identical`. Ranking lowers them; nothing removes
  them.
- A seventh dependency.
- To revisit: field weight and a printed score (David).
