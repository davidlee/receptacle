# Draw a concept map

A concept map is the vocabulary of a project: each concept with its definition,
and named links between them. Each concept is an entity. Its definition is the
body, and each link is a field named for the relation.

## Define the concepts

```console
$ receptacle declare -c '[{"rec_id":"store","type":"concept","title":"Store","body":"The directory that holds every entity."},{"rec_id":"entity","type":"concept","title":"Entity","body":"One JSON object with a name of its own.","kept-in":{"rec_id":"store"}},{"rec_id":"reference","type":"concept","title":"Reference","body":"A field that names another entity.","part-of":{"rec_id":"entity"},"points-at":{"rec_id":"entity"}},{"rec_id":"walk","type":"concept","title":"Walk","body":"A query that starts at some entities and follows their references.","starts-at":{"rec_id":"entity"},"follows":{"rec_id":"reference"}}]'
{"counts":{"created":4,"unchanged":0,"updated":0},"generated":[],"missing":[]}
```

## Print the glossary

```console
$ receptacle r type=concept --order title
## Entity

One JSON object with a name of its own.

## Reference

A field that names another entity.

## Store

The directory that holds every entity.

## Walk

A query that starts at some entities and follows their references.
```

## See what a concept is linked to

`--follow any` lists what a concept points at, and `--backlinks any` lists what
points at it:

```console
$ receptacle r walk --follow any -f tsv
walk	Walk
reference	Reference
entity	Entity
$ receptacle r entity --backlinks any -f tsv
entity	Entity
reference	Reference
walk	Walk
```

## Get the map as data

`--edges` adds every link among the selected entities to the reply:

```console
$ receptacle q type=concept --edges --select title
{"dangling":[],"missing":[],"objects":[{"rec_id":"entity","title":"Entity"},{"rec_id":"reference","title":"Reference"},{"rec_id":"store","title":"Store"},{"rec_id":"walk","title":"Walk"}],"traversal":{"depths":{"entity":0,"reference":0,"store":0,"walk":0},"edges":[{"field":"kept-in","source":"entity","target":"store"},{"field":"part-of","source":"reference","target":"entity"},{"field":"points-at","source":"reference","target":"entity"},{"field":"follows","source":"walk","target":"reference"},{"field":"starts-at","source":"walk","target":"entity"}],"frontier":[]},"truncated":false,"truncation_reasons":[]}
```

`objects` are the nodes and `traversal.edges` are the arrows. Receptacle does not
draw; a short [jq](https://jqlang.org) program turns this reply into a drawing
tool's input.

## Draw it with Graphviz

Save this as `dot.jq`:

```jq
"digraph {",
(.objects[] | "  \(.rec_id | @json) [label=\(.title | @json)];"),
(.traversal.edges[] | "  \(.source | @json) -> \(.target | @json) [label=\(.field | @json)];"),
"}"
```

Then:

```sh
receptacle q type=concept --edges --select title | jq -r -f dot.jq | dot -Tsvg -o concepts.svg
```

The middle step prints:

```dot
digraph {
  "entity" [label="Entity"];
  "reference" [label="Reference"];
  "store" [label="Store"];
  "walk" [label="Walk"];
  "entity" -> "store" [label="kept-in"];
  "reference" -> "entity" [label="part-of"];
  "reference" -> "entity" [label="points-at"];
  "walk" -> "reference" [label="follows"];
  "walk" -> "entity" [label="starts-at"];
}
```

## Draw it with D2

Save this as `d2.jq`:

```jq
(.objects[] | "\(.rec_id | @json): \(.title | @json)"),
(.traversal.edges[] | "\(.source | @json) -> \(.target | @json): \(.field | @json)")
```

Then:

```sh
receptacle q type=concept --edges --select title | jq -r -f d2.jq > concepts.d2
d2 concepts.d2 concepts.svg
```

`concepts.d2` holds:

```d2
"entity": "Entity"
"reference": "Reference"
"store": "Store"
"walk": "Walk"
"entity" -> "store": "kept-in"
"reference" -> "entity": "part-of"
"reference" -> "entity": "points-at"
"walk" -> "reference": "follows"
"walk" -> "entity": "starts-at"
```

A reply holds at most 100 entities unless you raise `--limit`, and it says
`"truncated": true` when it was cut. A drawing made from a cut reply does not show
that, so check before you draw a large map.

---

An entity is a JSON object, and a field that holds `{"rec_id": ...}` is a link to
another entity. `-c` keeps a write's reply short. The test suite runs every command
on this page, from an empty directory, and both jq programs. Every command and flag is in the
[CLI reference](../cli.md).
