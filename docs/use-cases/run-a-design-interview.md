# Run a design interview

In a design interview the agent asks you one question at a time until the design
has no open questions left. [hydra](https://github.com/jkaloger/hydra) is a tool
built for this, and the same record fits in a receptacle store: a tree of
questions, each open, answered or moot.

```
sync ◀──part-of── q-conflict ◀──part-of── q-paragraph-id
     ◀──part-of── q-storage
     ◀──part-of── q-history ──settled-by──▶ q-conflict
```

The agent runs the commands. You answer the questions, and you can read the
record at any time.

## Start the interview

Paste this to your agent, with your own topic in the first line:

```text
Interview me about this design: offline sync for the notes app.

Keep the interview in receptacle. Run `receptacle learn` first if you have not
used it.

1. Declare one entity of type "interview" with my intent as its body.
2. Before you ask anything, declare every question you can already see as an
   entity of type "question" with status "open". Point `part-of` at the
   interview, or at the question it follows from.
3. Ask me one question per turn. Give two to four options with their
   tradeoffs, say which you recommend, then wait. Never answer for me.
4. When I answer, set the question's status to "answered" and write my answer,
   my reason and the options I rejected in its body. Declare any new questions
   my answer raises.
5. If an answer makes another question unnecessary, set that question's status
   to "moot", say why in its body, and point `settled-by` at the question that
   settled it.
6. Before each question, list what is open:
   receptacle r <interview> --backlinks part-of --depth 9 status=open -f tsv
   When that prints nothing, stop and print the record:
   receptacle r <interview> --backlinks part-of --depth 9

If a store already holds this interview, do not start again: list what is open
and carry on from there.
```

The rest of this page is what the agent then does.

## Lay out the questions

```console
$ receptacle declare -c '[{"rec_id":"sync","type":"interview","title":"Offline sync for the notes app","body":"Notes must be editable offline and merge when the device reconnects."},{"rec_id":"q-conflict","type":"question","status":"open","title":"What happens when two devices edit the same note?","part-of":{"rec_id":"sync"}},{"rec_id":"q-storage","type":"question","status":"open","title":"Where does the device keep unsynced edits?","part-of":{"rec_id":"sync"}},{"rec_id":"q-history","type":"question","status":"open","title":"Do we keep every past version?","part-of":{"rec_id":"sync"}}]'
{"counts":{"created":4,"unchanged":0,"updated":0},"generated":[],"missing":[]}
```

## List what is open

```console
$ receptacle r sync --backlinks part-of --depth 9 status=open -f tsv
q-conflict	What happens when two devices edit the same note?
q-history	Do we keep every past version?
q-storage	Where does the device keep unsynced edits?
```

`--depth 9` reaches questions that hang off other questions.

## Record an answer

The answer, the reason and the rejected options go in the body:

```console
$ receptacle declare -c '{"rec_id":"q-conflict","status":"answered","body":"Merge per paragraph. Keep both versions of a paragraph that both sides changed.\n\nWhy: losing text silently is the one thing users do not forgive.\n\nRejected: last write wins (loses text); a manual merge screen (too much work for a note)."}'
{"counts":{"created":0,"unchanged":0,"updated":1},"generated":[],"missing":[]}
```

## Follow up, and drop what no longer matters

The answer raises one new question and settles another:

```console
$ receptacle declare -c '[{"rec_id":"q-paragraph-id","type":"question","status":"open","title":"How is a paragraph identified across edits?","part-of":{"rec_id":"q-conflict"}},{"rec_id":"q-history","status":"moot","body":"Not needed: the per-paragraph merge never discards text.","settled-by":{"rec_id":"q-conflict"}}]'
{"counts":{"created":1,"unchanged":0,"updated":1},"generated":[],"missing":[]}
$ receptacle r sync --backlinks part-of --depth 9 status=open -f tsv
q-storage	Where does the device keep unsynced edits?
q-paragraph-id	How is a paragraph identified across edits?
```

## See what one answer led to

```console
$ receptacle r q-conflict --backlinks part-of,settled-by -f tsv --select status,title
q-conflict	answered	What happens when two devices edit the same note?
q-history	moot	Do we keep every past version?
q-paragraph-id	open	How is a paragraph identified across edits?
```

## Pick the interview up later

The store is the state. A new session, or another agent, lists what is open and
carries on:

```console
$ receptacle r sync --backlinks part-of --depth 9 status=open -f tsv
q-storage	Where does the device keep unsynced edits?
q-paragraph-id	How is a paragraph identified across edits?
$ receptacle declare -c '[{"rec_id":"q-storage","status":"answered","body":"An append-only log in SQLite."},{"rec_id":"q-paragraph-id","status":"answered","body":"A random id stored in the paragraph."}]'
{"counts":{"created":0,"unchanged":0,"updated":2},"generated":[],"missing":[]}
```

## Finish, and print the record

The interview is over when nothing is open. The second command prints nothing:

```console
$ receptacle r sync --backlinks part-of --depth 9 -f tsv --select status,title
sync		Offline sync for the notes app
q-conflict	answered	What happens when two devices edit the same note?
q-history	moot	Do we keep every past version?
q-storage	answered	Where does the device keep unsynced edits?
q-paragraph-id	answered	How is a paragraph identified across edits?
$ receptacle r sync --backlinks part-of --depth 9 status=open -f tsv
$ receptacle r sync --backlinks part-of --depth 9
## Offline sync for the notes app

Notes must be editable offline and merge when the device reconnects.

## What happens when two devices edit the same note?

Merge per paragraph. Keep both versions of a paragraph that both sides changed.

Why: losing text silently is the one thing users do not forgive.

Rejected: last write wins (loses text); a manual merge screen (too much work for a note).

## Do we keep every past version?

Not needed: the per-paragraph merge never discards text.

## Where does the device keep unsynced edits?

An append-only log in SQLite.

## How is a paragraph identified across edits?

A random id stored in the paragraph.
```

Receptacle does not choose the next question, and it does not stop an agent from
answering for you. The prompt does that.

---

An entity is a JSON object, and a field that holds `{"rec_id": ...}` is a link to
another entity. `-c` keeps a write's reply short. The test suite runs every command
on this page, from an empty directory. Every command and flag is in the
[CLI reference](../cli.md).
