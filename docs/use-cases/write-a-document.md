# Write a document

A document is one entity that lists its sections. Each section is an entity with
its own text. Questions, decisions, research notes and drafts are entities that
point at the section they are about.

```
report ──sections──▶ s-why    ◀──about── n-bench (research), q-cost (question)
                 └──▶ s-plan   ◀──about── d-dual-write (decision), q-downtime (question),
                                          dr-plan-short (draft)
```

## Start the document

Write the sections inside the document. Receptacle stores each one as its own
entity and keeps the list in the order you wrote it.

```console
$ receptacle declare -c '{"rec_id":"report","type":"document","title":"Moving to Postgres","body":"Why we are leaving SQLite, and how.","sections":[{"rec_id":"s-why","type":"section","title":"Why move","body":"Write contention is the limit."},{"rec_id":"s-plan","type":"section","title":"Migration plan","body":"Dual-write for a week, then cut over."}]}'
{"counts":{"created":3,"unchanged":0,"updated":0},"generated":[],"missing":[]}
```

## Print the whole document

Start at the document and follow `sections`:

```console
$ receptacle r report --follow sections
## Moving to Postgres

Why we are leaving SQLite, and how.

## Why move

Write contention is the limit.

## Migration plan

Dual-write for a week, then cut over.
```

This is always the current text. Add `> report.md` to save a copy.

## Record the work around it

Give each record a `type`, and point `about` at its section:

```console
$ receptacle declare -c '[{"rec_id":"q-downtime","type":"question","status":"open","title":"How much downtime can we accept?","about":{"rec_id":"s-plan"}},{"rec_id":"q-cost","type":"question","status":"closed","title":"Is hosting cost a blocker?","body":"No.","about":{"rec_id":"s-why"}},{"rec_id":"d-dual-write","type":"decision","title":"Dual-write before cutover","body":"A big-bang switch has no way back.","about":{"rec_id":"s-plan"}},{"rec_id":"n-bench","type":"research","title":"Write benchmark, 12 Dec","body":"SQLite stalls at 40 writers.","about":{"rec_id":"s-why"}},{"rec_id":"dr-plan-short","type":"draft","title":"Migration plan, shorter","body":"Cut over in one night.","about":{"rec_id":"s-plan"}}]'
{"counts":{"created":5,"unchanged":0,"updated":0},"generated":[],"missing":[]}
```

None of this appears when you print the document, because the document does not
list it.

## List the open questions

```console
$ receptacle r type=question status=open -f tsv
q-downtime	How much downtime can we accept?
```

## See everything about one section

Start at the section and follow `about` backwards:

```console
$ receptacle r s-plan --backlinks about -f tsv --select type,title
s-plan	section	Migration plan
d-dual-write	decision	Dual-write before cutover
dr-plan-short	draft	Migration plan, shorter
q-downtime	question	How much downtime can we accept?
```

Leave out `-f tsv --select type,title` to read them in full. Add `type=decision`
to see only the decisions.

## Revise a section

`replace` changes part of a text. The text you name must occur exactly once.

```console
$ receptacle replace s-plan body -c '{"old":"a week","new":"two weeks"}'
{"counts":{"created":0,"unchanged":0,"updated":1},"generated":[],"missing":[]}
$ receptacle r s-plan
## Migration plan

Dual-write for two weeks, then cut over.
```

## Add a section

Create the section, then add it to the end of the document's list:

```console
$ receptacle declare -c '{"rec_id":"s-risks","type":"section","title":"Risks","body":"To be written."}'
{"counts":{"created":1,"unchanged":0,"updated":0},"generated":[],"missing":[]}
$ receptacle append report sections -c --refs s-risks
{"counts":{"created":0,"unchanged":0,"updated":1},"generated":[],"missing":[]}
$ receptacle r report --follow sections -f tsv
report	Moving to Postgres
s-why	Why move
s-plan	Migration plan
s-risks	Risks
```

To put a section somewhere else, or to move one, declare the document with the
whole `sections` list in its new order.

---

An entity is a JSON object, and a field that holds `{"rec_id": ...}` is a link to
another entity. `-c` keeps a write's reply short. The test suite runs every command
on this page, from an empty directory. Every command and flag is in the
[CLI reference](../cli.md).
