# Hand work over between sessions

One entity holds the task. Its open threads point at it with `part-of`, and its
`notes` field grows as the work moves.

## Record the task and its threads

```console
$ receptacle declare -c '[{"rec_id":"parser","type":"task","status":"open","title":"Rewrite the parser","body":"Goal: one pass, no backtracking."},{"rec_id":"t-errors","type":"thread","status":"open","title":"Error messages lose the line number","part-of":{"rec_id":"parser"}},{"rec_id":"t-bench","type":"thread","status":"done","title":"Benchmark against the old parser","part-of":{"rec_id":"parser"}}]'
{"counts":{"created":3,"unchanged":0,"updated":0},"generated":[],"missing":[]}
```

## Leave notes as you go

`append` adds to the end of a field. It never overwrites what is there.

```console
$ receptacle append parser notes -c 'Lexer is done. Tests pass.'
{"counts":{"created":0,"unchanged":0,"updated":1},"generated":[],"missing":[]}
$ receptacle append parser notes -c 'Next: string escapes. Start in src/lex.rs.'
{"counts":{"created":0,"unchanged":0,"updated":1},"generated":[],"missing":[]}
```

## Pick the work up

The next session reads the notes, then lists what is open under the task:

```console
$ receptacle get parser --field notes
Lexer is done. Tests pass.

Next: string escapes. Start in src/lex.rs.
$ receptacle r parser --backlinks part-of status=open -f tsv
parser	Rewrite the parser
t-errors	Error messages lose the line number
```

## Close a thread

```console
$ receptacle declare -c '{"rec_id":"t-errors","status":"done"}'
{"counts":{"created":0,"unchanged":0,"updated":1},"generated":[],"missing":[]}
$ receptacle r parser --backlinks part-of -f tsv --select status,title
parser	open	Rewrite the parser
t-bench	done	Benchmark against the old parser
t-errors	done	Error messages lose the line number
```

---

An entity is a JSON object, and a field that holds `{"rec_id": ...}` is a link to
another entity. `-c` keeps a write's reply short. The test suite runs every command
on this page, from an empty directory. Every command and flag is in the
[CLI reference](../cli.md).
