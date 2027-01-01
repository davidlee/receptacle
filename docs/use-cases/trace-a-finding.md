# Trace a finding across a codebase

Some claims about code rest on several places: a caller, and the function that does
the work. If the finding names only one of them, you can check the caller again and
miss that the implementation has changed. Record every place, each with the commit it
was read at, and ask which ones to check again.

To record findings that each rest on one place, and for a brief to give a subagent,
start with [Record research findings](record-research-findings.md).

## Record every place

`evidence` is a list of plain objects, one per place. A place has no `rec_id`, because
nothing else refers to it: it belongs to its finding.

```console
$ receptacle declare -c '[
  {"rec_id":"f1","type":"finding","title":"Each retry gets the full timeout","evidence":[
    {"file":"src/http/client.rs","line":42,"role":"caller","sha":"4c1d9e2"},
    {"file":"src/retry.rs","line":28,"role":"implementation","sha":"9d3f1c0"}]},
  {"rec_id":"f2","type":"finding","title":"The limit includes the first attempt","evidence":[
    {"file":"src/retry.rs","line":31,"role":"implementation","sha":"4c1d9e2"},
    {"file":"src/config.rs","line":7,"role":"implementation","sha":"9d3f1c0"}]},
  {"rec_id":"f3","type":"finding","title":"Backoff adds jitter","evidence":[
    {"file":"src/retry.rs","line":50,"role":"caller","sha":"9d3f1c0"},
    {"file":"src/backoff.rs","line":12,"role":"implementation","sha":"9d3f1c0"}]},
  {"rec_id":"f4","type":"finding","title":"Cancellation interrupts both retry paths","evidence":[
    {"file":"src/retry.rs","line":35,"role":"implementation","sha":"4c1d9e2"},
    {"file":"src/retry.rs","line":78,"role":"implementation","sha":"9d3f1c0"}]}
]'
{"counts":{"created":4,"unchanged":0,"updated":0},"generated":[],"missing":[]}
```

## Find what to check before a change

You are about to change `src/retry.rs`, and `HEAD` is `4c1d9e2`. Which findings cite an
implementation in that file that was last read at another commit?

```console
$ receptacle r -f tsv -j '{"where":{"type":"finding","evidence":{"$elemMatch":{"file":"src/retry.rs","role":"implementation","sha":{"$ne":"4c1d9e2"}}}}}'
f1	Each retry gets the full timeout
f4	Cancellation interrupts both retry paths
```

`$elemMatch` holds when one place meets all three conditions.

| finding | why it is listed, or not |
| --- | --- |
| f1 | its implementation in the file was read at another commit |
| f2 | its place in the file is current; only `src/config.rs` is not |
| f3 | its place in the file is a caller; the implementation is elsewhere |
| f4 | one of its two implementations in the file was read at another commit |

Another `sha` is a reason to look again. The code there may not have changed.

A place with no `sha` is not listed, because `$ne` needs the field to be there. So
record the commit for every place.

## Check a place again

The answer names the finding, not the place. Read its list to see which place it was:

```console
$ receptacle get f1 --field evidence
[{"file":"src/http/client.rs","line":42,"role":"caller","sha":"4c1d9e2"},{"file":"src/retry.rs","line":28,"role":"implementation","sha":"9d3f1c0"}]
```

Read the code there. If the claim still holds, record the line and the commit.
Declaring a list replaces it, so write every place, including those that did not change:

```console
$ receptacle declare -c '[
  {"rec_id":"f1","evidence":[
    {"file":"src/http/client.rs","line":42,"role":"caller","sha":"4c1d9e2"},
    {"file":"src/retry.rs","line":33,"role":"implementation","sha":"4c1d9e2"}]},
  {"rec_id":"f4","evidence":[
    {"file":"src/retry.rs","line":35,"role":"implementation","sha":"4c1d9e2"},
    {"file":"src/retry.rs","line":83,"role":"implementation","sha":"4c1d9e2"}]}
]'
{"counts":{"created":0,"unchanged":0,"updated":2},"generated":[],"missing":[]}
$ receptacle r -f tsv -j '{"where":{"type":"finding","evidence":{"$elemMatch":{"file":"src/retry.rs","role":"implementation","sha":{"$ne":"4c1d9e2"}}}}}'
```

The second command prints nothing: every implementation recorded in that file has been
read at this commit.

---

The test suite runs every command on this page, from an empty directory. `$elemMatch` is
described in [Testing an embedded object](../cli.md#testing-an-embedded-object), and
every command and flag is in the [CLI reference](../cli.md).
