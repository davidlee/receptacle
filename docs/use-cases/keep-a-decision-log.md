# Keep a decision log

Questions and decisions are entities. A decision points at the question it
answers, and at the decision it replaces.

## Record questions, then a decision

```console
$ receptacle declare -c '[{"rec_id":"q-auth","type":"question","status":"open","title":"Sessions or tokens?"},{"rec_id":"q-rate","type":"question","status":"open","title":"Do we rate-limit per user or per key?"}]'
{"counts":{"created":2,"unchanged":0,"updated":0},"generated":[],"missing":[]}
$ receptacle declare -c '[{"rec_id":"d-tokens","type":"decision","status":"accepted","title":"Use signed tokens","body":"No session store to run.","answers":{"rec_id":"q-auth"}},{"rec_id":"q-auth","status":"closed"}]'
{"counts":{"created":1,"unchanged":0,"updated":1},"generated":[],"missing":[]}
```

Declaring `q-auth` again changes only the field you name.

## List what is still open

```console
$ receptacle r type=question status=open -f tsv
q-rate	Do we rate-limit per user or per key?
```

## Read a decision with its question

```console
$ receptacle r d-tokens --follow answers
## Use signed tokens

No session store to run.

## Sessions or tokens?
```

## Replace a decision

Record the new decision, link it to the old one, and mark the old one:

```console
$ receptacle declare -c '[{"rec_id":"d-sessions","type":"decision","status":"accepted","title":"Use server sessions","body":"Tokens cannot be revoked.","answers":{"rec_id":"q-auth"},"supersedes":{"rec_id":"d-tokens"}},{"rec_id":"d-tokens","status":"superseded"}]'
{"counts":{"created":1,"unchanged":0,"updated":1},"generated":[],"missing":[]}
$ receptacle r type=decision status=accepted -f tsv
d-sessions	Use server sessions
```

## See the history of a question

```console
$ receptacle r q-auth --backlinks answers -f tsv --select status,title
q-auth	closed	Sessions or tokens?
d-sessions	accepted	Use server sessions
d-tokens	superseded	Use signed tokens
```

## Find the questions nobody has answered

This one needs the JSON form, after `-j`:

```console
$ receptacle r -f tsv -j '{"where":{"type":"question","$not":{"$some":{"backlinks":["answers"]}}}}'
q-rate	Do we rate-limit per user or per key?
```

## See what changed since a date

```console
$ receptacle r --since 2027-01-01 type=decision -f tsv --select status,title
d-sessions	accepted	Use server sessions
d-tokens	superseded	Use signed tokens
```

---

An entity is a JSON object, and a field that holds `{"rec_id": ...}` is a link to
another entity. `-c` keeps a write's reply short. The test suite runs every command
on this page, from an empty directory. Every command and flag is in the
[CLI reference](../cli.md).
