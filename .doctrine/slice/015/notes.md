# Notes SL-015: Search: find entities by the words they contain, ranked, with a snippet

Durable per-slice scratchpad — tracked in git. The place to lift anything from a
disposable phase sheet (`.doctrine/state/.../phase-NN.md`) that must survive
`rm -rf` before the slice close-out audit harvests it.

## Harvest
<!-- single-copy: updated in place each harvest; ids only, never restated content -->
fresh-as-of: <yyyy-mm-dd> · <PHASE-NN | stage> · <head-commit>

### Produced

### Learned

### Open

## Design surface triage, 2027-01-01

The questions are the design run's inquiry graph (`doctrine design show 15`), `inq-1` to
`inq-17`. This section says where each stands and why.

### Shaping decisions (David, 2027-01-01, in conversation)

| inquiry | decision |
| --- | --- |
| `inq-2` | A verb `find`, short form `f`, with its own reply of hits. It compiles to a `search` specification key, which `query`, `q` and `r` also accept with their replies unchanged. |
| `inq-3` | Any word matches. A query word matches a token it is a prefix of. |
| `inq-4` | Beside a walk, search filters and ranks what was reached, as `keep` does. |
| `inq-5` | An explicit `order` replaces the ranking. `rec_position` is IDE-010, not this slice. |
| `inq-6` | No field weight and no printed score at first. To be revisited. |
| `inq-7` | An entity's text is every string at any depth and its own `rec_id`; not the ids it refers to, not the timestamps. |

### Open questions (agent-proposed, for the design to settle)

`inq-8` the key's value and its refusals · `inq-9` the reply of `find` · `inq-10` how
`find` and `f` split, and how `f` tells a search word from a root id · `inq-11` where
ranking enters `select::run` · `inq-12` punctuation in a query word, minimum prefix length,
document count under prefix matching · `inq-13` how the snippet is chosen · `inq-14` a
platform-independent order, and the BM25 constants · `inq-15` the decision that search
fits the brief · `inq-16` the guide and the measurement against `rg` · `inq-17` what is
taken from doctrine.

### Constraining governance

research.md, Thread 1. The ones that shape the design most:

- DEC-007 and DEC-012: nothing derived goes inside an object in `objects`. This is why
  the snippet has a reply of its own (`inq-2`).
- DEC-019: `search` must be a key that is refused today, and existing replies keep their
  shape.
- DEC-006: a total order ending at `rec_id` ascending.
- DEC-034, DEC-038, DEC-039: the short form compiles to the specification and adds nothing.
- STD-003: the same order on macOS and Linux.
- The brief: a recorded decision that search fits it.

### Risks

- **Float scores across platforms.** `ln` may differ in the last bit. A near-tie could
  then order differently. (`inq-14`)
- **`f` is the third reader of one grammar.** A bare word is a root id in `q` and `r`. If
  it is a search word in `f`, the same token means two things. (`inq-10`)
- **A second reply shape.** `find` adds an envelope beside the query envelope; IMP-009
  already records agents confusing the members of one.
- **Sites that enumerate verbs, flags and keys.** About a dozen tests fail until the
  guide, the usage text and the tests agree (research.md, Thread 2).
- **The bar.** If search does not beat `rg -l` then `receptacle r` on metanoia, IMP-030
  says to document `rg` instead.

### Assumptions

- Tokenizing the whole store on each search is fast enough at the sizes receptacle is
  used at. Measured: 8 ms in Python for 217 entities and 30,484 tokens. Not measured: a
  store of tens of thousands of entities.
- Agents will reach for `find` once the guide shows it. The sample cannot show this.
- Prefix matching is enough for English inflection. Measured on 13 words in one store.
