# receptacle CLI guide

## Worked example

A scratch directory, a store, and the brief's end-to-end example. This is the
transcript of running the release build, command for command: a nested
declaration, the graph walked and rendered, a filtered read, an amend that keeps
the fields it does not name, the Mermaid step 0.2 refuses by name, a `DROP`, a
delete, and a walk that follows the reference the delete left behind. The last
step reports that reference as dangling rather than recreating it.

```console
$ receptacle declare '[{"rec_id":"receptacle","title":"Receptacle","body":"Persist conversational structure.","questions":[{"rec_id":"q-query","type":"question","status":"open","title":"Query design","body":"Keep selection small."}]}]'
{"counts":{"created":2,"unchanged":0,"updated":0},"generated":[],"missing":[],"previous":[]}
$ receptacle get receptacle q-query
{"dangling":[],"missing":[],"objects":[{"rec_id":"receptacle","body":"Persist conversational structure.","questions":[{"rec_id":"q-query"}],"title":"Receptacle"},{"rec_id":"q-query","body":"Keep selection small.","status":"open","title":"Query design","type":"question"}],"truncated":false,"truncation_reasons":[]}
$ receptacle query '{"from":"receptacle","follow":["questions"],"select":["title","body"]}'
{"dangling":[],"missing":[],"objects":[{"rec_id":"receptacle","body":"Persist conversational structure.","title":"Receptacle"},{"rec_id":"q-query","body":"Keep selection small.","title":"Query design"}],"traversal":{"depths":{"q-query":1,"receptacle":0},"edges":[{"field":"questions","source":"receptacle","target":"q-query"}],"frontier":["q-query"]},"truncated":false,"truncation_reasons":[]}
$ receptacle render '{"from":"receptacle","follow":["questions"],"select":["title","body"]}'
## Receptacle

Persist conversational structure.

## Query design

Keep selection small.
$ receptacle declare '{"rec_id":"q-query","status":"resolved","body":"Use bounded traversal and simple predicates."}'
{"counts":{"created":0,"unchanged":0,"updated":1},"generated":[],"missing":[],"previous":[{"rec_id":"q-query","body":"Keep selection small.","status":"open","title":"Query design","type":"question"}]}
$ receptacle query '{"where":{"type":"question","status":"resolved"}}'
{"dangling":[],"missing":[],"objects":[{"rec_id":"q-query","body":"Use bounded traversal and simple predicates.","status":"resolved","title":"Query design","type":"question"}],"truncated":false,"truncation_reasons":[]}
$ receptacle render '{"from":"receptacle","follow":["questions"]}' --format mermaid
receptacle: --format mermaid is not supported in this release; planned for 1.0
$ receptacle declare '{"rec_id":"q-query","status":"DROP"}'
{"counts":{"created":0,"unchanged":0,"updated":1},"generated":[],"missing":[],"previous":[{"rec_id":"q-query","body":"Use bounded traversal and simple predicates.","status":"resolved","title":"Query design","type":"question"}]}
$ receptacle delete q-query
{"deleted":["q-query"],"missing":[]}
$ receptacle query '{"from":"receptacle","follow":["questions"]}'
{"dangling":[{"field":"questions","source":"receptacle","target":"q-query"}],"missing":[],"objects":[{"rec_id":"receptacle","body":"Persist conversational structure.","questions":[{"rec_id":"q-query"}],"title":"Receptacle"}],"traversal":{"depths":{"receptacle":0},"edges":[],"frontier":[]},"truncated":false,"truncation_reasons":[]}
```

What the transcript shows, in order: one declaration that produced two entities
and made the nested declaration a `rec_id`-only reference; a read of both; a
traversal query that follows `questions` to a depth-1 discovery and reports the
depth, the edge and the frontier behind it; the same selection rendered as
Markdown; an amend that preserved the fields it did not name; a filter that
selects on the amended status; the Mermaid request, refused by name because that
format is 1.0's; a `DROP` that removed exactly one field; a delete, after which
`receptacle`'s reference to the deleted entity is left dangling rather than cascaded;
and finally the same walk over the reference the delete left behind, reported as
dangling and left alone.

## Querying, quickly

`receptacle q` takes the same query as a line of words instead of a JSON object: a bare
word is a thing, `field=value` is a filter, and `--word` is structure. The cast
is the worked example's, with two more questions and a decision so each line has
something to find:

```console
$ receptacle declare -c '[{"rec_id":"receptacle","title":"Receptacle","body":"Persist conversational structure.","questions":[{"rec_id":"q-query"}]}]'
{"counts":{"created":1,"unchanged":0,"updated":0},"generated":[],"missing":["q-query"]}
$ receptacle declare -c '[{"rec_id":"q-query","type":"question","status":"open","title":"Query design","body":"Keep selection small."},{"rec_id":"q-limit","type":"question","status":"closed","title":"Does the limit stop the walk?","body":"Discovery is bounded separately."},{"rec_id":"d-escape","type":"decision","title":"JSON stays the complete surface","body":"Grouping and structural operands stay in query."}]'
{"counts":{"created":3,"unchanged":0,"updated":0},"generated":[],"missing":[]}
$ receptacle declare -c '[{"rec_id":"q-query","part-of":[{"rec_id":"receptacle"}]},{"rec_id":"q-limit","part-of":[{"rec_id":"receptacle"}]}]'
{"counts":{"created":0,"unchanged":0,"updated":2},"generated":[],"missing":[]}
```

The envelope is the one `receptacle query` returns — `missing`, `dangling`, `truncated`,
`truncation_reasons` — because `q` is a front end and not a second engine. The
line and its JSON twin print the same bytes:

```console
$ receptacle q status=open --ids
{"dangling":[],"missing":[],"objects":[{"rec_id":"q-query"}],"truncated":false,"truncation_reasons":[]}
$ receptacle query '{"where":{"status":"open"},"select":["rec_id"]}'
{"dangling":[],"missing":[],"objects":[{"rec_id":"q-query"}],"truncated":false,"truncation_reasons":[]}
```

`~` is a substring test on a string and a member test on an array, and the answer
does not say which ran. `=` with a comma list means one of them:

