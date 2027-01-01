# What you can do with receptacle

Three short walk-throughs. Each starts from an empty directory, and the test suite
runs every command shown here, so the output is what you will see.

- [Write a document, and keep its questions, decisions and research beside it](#write-a-document)
- [Keep a decision log](#keep-a-decision-log)
- [Hand work over between sessions](#hand-work-over-between-sessions)

Three things are enough to read them:

- An entity is a JSON object. `rec_id` is its name; every other field is yours.
- A field that holds `{"rec_id": ...}` is a link to another entity.
- `receptacle r` prints Markdown, and `receptacle r -f tsv` prints one line per entity.

`-c` keeps a write's reply short. The
[CLI reference](https://github.com/davidlee/receptacle/blob/main/docs/cli.md) has
every command and flag.

## Write a document

A document is one entity that lists its sections. Each section is an entity with
its own text. Questions, decisions, research notes and drafts are entities that
point at the section they are about.

```
report ──sections──▶ s-why    ◀──about── n-bench (research), q-cost (question)
                 └──▶ s-plan   ◀──about── d-dual-write (decision), q-downtime (question),
                                          dr-plan-short (draft)
```

### Start the document

Write the sections inside the document. Receptacle stores each one as its own
entity and keeps the list in the order you wrote it.

```console
$ receptacle declare -c '{"rec_id":"report","type":"document","title":"Moving to Postgres","body":"Why we are leaving SQLite, and how.","sections":[{"rec_id":"s-why","type":"section","title":"Why move","body":"Write contention is the limit."},{"rec_id":"s-plan","type":"section","title":"Migration plan","body":"Dual-write for a week, then cut over."}]}'
{"counts":{"created":3,"unchanged":0,"updated":0},"generated":[],"missing":[]}
```

### Print the whole document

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

### Record the work around it

Give each record a `type`, and point `about` at its section:

```console
$ receptacle declare -c '[{"rec_id":"q-downtime","type":"question","status":"open","title":"How much downtime can we accept?","about":{"rec_id":"s-plan"}},{"rec_id":"q-cost","type":"question","status":"closed","title":"Is hosting cost a blocker?","body":"No.","about":{"rec_id":"s-why"}},{"rec_id":"d-dual-write","type":"decision","title":"Dual-write before cutover","body":"A big-bang switch has no way back.","about":{"rec_id":"s-plan"}},{"rec_id":"n-bench","type":"research","title":"Write benchmark, 12 Dec","body":"SQLite stalls at 40 writers.","about":{"rec_id":"s-why"}},{"rec_id":"dr-plan-short","type":"draft","title":"Migration plan, shorter","body":"Cut over in one night.","about":{"rec_id":"s-plan"}}]'
{"counts":{"created":5,"unchanged":0,"updated":0},"generated":[],"missing":[]}
```

None of this appears when you print the document, because the document does not
list it.

### List the open questions

```console
$ receptacle r type=question status=open -f tsv
q-downtime	How much downtime can we accept?
```

### See everything about one section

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

### Revise a section

`replace` changes part of a text. The text you name must occur exactly once.

```console
$ receptacle replace s-plan body -c '{"old":"a week","new":"two weeks"}'
{"counts":{"created":0,"unchanged":0,"updated":1},"generated":[],"missing":[]}
$ receptacle r s-plan
## Migration plan

Dual-write for two weeks, then cut over.
```

### Add a section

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

## Keep a decision log

Questions and decisions are entities. A decision points at the question it
answers, and at the decision it replaces.

### Record questions, then a decision

```console
$ receptacle declare -c '[{"rec_id":"q-auth","type":"question","status":"open","title":"Sessions or tokens?"},{"rec_id":"q-rate","type":"question","status":"open","title":"Do we rate-limit per user or per key?"}]'
{"counts":{"created":2,"unchanged":0,"updated":0},"generated":[],"missing":[]}
$ receptacle declare -c '[{"rec_id":"d-tokens","type":"decision","status":"accepted","title":"Use signed tokens","body":"No session store to run.","answers":{"rec_id":"q-auth"}},{"rec_id":"q-auth","status":"closed"}]'
{"counts":{"created":1,"unchanged":0,"updated":1},"generated":[],"missing":[]}
```

Declaring `q-auth` again changes only the field you name.

### List what is still open

```console
$ receptacle r type=question status=open -f tsv
q-rate	Do we rate-limit per user or per key?
```

### Read a decision with its question

```console
$ receptacle r d-tokens --follow answers
## Use signed tokens

No session store to run.

## Sessions or tokens?
```

### Replace a decision

Record the new decision, link it to the old one, and mark the old one:

```console
$ receptacle declare -c '[{"rec_id":"d-sessions","type":"decision","status":"accepted","title":"Use server sessions","body":"Tokens cannot be revoked.","answers":{"rec_id":"q-auth"},"supersedes":{"rec_id":"d-tokens"}},{"rec_id":"d-tokens","status":"superseded"}]'
{"counts":{"created":1,"unchanged":0,"updated":1},"generated":[],"missing":[]}
$ receptacle r type=decision status=accepted -f tsv
d-sessions	Use server sessions
```

### See the history of a question

```console
$ receptacle r q-auth --backlinks answers -f tsv --select status,title
q-auth	closed	Sessions or tokens?
d-sessions	accepted	Use server sessions
d-tokens	superseded	Use signed tokens
```

### Find the questions nobody has answered

This one needs the JSON form, after `-j`:

```console
$ receptacle r -f tsv -j '{"where":{"type":"question","$not":{"$some":{"backlinks":["answers"]}}}}'
q-rate	Do we rate-limit per user or per key?
```

### See what changed since a date

```console
$ receptacle r --since 2027-01-01 type=decision -f tsv --select status,title
d-sessions	accepted	Use server sessions
d-tokens	superseded	Use signed tokens
```

## Hand work over between sessions

One entity holds the task. Its open threads point at it with `part-of`, and its
`notes` field grows as the work moves.

### Record the task and its threads

```console
$ receptacle declare -c '[{"rec_id":"parser","type":"task","status":"open","title":"Rewrite the parser","body":"Goal: one pass, no backtracking."},{"rec_id":"t-errors","type":"thread","status":"open","title":"Error messages lose the line number","part-of":{"rec_id":"parser"}},{"rec_id":"t-bench","type":"thread","status":"done","title":"Benchmark against the old parser","part-of":{"rec_id":"parser"}}]'
{"counts":{"created":3,"unchanged":0,"updated":0},"generated":[],"missing":[]}
```

### Leave notes as you go

`append` adds to the end of a field. It never overwrites what is there.

```console
$ receptacle append parser notes -c 'Lexer is done. Tests pass.'
{"counts":{"created":0,"unchanged":0,"updated":1},"generated":[],"missing":[]}
$ receptacle append parser notes -c 'Next: string escapes. Start in src/lex.rs.'
{"counts":{"created":0,"unchanged":0,"updated":1},"generated":[],"missing":[]}
```

### Pick the work up

The next session reads the notes, then lists what is open under the task:

```console
$ receptacle get parser --field notes
Lexer is done. Tests pass.

Next: string escapes. Start in src/lex.rs.
$ receptacle r parser --backlinks part-of status=open -f tsv
parser	Rewrite the parser
t-errors	Error messages lose the line number
```

### Close a thread

```console
$ receptacle declare -c '{"rec_id":"t-errors","status":"done"}'
{"counts":{"created":0,"unchanged":0,"updated":1},"generated":[],"missing":[]}
$ receptacle r parser --backlinks part-of -f tsv --select status,title
parser	open	Rewrite the parser
t-bench	done	Benchmark against the old parser
t-errors	done	Error messages lose the line number
```
