<!-- doctrine:section sec-1 -->
## What a caller can ask

Search enters the query specification as one key and reaches the caller through two new
verbs and one new flag (DEC-063, DEC-064).

```console
$ receptacle f merge scope                      # words: the ten best hits
$ receptacle f erasure type=tension             # with a filter
$ receptacle f vocabulary --from=sec-concepts --backlinks part-of
$ receptacle find '{"search":"merge scope","limit":3}'
$ receptacle q --search "merge scope" --ids     # the query envelope, ranked
$ receptacle r --search erasure type=lesson     # Markdown, best first
```

### The key

`search` takes one string. `spec::parse` splits it into words with the tokenizer that
reads the store, so `c-merge` is the words `c` and `merge`, and case is folded. Words with
the same stem form one term (see "Terms"), so the order of the words and a repeated word
change nothing.

| value | result |
| --- | --- |
| a string with at least one word | accepted |
| not a string | refused, exit 2, by the existing invalid-value refusal: `search` wants "a string holding at least one word" |
| a string with no word (`""`, `"--"`) | the same refusal |

The refusal happens at parse, before any store is read (DEC-004). A word that no entity
holds is not refused: it matches nothing (DEC-027).

`search` is refused as an unknown key today, so no existing query changes meaning
(DEC-019).

### The verbs

| verb | takes | prints |
| --- | --- | --- |
| `find [JSON]` | a specification; `-` or no argument reads stdin, as `query` does | hits |
| `f TOKENS` | words, filters and flags | hits |

`find` refuses a specification without `search` (a new refusal: "find needs search").
`f` with no search word reaches the same refusal, because it compiles to the same
specification.

`find` applies two defaults to its specification before selecting: `limit` 10 where none
is given, and `select` of `type` and `title` where none is given. Everything else in the
specification means what it means to `query`.

### The short form

`f` reads one line with `q`'s grammar and one difference:

| token | in `q` and `r` | in `f` |
| --- | --- | --- |
| a bare word | a root id | a search word |
| `field=value`, `field~text`, … | a filter | a filter |
| `--from=ID` | a root | a root: the only way to give one |
| `--search "words"` | the search words | more search words, added to the bare ones |
| every other flag | as documented | the same |

The bare words of `f`, in order, joined by spaces, then the words of `--search`, become
the `search` string. `f -j JSON` is `find JSON`.

The compiler still emits a specification object and hands it to `spec::parse`
(DEC-038). `f` adds no meaning that `find` lacks (DEC-034); it refuses nothing of its own
(DEC-039). The grammar stays a bare `Vec<String>` with flags (DEC-037).

The cost is that one token means two things across verbs. The guide states it where
`f` is introduced.

<!-- doctrine:section sec-2 -->
## What matches, and how it is ranked

### An entity's text

The text of an entity is its own `rec_id` and its **strings**. One traversal yields the
strings. The score and the snippet both read its result, so a string that is not scored is
never shown.

The traversal visits the entity's values in **reading order**: an object's members by
field name, in the byte order `serde_json`'s map already iterates in; an array's items in
their own order; depth first. It yields every string value at any depth, except:

- **at the root only**, the values of `rec_id`, `rec_created` and `rec_updated`. The two
  times are reserved at the root and nowhere else (`entity::is_reserved_time`,
  `docs/store-format.md`). In an embedded object they are the caller's data, and text.
- a reference (an object holding `rec_id`, below the root), which is skipped whole: the
  id it names is not text. `entity::reference_id` recognises it, as it does for
  `entity::scan_refs`, so the two cannot disagree.

Field names, numbers, booleans and null are not strings.

| entity | its text |
| --- | --- |
| `{"rec_id":"x","rec_updated":"2027-01-01T00:00:00Z","source":{"rec_updated":"orchid"},"cites":{"rec_id":"y"}}` | `x` and `orchid` |

`orchid` finds this entity, with the snippet `orchid`. `2027` and `y` do not find it.

### Tokens

A token is a maximal run of alphanumeric characters, lowercased. `src/memory.rs` is
`src`, `memory`, `rs`. The tokenizer reports each token's byte span, which the snippet
needs. It is adapted from doctrine's `tokenize_with_spans`.

### When a token matches a word

A token matches a query word when either holds:

- their English stems are equal (`rust-stemmers`, Snowball English)
- the word has three or more characters and the token begins with it

An entity matches when any of its tokens matches any query word.

### Terms

