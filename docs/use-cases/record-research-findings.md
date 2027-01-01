# Record research findings

A subagent that explores a codebase usually hands back prose, and the prose is
wrong in places you cannot see. Have it record each claim as a finding that says
where the evidence is: the file, the function, the line, and the commit it was
read at. Then a claim can be checked, and you can tell when it has gone stale.

```
r-timeouts ◀──part-of── f-default   src/http/client.rs:42   Client::new    4c1d9e2
           ◀──part-of── f-retry     src/retry.rs:28         with_retry     4c1d9e2
           ◀──part-of── f-override  src/config.rs:7         load           9d3f1c0
```

## Brief the subagent

Give this to the research agent, with your own question in the first line:

```text
Research this question in the codebase: where are HTTP timeouts set, and what
overrides them?

Record what you find in receptacle. Run `receptacle learn` first if you have not
used it. Do not change any code.

1. Declare one entity of type "research" whose title is the question.
2. Declare each thing you find as an entity of type "finding", with `part-of`
   pointing at the research entity. One finding is one claim about one place
   in the code:
   - title: the claim, as one sentence
   - body: what the code there does, in your own words
   - file: the path from the repository root
   - function: the enclosing function or type
   - line: the line number, as a number
   - sha: the output of `git rev-parse --short HEAD` when you read it
3. Record only what you read in the file yourself. If you infer something and
   did not see it, say "inferred" in the body.
4. When you are done, print the list and stop:
   receptacle r <research> --backlinks part-of -f tsv --select file,line,function,title
```

The rest of this page is what that leaves in the store, and how to use it.

## What the subagent records

```console
$ receptacle declare -c '[{"rec_id":"r-timeouts","type":"research","title":"Where are HTTP timeouts set, and what overrides them?"},{"rec_id":"f-default","type":"finding","title":"The default timeout is 30 seconds","body":"The constructor sets it when the caller gives none.","file":"src/http/client.rs","function":"Client::new","line":42,"sha":"4c1d9e2","part-of":{"rec_id":"r-timeouts"}},{"rec_id":"f-retry","type":"finding","title":"Each retry gets the full timeout again","body":"The timer starts inside the loop, so three tries can take 90 seconds.","file":"src/retry.rs","function":"with_retry","line":28,"sha":"4c1d9e2","part-of":{"rec_id":"r-timeouts"}},{"rec_id":"f-override","type":"finding","title":"HTTP_TIMEOUT_SECS overrides the default","body":"Read once at startup. A value that is not a number is ignored without a warning.","file":"src/config.rs","function":"load","line":7,"sha":"9d3f1c0","part-of":{"rec_id":"r-timeouts"}}]'
{"counts":{"created":4,"unchanged":0,"updated":0},"generated":[],"missing":[]}
```

## Read the findings for a question

```console
$ receptacle r r-timeouts --backlinks part-of -f tsv --select file,line,function,title
r-timeouts				Where are HTTP timeouts set, and what overrides them?
f-default	src/http/client.rs	42	Client::new	The default timeout is 30 seconds
f-override	src/config.rs	7	load	HTTP_TIMEOUT_SECS overrides the default
f-retry	src/retry.rs	28	with_retry	Each retry gets the full timeout again
```

## Read one finding in full

`-s` shows every field under the text:

```console
$ receptacle r f-retry -s
## Each retry gets the full timeout again

The timer starts inside the loop, so three tries can take 90 seconds.

- **file:** src/retry.rs
- **function:** with_retry
- **line:** 28
- **part\-of:** r-timeouts
- **sha:** 4c1d9e2
- **type:** finding
```

## Find everything known about a file

Before you change a file, list what has been recorded about it:

```console
$ receptacle r file=src/retry.rs -f tsv --select line,function,sha,title
f-retry	28	with_retry	4c1d9e2	Each retry gets the full timeout again
```

## Find what was not checked at the current commit

If `HEAD` is `4c1d9e2`, every finding with another `sha` was read from older
code:

```console
$ receptacle r type=finding sha!=4c1d9e2 -f tsv --select sha,file,line,title
f-override	9d3f1c0	src/config.rs	7	HTTP_TIMEOUT_SECS overrides the default
```

A `sha` made only of digits reads as a number in this short form and will not
match. Use the JSON form after `-j` for one of those.

## Check a finding again

Read the code at the place the finding names. If the claim still holds, record
where it is now and the commit you checked it at:

```console
$ receptacle declare -c '{"rec_id":"f-override","line":11,"sha":"4c1d9e2"}'
{"counts":{"created":0,"unchanged":0,"updated":1},"generated":[],"missing":[]}
$ receptacle r type=finding sha!=4c1d9e2 -f tsv --select sha,file,line,title
```

The second command prints nothing: every finding is now checked at this commit.
If the claim no longer holds, delete the finding with `receptacle delete`, or
give it a `status` of `retracted` to keep the record.

A claim that rests on several places needs a list of them:
[Trace a finding across a codebase](trace-a-finding.md).

---

An entity is a JSON object, and a field that holds `{"rec_id": ...}` is a link to
another entity. `-c` keeps a write's reply short. The test suite runs every command
on this page, from an empty directory. Every command and flag is in the
[CLI reference](../cli.md).