```console
$ receptacle q title~design --select rec_id,title
{"dangling":[],"missing":[],"objects":[{"rec_id":"q-query","title":"Query design"}],"truncated":false,"truncation_reasons":[]}
$ receptacle q type=question,decision --select rec_id,type
{"dangling":[],"missing":[],"objects":[{"rec_id":"d-escape","type":"decision"},{"rec_id":"q-limit","type":"question"},{"rec_id":"q-query","type":"question"}],"truncated":false,"truncation_reasons":[]}
$ receptacle r q-query --select title,body
## Query design

Keep selection small.
```

`receptacle r` takes the same line, with render's display flags beside it when you want
them, and prints the Markdown `receptacle render` would print for the specification
that line denotes. `receptacle f` takes the line too, with a bare word as a word to
search for: see [Searching](#searching).

The direction is the token you read first, and it is the footgun the guide warns
about. Same root, same field, opposite direction:

```console
$ receptacle q receptacle --follow questions --depth 1 --ids
{"dangling":[],"missing":[],"objects":[{"rec_id":"receptacle"},{"rec_id":"q-query"}],"traversal":{"depths":{"q-query":1,"receptacle":0},"edges":[{"field":"questions","source":"receptacle","target":"q-query"},{"field":"part-of","source":"q-query","target":"receptacle"}],"frontier":["q-query"]},"truncated":false,"truncation_reasons":[]}
$ receptacle q receptacle --backlinks questions --depth 1 --ids
{"dangling":[],"missing":[],"objects":[{"rec_id":"receptacle"}],"traversal":{"depths":{"receptacle":0},"edges":[],"frontier":[]},"truncated":false,"truncation_reasons":[]}
```

`depths` says how far each returned entity was found, `edges` is the induced edge
set among the returned objects, and `frontier` is what the depth bound left
unexpanded — a boundary, not a truncation.

A condition always filters the answer. Beside a direction it filters what the walk
reached, the root included, so what is open under a container is one call:

```console
$ receptacle q receptacle --backlinks part-of status=open --ids
{"dangling":[],"missing":[],"objects":[{"rec_id":"q-query"}],"traversal":{"depths":{"q-query":1},"edges":[],"frontier":["q-limit","q-query"]},"truncated":false,"truncation_reasons":[]}
```

`receptacle` has no `status`, so it drops out. `frontier` still describes the walk, and
names the closed question the condition dropped.

**A reference is an object, not text.** Comparing a field that refers to `q-query`
with the text `q-query` matches nothing, and says so only by answering empty.
`--refers` asks the question that was meant, whether the field stores one reference,
an array of them, or one nested deeper:

```console
$ receptacle q questions=q-query --ids
{"dangling":[],"missing":[],"objects":[],"truncated":false,"truncation_reasons":[]}
$ receptacle q --refers questions=q-query --select title
{"dangling":[],"missing":[],"objects":[{"rec_id":"receptacle","title":"Receptacle"}],"truncated":false,"truncation_reasons":[]}
```

**What it cannot say, and the JSON that can.** `$or`, `$and`, `$not`, `$some` and `$elemMatch` have no short
form at all, and of the range operators it has only `--since`:

```console
$ receptacle query '{"where":{"$or":[{"type":"question","status":"open"},{"type":"decision"}]},"select":["rec_id","type"]}'
{"dangling":[],"missing":[],"objects":[{"rec_id":"d-escape","type":"decision"},{"rec_id":"q-query","type":"question"}],"truncated":false,"truncation_reasons":[]}
```

Never write `>` or `<` in a word. Unquoted, the shell takes the sign as a redirection
and may write the reply to a file. Quoted, `'priority>=3'` and `'priority<=3'` are refused
with exit 2, naming `$gte` and `$lte`, and `'priority>3'` is read as a root id and
reported in `missing`.

A comma list covers "one of a list on one field", which is the common case. An object
or array to compare with has no short form either: the value rule keeps
`tags~{"k":1}` as text, so it matches no array member. Both are `receptacle query`'s.

Worth knowing, once each:

- **Same rules.** One store, one lock, one recovery, one envelope, the same exit
  codes; `q` validates before any store exists, exactly as `query` does.
- **Same bytes** for the traversing recipes, `--ids` and a filter over ids you carry
  from an earlier reply, given as roots.
- **No root means the whole store.** If that earlier reply held no ids, stop: a `q`
  line without a root searches every entity, where JSON's `"from":[]` selects nothing.
  A walk without a root starts at every entity too, so `--follow` and `--backlinks`
  do not narrow the result.
- **Choosing a walk's roots by condition takes `-j`** and the `where` key: beside a
  direction, a condition in `q`, `r` or `f` is `keep`.
- **`--depth` needs a direction** and says so — a JSON caller may generate a depth
  it does not use, a human may not. **There is no unlimited `--limit`**: to read
  everything, give at least the `entities` count that `receptacle census` prints.
- **A field name no entity carries answers empty at exit 0**, in every verb
  that takes a filter. The typo is silent; a filter that matches nothing is a legal
  way to probe a store.
- The rest of the short surface — `--select`, `--order`, `--limit`, `--has`,
  `--missing`, `--refers`, `--since`, `--edges`, `--from=ID`, `--search` — and every
  refusal it can raise are in `receptacle learn short-form`, which prints every flag and the
  five token shapes in one place.

## Searching

`receptacle find` takes a query specification that holds a `search`, and `receptacle f`
takes the short form's line. Both answer in JSON with hits, best first unless `order`
is given:

```console
$ receptacle declare -c '[{"rec_id":"d-erasure","type":"decision","title":"Erasure is a delete","body":"A deleted entity leaves nothing behind."},{"rec_id":"t-audit","type":"tension","title":"Audit against erasure","body":"An audit wants history."}]'
{"counts":{"created":2,"unchanged":0,"updated":0},"generated":[],"missing":[]}
$ receptacle f erasure type=tension
{"hits":[{"entity":{"rec_id":"t-audit","title":"Audit against erasure","type":"tension"},"snippet":"Audit against erasure"}],"missing":[],"truncated":false,"truncation_reasons":[]}
$ receptacle find '{"search":"erasure","where":{"type":"tension"}}'
{"hits":[{"entity":{"rec_id":"t-audit","title":"Audit against erasure","type":"tension"},"snippet":"Audit against erasure"}],"missing":[],"truncated":false,"truncation_reasons":[]}
```

| member | what it holds |
| --- | --- |
| `hits` | the matches |
| `hits[].entity` | the object `query` would return for the same `select` |
| `hits[].snippet` | up to 80 characters either side of the first match, from the string that holds the most matches, with `…` where text was cut; `""` when only the id matched |
| `missing`, `truncated`, `truncation_reasons` | as in `query`'s reply |

- There is no `dangling` and no `traversal` member, so `--edges` has no effect on `f`.
- By default `find` and `f` return at most 10 hits, each with the fields `type` and
  `title`. A `limit` or `select` you give replaces that default, and `rec_id` is
  always returned.
- What a word matches is what `search` matches in any specification, as
  [Commands](#commands) says.
- In `f` a bare word is a search word; in `q` and `r` it is a root id. In `f`
  that holds even after `--`, so a hyphen-led root there needs `--from=ID`, with the `=`.
  `f` takes one root, as `--from=ID`, once; several go in `from`, after `-j`. The bare
  words in order, then the words of `--search`, make one search. `f -j JSON` is
  `find JSON`.
- `find` needs `search`: without a word to search for, `find` and `f` are refused with
  exit 2.
- **Empty hits beside `"truncated": true` is unknown, not absence.** Run the same
  search through `query`, whose `traversal` says where the walk stopped, or give a
  larger `budget`.
- **The store's files are not a query surface:** a file's name is not always the id,
  and a text search of the files has no ranking and no stems.

## Finding what changed

`receptacle` records two times on an entity: `rec_created`, when it was created,
and `rec_updated`, when a write last changed its contents. Each is a string in
UTC, to the second. A default reply leaves both out, and so does a receipt's
`previous`; name one in `select`, or in `get --field`, to see it. Only
`receptacle` writes them: a `declare`, `append` or `replace` that names either at
an entity's root is refused with exit 2. An embedded object may use the names for
its own data.

What changed since a date, newest first, as words or as JSON:

```sh
receptacle q --since 2026-12-29 --order rec_updated:desc --select title,rec_updated
receptacle query '{"where":{"rec_updated":{"$gte":"2026-12-29T00:00:00Z"}},"order":[{"field":"rec_updated","direction":"desc"}],"select":["title","rec_updated"]}'
```

`--since` takes a date, meaning midnight UTC, or a full UTC time. Convert a local
time to UTC first. JSON has no `--since`: it compares `rec_updated` with a full
time. Beside a direction, `--since` filters what the walk reached, like any
condition.

```sh
receptacle q --since 2026-12-29T09:30:00Z --ids
```

The newest entities, whether or not they changed lately:

```sh
receptacle q --order rec_updated:desc --select title,rec_updated
receptacle query '{"order":[{"field":"rec_updated","direction":"desc"}],"select":["title","rec_updated"]}'
```

Before relying on either answer:

- It stops at 100 entities unless `limit` says otherwise. Read `truncated`, and
  raise the limit if it is true.
- Entities with the same time are in ascending `rec_id` order.
- An entity from before `receptacle` recorded times has no `rec_updated` until a
  write changes it. `--since` leaves it out, and `order` puts it last in either
  direction.
- `--since` is inclusive, so passing the last time you saw returns that second's
  entities again.
- The times come from the system clock. If the clock is set back, a later change
  can carry an earlier time and fall before your cutoff.
- A deleted entity leaves nothing to find.

## Commands

| command | what it does |
| --- | --- |
| `receptacle declare [JSON] [-c\|--compact]` | record or amend entities; the only command that creates a store |
| `receptacle mint [COUNT]` | print new ids, one by default and 1000 at most; stores nothing and needs no store |
| `receptacle append <ID> <FIELD> [TEXT] [-c\|--compact]` | add text to one field of a stored entity, after a blank line |
| `receptacle append <ID> <FIELD> --refs ID[,ID]` | add references to one field, skipping any it already lists |
| `receptacle replace <ID> <FIELD> [JSON] [-c\|--compact]` | change part of one text field: `{"old": TEXT, "new": TEXT}`, or an array of them |
| `receptacle get <ID>...` | fetch entities by `rec_id`, in the order given, with no limit |
| `receptacle get <ID> --field FIELD` | print one field of one entity as text, with nothing around it |
| `receptacle census` | count the store's types, fields, relations and common values |
| `receptacle delete <ID>...` | remove entities in one batch; incoming references are left untouched |
| `receptacle query [JSON]` | select entities with a query specification |
| `receptacle q [TOKEN]... [-j\|--json JSON]` | the same selection as a line of words: bare roots and `field=value` filters, with `--flags` for everything else |
| `receptacle find [JSON]` | search with a specification that holds a `search`: hits, each with a snippet |
| `receptacle f [TOKEN]... [-j\|--json JSON]` | `find` as a line of words: a bare word is a search word, and `--from=ID` gives a root |
| `receptacle render [JSON]` | the same selection, printed as Markdown, or as a listing with `-f tsv` |
| `receptacle r [TOKEN]... [-j\|--json JSON]` | the same line of words, printed as Markdown (with render's display flags) |
| `receptacle conventions [NAME] [-f\|--format json]` | list the conventions sets of the project, the user and the binary, print one, or print it as a declaration |
| `receptacle learn [SECTION]` | print the quick start and index, the full guide with `receptacle learn all`, a step-by-step tutorial with `receptacle learn examples`, or one section, named by a command (`receptacle learn declare`) or by its opening words (`receptacle learn exit-codes`); `receptacle learn --help` lists the sections |

`receptacle -C <dir> <command>` runs any command as if receptacle was started in `<dir>`:
the store is `<dir>/.receptacle/`, and conventions come from the checkout `<dir>` is
in, once its symlinks and `..` are resolved. `conventions` exits 1 if `<dir>` is not a
directory. A relative `<dir>` is taken from the current directory, as with `git -C`. It
saves an agent the `cd <dir> &&` prefix, which does not survive between a
harness's shell calls and defeats a `receptacle`-prefixed permission rule.

`declare`, `replace`, `query`, `find` and `render` take one JSON argument or one complete
JSON value on stdin, when the argument is absent or is `-`. With no argument and a terminal
attached you get usage instead of a silent wait. Trailing input after the JSON
value is refused, and so is a duplicate key inside one object. An integer that does
not fit in 64 bits is refused too, here and in the short form, so write a longer one
as a string, and compare with that string after `-j`. `append` reads its
text the same way, as plain text rather than JSON. `q` and `r` take
the same JSON after `-j`, `-` included, in place of their words, and `f` takes
`find`'s. `q` or `r` with
no words answers every entity, capped at 100, rather than waiting or refusing.

The specification keys are `from`, `where`, `select`, `order`, `limit`,
`follow`, `backlinks`, `depth`, `budget`, `edges`, `keep` and `search`.
`receptacle q` compiles a line of words to this same specification, as `r` and `f` do,
so every verb obeys one pipeline and one set of exit codes: `q` answers with `query`'s
envelope and `f` with `find`'s hits. Absent `from` means every entity, in `rec_id` order
before any `order` or `search`; absent `select` means every field but `rec_created` and
`rec_updated` (`type` and `title` in `find` and `f`), and `rec_id` is always returned
whatever `select` names; `order` is
`[{"field": NAME, "direction": "asc" | "desc"}]`, sorting missing values last
and breaking ties by `rec_id`; and no `limit` still caps a result at 100 (10 in `find`
and `f`) with `"truncated": true` and a reason. `where` is a predicate over
one entity's top-level fields — `$eq`, `$ne`, `$in`, `$exists`, `$contains`,
`$refers` (the field refers to an id, or to any of an array of ids), `$gt`,
`$gte`, `$lt` and `$lte`, and `$elemMatch` to test
[an object embedded in the field](#testing-an-embedded-object),
ANDed by default, with `$and`, `$or` and `$not` to compose, and `$some` to ask
about [the entities one reference away](#asking-about-neighbours) — and it filters the
named roots only, before any traversal. The four range operators take a number or a string
and match only a field of the same type: numbers by value, strings by their UTF-8
bytes. `keep` takes the same predicate and
filters what the walk reached, roots included, before `order` and `limit`; the
walk still passes through an entity it drops, and without a walk it selects what
`where` does. `follow` and `backlinks` take `"*"` on
its own — never as an array element — or an array of top-level field names,
`depth` defaults to 1 (0 is roots only), `budget` defaults to 10000 entity
expansions and is inert without a traversal key, and a supplied traversal key
adds a `traversal` member to `query`'s reply, carrying `depths`, `edges` and
`frontier`. `edges: true`
is the way to get that member without asking for a walk: it supplies a traversal
that follows nothing, so it discovers nothing, spends no `budget` and cannot
truncate, and the edge set is derived from the returned objects. `get` is
selection with the ids you name, no limit and no truncation.

`search` takes a string holding at least one word, and returns only the entities
that hold any of them; any other value is refused with exit 2. `q`, `r` and `f` take
it as `--search "words"`. The string is split at anything that is not a letter or
digit, so `c-merge` is the words `c` and `merge`; order and repetition change nothing.
Words are looked for in ids and in string values at any depth, but not in field names,
numbers, references or an entity's own recorded times. Case is ignored. A word matches
words of the same English stem; one of three or more characters also matches words that
begin with it. A verb can miss its noun: `publish` does not find `publication`, so
search for both. Best matches come first unless `order` is given, and `limit` keeps the
best. More matches and rarer words rank higher, a longer text lower, and equal ones in
`rec_id` order. Words are weighed over the whole store, so a filter or a walk never
changes which of two entities comes first. Beside
a walk it filters what was reached, roots included, and the walk still passes through
an entity it drops. A word no entity holds answers empty at exit 0.
[Searching](#searching) covers `find` and `f`, which answer with hits.

`render` flags, each with a one-letter spelling because they are typed often:
`-f|--format markdown|tsv` (`markdown` is the default;
`mermaid` is refused by name, because it is 1.0's), `-t|--heading-field`
(default `title`), `-l|--heading-level 1-6` (default 2), `-s|--show-fields`,
`-i|--show-ids`. The last four shape Markdown and are refused beside `-f tsv`.

Exit codes: `0` success, including reported missing ids and a truncated result;
`1` no store, a store that could not be read or written, a conventions set that could
not be loaded, a system clock that cannot be recorded, or a reply that could not be
printed; `2` invalid input or usage. A write may have been stored although the command
exited 1, as when its reply went to a full disk or a closed pipe, so read the entity
before repeating an `append`. Output goes to stdout, diagnostics
go to stderr, and a failure never prints a success envelope.

**What no query can ask.** These have no spelling in JSON either:

- Compare two fields of one entity, match a regular expression, or ignore case, though
  `search` does.
- Sort by a value inside an embedded object, or return that object without its owner's
  whole field.
- Apply a range operator to the plain numbers or strings in an array. `$gt` and the others
  do not match an array, and `$elemMatch` skips plain values.
- Count or sum. A reply holds entities, so select the fields and finish the work
  yourself. The largest value of a field needs no such work: `order` it `desc` with
  `limit` 1.
- Follow a different relation at each hop of a walk. That takes a call per hop; `$some`
  only tests such a chain.

`$contains` depends on the field: on a string it is a substring test, on an array an exact
member test, and the reply does not say which ran.

## Linking entities under generated ids

`declare` generates an id for a top-level object that has none, but you learn that id
only from the reply, too late to refer to it in the same call. `mint` gives you the ids
first:

```sh
receptacle mint 2
# {"generated":["5SRULQst","iLYEcEot"]}
```

Then one declaration writes the whole graph, cycles included:

```console
$ receptacle declare -c '[{"rec_id":"5SRULQst","title":"Which cap?","answered-by":{"rec_id":"iLYEcEot"}},{"rec_id":"iLYEcEot","title":"100","answers":{"rec_id":"5SRULQst"}}]'
{"counts":{"created":2,"unchanged":0,"updated":0},"generated":[],"missing":[]}
```

`mint` neither reads a store nor reserves the ids. They are random, so one that is
already taken is not expected; if it happened, the declaration would amend that entity.

## Surveying a store

`census` lists the names a store uses, with counts. Run it before querying a store you
did not write, because a query does not refuse a misspelled type, field or relation:

```console
$ receptacle declare -c '[{"rec_id":"q-cap","type":"question","status":"open"},{"rec_id":"q-sort","type":"question","status":"open"},{"rec_id":"a-cap","type":"answer","status":"draft","answers":[{"rec_id":"q-cap"},{"rec_id":"q-sort"}]},{"rec_id":"a-tie","type":"answer","status":"draft","answers":{"rec_id":"q-tie"}}]'
{"counts":{"created":4,"unchanged":0,"updated":0},"generated":[],"missing":["q-tie"]}
$ receptacle census
{"dangling":[{"count":1,"field":"answers","source":"answer"}],"entities":4,"relations":{"answers":{"answer":{"question":2}}},"types":[{"count":2,"fields":{"answers":2,"status":2,"type":2},"type":"answer"},{"count":2,"fields":{"status":2,"type":2},"type":"question"}],"values":{"status":{"draft":2,"open":2}}}
```

| member | what it holds |
| --- | --- |
| `entities` | how many entities the store holds |
| `types` | each type's count, and under `fields` how many of its entities carry each top-level field |
| `relations` | references by field, then source type, then target type; an answer to two questions counts as 2 |
| `dangling` | references whose target is not stored, by source type and field; they are not in `relations` |
| `values` | for a field that holds a small vocabulary, each value and how often it is used, over all types |

- It takes no arguments and always reads the whole store. `types` and `dangling`
  run from the largest count down, then by name.
- A `null` type stands for entities whose `type` is absent or not a string. As a key
  under `relations` it is `"null"`, which a type of that name would share. Nothing is
  inferred from an id.
- `rec_id`, `rec_created` and `rec_updated` are left out of `fields` and `values`, and
  `type` is left out of `values`.
- **Names are complete.** A type, field or relation that is not listed is not used. Fields
  are an entity's own: those of an object embedded in one are not listed.
- **Values are not.** A value is a string without whitespace, alone or as an item of an
  array. A field appears only when such values are used at least twice each on average,
  which keeps out paths, hashes and one-word titles. To learn whether a value is used,
  query for it.

## Asking about neighbours

`$some` holds of an entity that has at least one matching neighbour, which is a stored
entity one reference away. It answers "which questions have no answer?":

```console
$ receptacle declare -c '[{"rec_id":"q-cap","type":"question"},{"rec_id":"q-sort","type":"question"},{"rec_id":"a-cap","type":"answer","status":"draft","answers":{"rec_id":"q-cap"}}]'
{"counts":{"created":3,"unchanged":0,"updated":0},"generated":[],"missing":[]}
$ receptacle query '{"where":{"type":"question","$not":{"$some":{"backlinks":["answers"]}}},"select":[]}'
{"dangling":[],"missing":[],"objects":[{"rec_id":"q-sort"}],"truncated":false,"truncation_reasons":[]}
$ receptacle query '{"where":{"$some":{"backlinks":["answers"],"where":{"status":"draft"}}},"select":[]}'
{"dangling":[],"missing":[],"objects":[{"rec_id":"q-cap"}],"truncated":false,"truncation_reasons":[]}
```

| member | meaning |
| --- | --- |
| `follow` or `backlinks`, exactly one | the direction, and the fields to look in: `"*"`, or an array naming at least one |
| `where`, optional | a predicate the neighbour must satisfy; absent means any |

- It works in `where` and `keep`. Neighbours are tested and not returned.
- The whole store is searched, whatever `from` and `budget` say, so "none" is always a
  complete answer.
- A dangling reference is not a neighbour. `$refers` is the test that ignores whether
  the target is stored. An entity that refers to itself is its own neighbour.
- Clauses nest, with a different relation at each hop:
  `{"$some":{"follow":["justified-by"],"where":{"$some":{"follow":["derived-from"]}}}}`.
- A `where` whose conditions on one field contradict each other is refused with exit 2
  where the clause must hold, and accepted under `$not`, where it matches every entity.
- "No neighbour matches" is `$some` under `$not`. "Every neighbour matches" is `$some` of
  the opposite condition under `$not`, and it also holds of an entity with no neighbour.

**A misspelled relation is not refused.** `{"$not":{"$some":{"backlinks":["anwsers"]}}}`
matches every entity at exit 0, and so does the wrong direction. Run the clause without
`$not` first: if it matches nothing, check the name and the direction in
[`receptacle census`](#surveying-a-store).

### Filtering on a relationship

Suppose a claim cites a paper. If the details belong only to the claim, you can
store `{"source":{"rec_id":"p"},"page":17}` inside the claim's `evidence` list.
A walk follows `evidence` straight to p, and [`$elemMatch`](#testing-an-embedded-object)
finds claims by what the list holds.

Give the citation its own `rec_id` to refer to it, sort citations or amend one
alone. You also need that to start at the paper and filter by a citation's
confidence. You can declare all three entities in one call.

```sh
receptacle declare '{"rec_id":"c","type":"claim","evidence":[{"rec_id":"e","type":"citation","confidence":0.8,"cited-source":{"rec_id":"p","type":"paper","status":"discredited"}}]}'
```

The claim now stores a reference to e. The paper is two hops away.
To find claims with a high-confidence citation to a discredited paper,
keep both tests in the same citation's `where`.

```sh
receptacle query '{
  "where": {
    "type": "claim",
    "$some": {
      "follow": ["evidence"],
      "where": {
        "type": "citation",
        "confidence": {"$gte": 0.5},
        "$some": {
          "follow": ["cited-source"],
          "where": {"type": "paper", "status": "discredited"}
        }
      }
    }
  },
  "select": []
}'
```

This returns c. Two separate `$some` tests on the claim could take the
confidence from one citation and the paper from another. To ask the reverse
question, start at the paper and use `backlinks` on `cited-source`, then
`backlinks` on `evidence`. See `receptacle conventions hygiene` for the
tradeoffs when choosing how to store a link.

## Testing an embedded object

`$elemMatch` tests a predicate on one embedded object: the plain object a field holds, or
any one plain object in the array it holds. Every condition must hold on that same object.

Here each candidate tool records how it did against each requirement:

```console
$ receptacle declare -c '[{"rec_id":"offline","type":"requirement","priority":"mandatory"},{"rec_id":"incremental","type":"requirement","priority":"optional"},{"rec_id":"a","type":"candidate","assessments":[{"requirement":{"rec_id":"offline"},"result":"fail","score":1},{"requirement":{"rec_id":"incremental"},"result":"pass","score":8}]},{"rec_id":"b","type":"candidate","assessments":[{"requirement":{"rec_id":"offline"},"result":"pass","score":2},{"requirement":{"rec_id":"incremental"},"result":"fail","score":4}]}]'
{"counts":{"created":4,"unchanged":0,"updated":0},"generated":[],"missing":[]}
$ receptacle query '{"where":{"assessments":{"$elemMatch":{"result":"fail","score":{"$lt":3}}}},"select":[]}'
{"dangling":[],"missing":[],"objects":[{"rec_id":"a"}],"truncated":false,"truncation_reasons":[]}
```

b has a failure and a score below 3, but on different assessments, so it does not match.

A `$some` inside `$elemMatch` follows a reference that the same object holds. Which
candidates fail a mandatory requirement?

```console
$ receptacle query '{"where":{"assessments":{"$elemMatch":{"result":"fail","$some":{"follow":["requirement"],"where":{"priority":"mandatory"}}}}},"select":[]}'
{"dangling":[],"missing":[],"objects":[{"rec_id":"a"}],"truncated":false,"truncation_reasons":[]}
```

Each level of that query names the fields of a different thing:

| where you are | whose fields you name | in the example |
| --- | --- | --- |
| the outer `where`, and a walk's `follow` | the stored entity's | `assessments` |
| inside `$elemMatch`, and the `follow` of a `$some` there | the embedded object's | `result`, `requirement` |
| the `where` of that `$some` | the stored neighbour's | `priority` |

**Naming the outer field again inside `$elemMatch` is not refused.** The object has no
field of that name, so the query answers empty at exit 0.

- It works in `where` and `keep`. The reply holds the owner, not the object that matched.
- References, text, numbers, nulls and arrays inside the array are skipped. Test what a
  reference refers to with `$some` or `$refers`.
- `receptacle census` does not list an embedded object's fields. Read one entity to see them.
- Nest another `$elemMatch` to test an object inside the object.
- Nothing can refer to an embedded object, so `backlinks` directly inside `$elemMatch` is
  refused with exit 2. The `where` of a `$some` inside it may use `backlinks` again.
- Under `$not` it also holds of an entity with no such object, or without the field.
- Contradictions are looked for in the request alone, before the store is opened. Beside
  `$eq` or `$in` on the same field, an `$elemMatch` that no given value satisfies is
  refused with exit 2. One that holds a `$some` is not checked against those values,
  because only the store can answer for a neighbour. It may match nothing at exit 0.

## Compact reads

A listing prints one entity per line, and `get --field` prints one value alone:

```console
$ receptacle declare -c '[{"rec_id":"q-limit","title":"Result cap","status":"open","part-of":{"rec_id":"s1"},"body":"Is 100 right?\n\nAsk the callers."},{"rec_id":"q-order","title":"Sort order","part-of":{"rec_id":"s1"}},{"rec_id":"s1","title":"Session"}]'
{"counts":{"created":3,"unchanged":0,"updated":0},"generated":[],"missing":[]}
$ receptacle r --has part-of -f tsv --select title,part-of
q-limit	Result cap	s1
q-order	Sort order	s1
$ receptacle get q-limit --field body
Is 100 right?

Ask the callers.
```

A listing is tab-separated with no header: `rec_id` first, then the `--select`
fields in the order given, or `title` alone without one. A field the entity lacks
is an empty cell. Tabs, line breaks and backslashes inside a value print as `\t`,
`\n`, `\r` and `\\`. A truncated or otherwise incomplete listing opens with the
same `>` lines Markdown does, so a program reading rows has to skip them. No row
starts with `>`: an id that does is printed as `\>`. In those lines, and wherever
Markdown shows an id, a line break prints as `\n` or `\r`.

`get --field` takes one id and prints the value unescaped, with one newline added.
It refuses an entity that is not stored and a field the entity lacks, because bare
text has nowhere to report either.

Both print a reference as its id, a list of references as ids joined by commas,
and any other value that is not text as JSON. `--show-fields` does the same, and
shows `rec_created` or `rec_updated` only when `--select` names it.

## Changing part of a text

`replace` changes part of a text field and leaves the rest as it was:

```console
$ receptacle declare -c '{"rec_id":"handover","body":"The parser is open. Tests pass (mostly)."}'
{"counts":{"created":1,"unchanged":0,"updated":0},"generated":[],"missing":[]}
$ receptacle replace handover body -c '[{"old":"parser is open","new":"parser is done"},{"old":" (mostly)","new":""}]'
{"counts":{"created":0,"unchanged":0,"updated":1},"generated":[],"missing":[]}
$ receptacle get handover --field body
The parser is done. Tests pass.
$ receptacle replace handover body '{"old":"parser is open","new":"parser is done"}'
receptacle: replacement 1: its old text occurs 0 times and must occur exactly once, so nothing was written
```

Each `old` text must occur exactly once in the field; include enough of the text
around it to name one place. An empty `new` deletes. Replacements are made in
order, each on the result of the one before, and either all of them are written or
none is. Pipe the JSON on stdin when a text holds an apostrophe.

## Conventions

`receptacle conventions` prints advice, not a schema. It needs no store, it reads no
store, it validates nothing and it selects nothing for you: it is prose about how
entities and references are shaped. One set, `hygiene`, ships with the binary and is
versioned with it. A checkout can add sets, or replace that one, in
`.config/receptacle/conventions/`, and a user can in `receptacle/conventions/` under the
config home (`$XDG_CONFIG_HOME`, or `~/.config`). For each name the project's set wins,
then the user's, then the binary's, and the listing shows which layer each came from.
With no argument it lists the sets, one row per file under the headings `NAME`, `LAYER`,
`SUMMARY` and `FILE`, and then the commands that print a set and explain how to add one.
A set that ships with the binary has no file to open, so its `FILE` is `built in`. With a
name it prints that set; with `--format json` it prints the set as one declaration, which you can
pipe straight into `receptacle declare -` —
`receptacle conventions hygiene --format json | receptacle declare -` creates a single entity
with a fixed `rec_id` (`conventions-hygiene`) that a later install updates in
place rather than duplicating. The seeded `body` is advice and is replaced on
re-install; fields you add to that entity survive.

## Traversal: what it costs and what it reports

**What `budget` does not bound.** `budget` counts entity expansions — how many
entities the walk is allowed to open. It is not a bound on total work. Every hop
that looks backwards scans the store for incoming references, and a query with no
`from` or `where` scans the whole store before it has any roots at all. A search reads
the whole store too: `budget` bounds only the walk. A small
`budget` beside a `backlinks` request therefore does not mean a small amount of
work, and `receptacle` makes no total-work claim.

**What a traversal reports, and what it does not.** A query that supplies
`follow` or `backlinks` — even as an empty array — carries a `traversal` member
beside the 0.1 envelope:

- `depths` maps each **returned** id to its minimum discovery depth, roots at 0.
- `edges` is the induced subgraph of the returned entities: `{source, field,
  target}` triples, deduplicated, in result order, oriented as stored. An edge
  appears when both endpoints are returned, even if neither was expanded, even
  if the field was never named as a traversal label, and even if `select` hid
  it. References to ids not in the store are not edges.
- `frontier` is what discovery reached and did not expand, in discovery order. It
  is walk-scoped: `keep`, `search` and `limit` do not cut it, though a depth or
  budget boundary does.

The envelope also says why a result is incomplete: `truncated` with
`truncation_reasons`, which is `result_limit` when ordered rows were cut and
`traversal_budget` when the walk declined a permitted expansion. A depth boundary
is selection, not truncation, so a finite `depth` never sets either. `dangling`
reports the traversal's references to ids that are not in the store — one triple
per reference, deduplicated, in encounter order, and not cut to the returned
sources — and nothing is ever recreated to fill the gap. A non-traversing query
carries exactly 0.1's five keys, so nothing above appears where nothing was
walked.

### The edge set without a traversal

A question about the graph does not have to be a walk. `edges: true` supplies a
traversal that follows nothing, so the reply carries the edge set and nothing was
expanded:

```console
$ receptacle declare '[{"rec_id":"hub","title":"Hub","children":[{"rec_id":"leaf","title":"Leaf #2"},{"rec_id":"stem","title":"Stem","up":{"rec_id":"hub"}}]}]'
{"counts":{"created":3,"unchanged":0,"updated":0},"generated":[],"missing":[],"previous":[]}
$ receptacle query '{"where":{"title":{"$in":["Hub","Stem"]}},"edges":true,"select":["title"]}'
{"dangling":[],"missing":[],"objects":[{"rec_id":"hub","title":"Hub"},{"rec_id":"stem","title":"Stem"}],"traversal":{"depths":{"hub":0,"stem":0},"edges":[{"field":"children","source":"hub","target":"stem"},{"field":"up","source":"stem","target":"hub"}],"frontier":[]},"truncated":false,"truncation_reasons":[]}
$ receptacle query '{"edges":true,"select":["rec_id","title"]}'
{"dangling":[],"missing":[],"objects":[{"rec_id":"hub","title":"Hub"},{"rec_id":"leaf","title":"Leaf #2"},{"rec_id":"stem","title":"Stem"}],"traversal":{"depths":{"hub":0,"leaf":0,"stem":0},"edges":[{"field":"children","source":"hub","target":"leaf"},{"field":"children","source":"hub","target":"stem"},{"field":"up","source":"stem","target":"hub"}],"frontier":[]},"truncated":false,"truncation_reasons":[]}
```

Two things in the second reply. The edges point opposite ways because that is how
the store holds them — `hub` lists `stem` as a child and `stem` names `hub` as its
container — so the edge set reports what is stored and infers nothing from which
direction anyone walked. And nothing was walked: every `depths` entry is `0`,
`frontier` is empty, no `budget` was spent. The edges are derived from the
returned objects, not from the walk, which is why they survive a `select` that
hides the reference field.

That is the whole external-rendering story — the reply already carries
`{source, field, target}` triples, oriented and deduplicated — so the exporter is
one `jq` program, and it is spelled out here rather than described. Two things in
it are not obvious, and both are comments rather than traps:

```jq
# Symbols are generated, never ids: an id is opaque data that may hold any
# character, so pasting one into the graph would hand a payload the syntax.
#
# Two escape functions, not one, because mermaid has two label contexts. `#`
# starts an entity code, so a stored `#` must become `#35;` *before* `"` becomes
# `#quot;` — otherwise the codes this emits get escaped again. And `|` delimits
# an edge label while being ordinary text inside a quoted node label.
def esc:     gsub("#"; "#35;") | gsub("\""; "#quot;");
def escpipe: esc | gsub("\\|"; "#124;");

.objects as $objs
| ($objs | to_entries | map({key: .value.rec_id, value: "n\(.key)"}) | from_entries) as $sym
| [ "flowchart LR",
    ( $objs[] | "  \($sym[.rec_id])[\"\((.title // .rec_id) | esc)\"]" ),
    ( .traversal.edges[] | "  \($sym[.source]) -->|\(.field | escpipe)| \($sym[.target])" ) ]
| .[]
```

It needs `objects` and `edges` from the **same** envelope, because `edges` carries
ids and a diagram wants titles — that is why the third query above keeps `title`
in `select`. Narrower, and every edge survives while every node degrades to an
id: connectivity comes from the stored entity, presentation from the projection.
Run over that store, the program draws:

```mermaid
flowchart LR
  n0["Hub"]
  n1["Leaf #35;2"]
  n2["Stem"]
  n0 -->|children| n1
  n0 -->|children| n2
  n2 -->|up| n0
```

What no program can recover from `edges` alone: the picture is cut by `limit`
along with `objects` and says nothing about it, and a dangling reference is not
an edge, so a broken link looks like no link. Both are readable in the envelope,
and a drawing has no room for either — which is the reason the renderer inside
`receptacle` has to keep saying it.

## The order a walk answers in

With no `order` and no `search`, a walk answers in discovery order: the roots, then what
each hop found. `follow` finds an entity's targets field by field — in the order
the request names the fields, or in lexical order under `"*"` — and within a field
in the order its list stores them. `backlinks` finds the sources in `rec_id`
order. So a container that lists its parts is answered in the order its author
wrote, and parts that only point at their container come out by id:

```console
$ receptacle declare -c '[{"rec_id":"guide","title":"Guide","sections":[{"rec_id":"s-setup","title":"Setup","part-of":{"rec_id":"guide"},"sections":[{"rec_id":"s-install","title":"Install","part-of":{"rec_id":"s-setup"}}]},{"rec_id":"s-first-run","title":"First run","part-of":{"rec_id":"guide"}},{"rec_id":"s-faq","title":"Questions","part-of":{"rec_id":"guide"}}]}]'
{"counts":{"created":5,"unchanged":0,"updated":0},"generated":[],"missing":[]}
$ receptacle r guide --follow sections -f tsv
guide	Guide
s-setup	Setup
s-first-run	First run
s-faq	Questions
$ receptacle r guide --backlinks part-of -f tsv
guide	Guide
s-faq	Questions
s-first-run	First run
s-setup	Setup
```

The walk is breadth-first, so a deeper walk answers level by level and not as an
outline: `Install` belongs under `Setup`, and comes after every top-level section.

```console
$ receptacle r guide --follow sections --depth 2 -f tsv
guide	Guide
s-setup	Setup
s-first-run	First run
s-faq	Questions
s-install	Install
```

To read a nested document in order, walk one container at a time.

## Sharp edges

- **`rec_id` is structural at every depth; `id` is yours.** An embedded object
  carrying a `rec_id` is a reference: it is hoisted into an entity of its own
  and replaced by `{"rec_id": "..."}` in the container, so a payload cannot
  store a field named `rec_id` verbatim. Reserving `rec_id` is what frees
  `id` — it is ordinary data at any depth, zero or many across the tree, stored,
  queried and projected like any other field.
- **`"DROP"` is a top-level field sentinel and cannot be assigned as a value.**
  `{"rec_id":"x","status":"DROP"}` removes `status`, and changes nothing if `x` has
  no `status`. If the store does not hold `x` it is refused with exit 2, because
  there is no field to remove; so leave `DROP` out of a declaration that may create
  its entity. Inside an embedded value or an array, the string `"DROP"` is ordinary
  data. `null` is an ordinary stored value everywhere.
- **A store may already hold a field named `rec_created` or `rec_updated`**, from
  before the names were reserved. A default read hides it, a read that names it
  returns it, and a receipt's `previous` omits it. Rename it before upgrading, as
  [the store format document](https://github.com/davidlee/receptacle/blob/main/docs/store-format.md)
  describes.
- **Two conditions can match nothing without being an error**: bounds that cross
  with no `$eq` or `$in`, as `{"n":{"$gt":8,"$lt":2}}`, and an `$in` whose members
  each satisfy a different condition, as `{"n":{"$in":[1,9],"$gt":2,"$lt":8}}`.
  Only conditions on one field are checked together: a contradiction between `$and`
  clauses, or inside an `$or`, is not refused and matches nothing.
  `{"$or":[]}` is legal too, and false. A `$not` of an empty predicate, as
  `{"$not":{}}`, is refused with exit 2. A `$not` of a test that every entity passes,
  as `{"$not":{"rec_id":{"$exists":true}}}`, is accepted and matches nothing.
- **Appending text twice adds it twice.** `declare` can be repeated safely and
  `append` with text cannot, so read the field before repeating an interrupted
  call. `--refs` skips a reference the field already lists.
- **A missing store is exit 1, not an empty store.** `get`, `append`, `replace`, `delete` and `query`
  never create one, and a declaration with nothing to write
  (`receptacle declare '{}'`) does not either.
- **A store another `receptacle` wrote is refused, not migrated.** The store format is
  versioned; a store of an older format is exit 1, and there is no upgrade path
  and no repair path — the loader refuses what it cannot trust rather than
  reconstructing it.
- **`1` and `1.0` are distinct values that compare equal.** Structural equality
  says they differ, so a batch giving one entity's field both is refused as a
  conflicting declaration; ordering says they tie, and the tie breaks by
  `rec_id`.
- **`where` filters roots only, and `$` is reserved inside a predicate.** A
  traversal may still return an entity that fails the predicate, and a root the
  predicate rejects is omitted rather than reported missing. `keep` is the key that
  filters what the traversal returns. A field whose name begins with `$` cannot be filtered, and an object carrying `$` keys is an
  operator object unless you compare it whole with `$eq`. A missing field fails
  every operator except `$exists`, which counts a stored `null` as present.
- **An unrecognised key or operator is reported as unknown**, without a promise:
  the 0.2 query surface is complete, so a typo is a typo rather than a key due in
  a later release. `--format` is the only surface still promising one (Mermaid,
  in 1.0).
- **`--` reaches an opaque id.** Ids are opaque, case-sensitive strings and may
  begin with a hyphen. An empty one is refused with exit 2. `--` ends flag parsing, so
  `receptacle get -- -weird-id` reaches that id and nothing else does. On `f` the word
  after `--` is still a search word, so give a root as `--from=-weird-id`. Without `--` the
  word is read as flags:
  `-weird-id` is a usage error, but on `q`, `r` and `f` a word such as `-jane` is read
  as `-j ane`, and on `r` a word such as `-title` is read as `-t itle` without an
  error.
- **Bodies may absorb each other, but never the completeness notice.** A body is
  rendered verbatim, so a stored body ending in an unclosed HTML comment or an
  unclosed fence hides whatever follows it. The notice for a truncated or
  incomplete result is the document's first block, so nothing stored can swallow
  it.

## What receptacle promises

The store is written through a journal. Its bytes, its states and its fsync
obligations are described in
[the store format document](https://github.com/davidlee/receptacle/blob/main/docs/store-format.md), and
this is the guarantee that protocol licenses, quoted in full:

> Under the documented filesystem and fsync assumptions, cooperating commands
> observe whole batches. Before application begins, the commit decision is made
> durable, together with every staged byte that decision commits to.
> Interrupted committed batches are replayed before any command serves store
> state. Failure before acknowledgement may leave the outcome uncertain;
> successfully acknowledged batches are durable.

That is **atomic visibility through locking and recovery**, on top of non-atomic
physical publication. It is deliberately not claimed that a group of renames is
atomic on any real filesystem, and no claim is made about what a power loss
leaves on the disk beyond the documented fsync assumptions.

The uncertainty the guarantee names is commit-before-acknowledgement. A command
can die after its batch was committed and before its success response reached
you, so an interrupted command's effect is *unknown* rather than undone. An
acknowledged batch — exit 0, response printed — is committed and durable.

## Portability

Linux is the acceptance platform. The store is plain files and directories and
nothing in it is Linux-specific by intent, but macOS CI also runs the test suite.

The store lock is `flock`, which is advisory: it excludes cooperating `receptacle`
commands and nothing else. A process that does not take the lock — an editor, a
shell redirect, a stray script — is not excluded, and nothing is promised to it.
Editing `.receptacle/` by hand is not supported.