DEC-064 says a repeated query word counts once. This design fixes what "repeated" means:
query words with the same stem are one **term**. A token matches a term when it matches
any of the term's words. The terms of a query are a set, ordered by stem.

| query | terms | tokens that match (metanoia's vocabulary) |
| --- | --- | --- |
| `agree` | {agree} | `agree`, `agreed`, `agrees` by stem; `agreement` by prefix |
| `agree agreed` | {agree, agreed}: one term | the same four |
| `agreed agree` | the same term | the same four |
| `agreed` | {agreed} | `agree`, `agreed`, `agrees` by stem; not `agreement` |

So `agree agreed` gives the hits and the scores of `agree`, in either order: no hit is
lost to the merge, and no occurrence is counted twice within a term.

(Checked with Snowball English: `agree` and `agreed` share the stem `agre`; `agreement`
does not. `agentic` does share `agent`'s stem, so `agents` alone finds it.)

Two words with different stems are two terms, and one token may match both: `vocabulary`
matches `vocab` by prefix and `vocabulary` by stem, in the query `vocab vocabulary`. It
then counts once for each term. That is accepted: the caller asked for both.

The sum over terms is taken in stem order, so the same query gives the same bits whatever
order its words were written in.

Measured on metanoia: `agents` matches 31 entities by prefix and 66 by stem; `vocab`
matches 5 by stem and 36 by prefix. The rule takes the larger in both cases.

### The score

Okapi BM25, written in this crate, with k1 = 1.2 and b = 0.75.

```
N      entities in the store
avgdl  mean token count of an entity's text
for a term w and an entity e:
  f(w,e)  the number of e's tokens that match w
  n(w)    the number of entities with f(w,e) > 0
  idf(w)  ln(1 + (N - n(w) + 0.5) / (n(w) + 0.5))
score(e) = sum over w of  idf(w) * f(w,e) * (k1 + 1) / (f(w,e) + k1 * (1 - b + b * |e| / avgdl))
```

`N`, `avgdl` and `n(w)` are taken over the whole store, whatever the selection holds. A
score therefore does not move when a filter or a walk is added.

There is no field weight, and the score is not printed (DEC-063).

### The order

Scores are `f64`. Before two are compared, each is rounded to a whole number of
millionths, as an unsigned integer. The larger comes first; equal numbers order by
`rec_id` ascending, which is DEC-006's final tie-break. The order is total.

`ln` may differ in its last bit between platforms (STD-003). After rounding, two
platforms disagree only when a score lies within about 1e-16 of a rounding boundary. The
tests keep wide margins between the scores they compare.

### Cost

Each search tokenizes the whole store. Ranking stems each distinct token once. `find` then
stems the words of each entity it shows again, to cut its snippet, so that the snippet does
not depend on the ranking before it. Nothing is stored (no index; the brief defers them).
Measured in a Python prototype on metanoia: 8 ms for 217 entities, 30,484 tokens, 3,652
distinct. A store of tens of thousands of entities is not measured.

<!-- doctrine:section sec-3 -->
## Where search sits in a selection

`select::run` gains one step. The rest is unchanged.

```
roots ─▶ where ─▶ walk ─▶ keep ─▶ search ─▶ order ─▶ limit
                                    │          │
              drop what does not match         with no `order` keys and a search:
                                               score descending, then rec_id
                                               otherwise: as today
```

- **Beside a walk.** Search filters what the walk reached, roots included, as `keep`
  does (DEC-046). The walk still passes through what search drops, and `traversal` is
  reported as the walk recorded it (DEC-012).
- **Without a walk.** Search filters the selection, after `where`.
- **Beside `order`.** Explicit keys replace the ranking; search then only filters
  (DEC-006: `order` replaces discovery order).
- **Beside `limit`.** The cap applies after the ranking, so the best are kept.
  `result_limit` is reported when matches were cut, as today.
- **Beside `budget`.** A walk that ran out of budget reports `traversal_budget` as
  today. The search itself always reads the whole store, so its statistics are complete;
  what may be incomplete is the set the walk reached, and the reply already says so.
  "No hits" from a truncated walk is therefore marked truncated, and cannot be read as
  absence (RFC-002's rule).

### The case that must not read as absence

A walk whose budget runs out before it reaches the only matching entity:

| verb | reply |
| --- | --- |
| `find` | `"hits":[]`, `"truncated":true`, `"truncation_reasons":["traversal_budget"]`, and no `traversal` member |
| `query` with the same `search` | `"objects":[]`, the same two members, and `traversal` with its `frontier` |

`find` says that the answer is incomplete; `query` also says where the walk stopped. The
guide teaches this: empty hits beside `truncated` is "unknown", and the next step is the
same search through `query`, or a larger `budget`.

`Spec` gains `search: Option<search::Query>`, where a `Query` is the parsed words. The
private `Request` gains the same field, and `Selection` carries a borrow of it so that a
printer can build snippets for the entities that survived the cap, and for no others.

`query` and `render` print a selection as they do now. With `search`, their objects and
their envelope have the same members as without it: only which entities, and in what
order, changes. `find` is a third printer of the same selection.

<!-- doctrine:section sec-4 -->
## The reply of `find`

```json
{"hits":[
   {"entity":{"rec_id":"d-merge-scope","title":"No general-case merge policy…","type":"direction"},
    "snippet":"…scope multiple writers to one corpus before any merge is attempted…"}],
 "missing":[],
 "truncated":false,
 "truncation_reasons":[]}
```

(The values are illustrative.)

| member | meaning |
| --- | --- |
| `hits` | the matches, best first |
| `hits[].entity` | the object `query` would return for this entity, built by the same projection; `rec_id` is always present, and a selected field the entity lacks is omitted (DEC-007) |
| `hits[].snippet` | text around a match; see below |
| `missing` | `--from` ids that are not stored, as in the query envelope |
| `truncated`, `truncation_reasons` | as in the query envelope |

There is no `dangling` and no `traversal` member. A caller that needs a walk's provenance
asks `query` with `search`.

The snippet is beside the entity and not inside it, so a stored field named `snippet`
cannot collide with it, and DEC-007's rule that an object holds stored fields is kept.
DEC-012 rejected a derived member inside an object for the same reason.

### The snippet

1. Take the entity's strings, in reading order (both defined under "An entity's text").
   Its `rec_id` is not one of them, so it is not a candidate.
2. Count, in each string, the tokens that match at least one term; a token that matches
   two terms counts once. Choose the string with the most; the first in reading order
   wins a tie.
3. Take 80 characters before the first matching token and 80 after it, counted in
   characters and cut on character boundaries.
4. Put `…` at an end where text was cut.

A match is found by the search's own rule, stem or prefix, so every hit whose match is in
a string value has a snippet. When the only match is in `rec_id`, the snippet is the
empty string.

DEC-064 says "the first in stored order". Reading order is what that means here: it is not
the order a caller wrote the fields in, which the store does not keep. For the query
`merge`, an entity declared as `{"z":"merge last","a":"merge first"}` gives the snippet
`merge first`.

Doctrine's `snippet` cuts on byte offsets and returns nothing when a cut lands inside a
character; this one is written for receptacle and does not.

`find` prints JSON only. A text form is a follow-up.

<!-- doctrine:section sec-5 -->
## Code impact and evidence

### Design targets

| file | change |
| --- | --- |
| `src/search.rs` (new) | pure functions: the tokenizer with spans; `Query` (parsed words); an entity's text; the match rule; BM25 over a store; the comparison by rounded score; the snippet |
| `src/spec.rs` | the `search` key and `Spec::search`; a way for `find` to apply its own default limit |
| `src/select.rs` | `Request::search`; the new step in `run`; `Selection` carries the query; `hits`, the reply of `find`, beside `envelope` |
| `src/dsl.rs` | `--search`; whether a bare word is a root or a search word, given by the caller of `compile` |
| `src/cli.rs` | `Sub::Find` and `Sub::F`; a `Find` reader beside `Query` and `Render`; usage text |
| `src/error.rs` | one refusal: `find` without `search` |
| `src/learn.rs` | the two verbs in the commands table; `--search` in the short-form table; `search` in the list of keys; a "Searching" section with one executed recipe; the sentence about the store's files |
| `src/lib.rs`, `Cargo.toml`, `Cargo.lock` | the module; `rust-stemmers = "=1.2.0"` |
| `docs/cli.md` | the same facts as the guide |
| `README.md` | an introduction to search, with links to `docs/cli.md` and the guide |
| `tests/search.rs`, `tests/find.rs` (new); `tests/dsl.rs`, `tests/cli_contract.rs`, `tests/fixture.rs` | see evidence; `tests/readme_example.rs` runs the documents' console blocks and needs no edit |

`search.rs` knows nothing of specifications, selections or replies: it takes entities
and words and returns scores and text. `select.rs` owns where search sits; `cli.rs` owns
which printer runs. `order.rs` does not change: a score is not a stored field, and the
ranking is a separate sort used only when no keys were given.

The stemmer is reached through one function in `search.rs`, so the crate has one call
site.

### Boundaries and alternatives

- **A computed key inside `order`** was considered. `order` validates and compares stored
  fields, with missing-last rules that have no meaning for a score. A separate sort is
  smaller and leaves `order` alone.
- **A snippet in the query envelope** (a member of each object, or a side map by id) is
  excluded by DEC-007 and DEC-012, and IMP-009 records agents misreading the side map
  that exists.
- **The `bm25` crate** is built around hashed embeddings; the formula here is about forty
  lines.
- **A port of the stemmer** would avoid the dependency at the cost of several hundred
  lines and an exception table to get right.

### Evidence needed for acceptance

| claim | evidence |
| --- | --- |
| tokens, spans, case folding | unit tests in `search.rs`, including multi-byte text |
| the match rule | unit tests: equal stems; prefix of three or more; a two-character word matches by stem and never by prefix (`do` matches `doing`, whose stem is `do`, and does not match `dog`); `c-merge` is two words |
| an entity's text | unit tests: a nested string is included; a reference's id, the root's two times and field names are not; the entity's own `rec_id` is; the entity in the table under "An entity's text" is found by `orchid`, and not by `2027` or `y` |
| the ranking | tests with wide margins: more matches rank higher; a rare word outranks a common one; equal scores order by `rec_id`; the statistics do not move when a filter is added |
| the pipeline | `tests/search.rs`: with `where`; with a walk and `keep`; `order` replaces the ranking; `limit` keeps the best and reports `result_limit`; a word no entity holds answers empty at exit 0 |
| existing replies are unchanged | the existing suites pass untouched: `tests/compatibility.rs`, `tests/selection.rs`, `tests/traversal.rs`, `tests/keep.rs` |
| `query` with `search` keeps the envelope's members | one pin in `tests/search.rs` |
| the reply of `find` | `tests/find.rs`: the whole reply pinned once; the defaults (10, `type` and `title`); an explicit `select` and `limit`; no `dangling` or `traversal` |
| the snippet | unit tests: the window; both ellipses; a multi-byte boundary; the best string is chosen; empty when the match is in `rec_id` only; a stem match yields a snippet; `{"z":"merge last","a":"merge first"}` and the query `merge` give exactly `merge first`; an embedded `rec_updated` holding the only match is the snippet; a token matching two terms counts once: `{"a":"vocabulary","b":"vocab and vocab"}` and the query `vocab vocabulary` give exactly `vocab and vocab` |
| terms | `agree agreed` and `agreed agree` give the same hits, in the same order, as `agree`, and a hit for `agreement` is among them; `agreed` alone does not match `agreement`; the match count behind the snippet is the same for the first three |
| incomplete absence | a walk whose budget ends before the only match: `find` answers empty `hits` with `truncated` and `traversal_budget`; `query` with the same search answers the same two members and a `traversal`; the guide's sentence is pinned |
| refusals | `search` not a string; `search` with no word; `find` without `search`; `f` with no word; each at exit 2 with no store read |
| the short form | `tests/dsl.rs`: `f a b x=1` and `q --search "a b" x=1` compile to the same specification; `--from` in `f`; `-j` |
| the guide | the guide's own completeness tests pass; the recipe is executed (DEC-040) |
| macOS | CI (STD-003) |
| better than `rg` | by hand at audit, on metanoia: for the 13 words and 7 phrases of the research round, the first ten of `find` against `rg -l`, recorded in the slice notes |

### Governing decisions and limits

DEC-063 and DEC-064 govern. Binding on the change: DEC-004, DEC-006, DEC-007, DEC-012,
DEC-019, DEC-027, DEC-030, DEC-034, DEC-037, DEC-038, DEC-039, DEC-040, DEC-046, STD-003.
STD-001 and STD-002 do not apply: no stored byte changes.

Known limits, accepted in DEC-063 and DEC-064:

- English stemming only.
- Some unrelated words share a stem (`identity`, `identical`).
- No field weight and no printed score.
- Common words are not removed; a rare word outweighs them, but a query of common words
  ranks poorly.
- One token means a root in `q` and `r` and a search word in `f`.

Not verified in this design: the `rust-stemmers` 1.2.0 API, which the plan's first phase
must confirm before anything depends on it.

