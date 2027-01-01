# Keep a review ledger

An adversarial review is only useful if every finding gets an answer and every
answer gets checked. The ledger is one review entity and one entity per finding.
Each finding moves between two people:

```
            author answers            reviewer checks
   open ───────────────────▶ answered ───────────────▶ verified
                                ▲  │
                 author answers │  │ reviewer disagrees
                                │  ▼
                              contested
```

The reviewer owns a finding's `severity`, `title` and `body`, and the moves to
`verified` and `contested`. The author owns `disposition` (`fix` or `decline`) and
the move to `answered`. Both add to `discussion`.

This is the shape of doctrine's review ledgers. Receptacle stores the ledger and
does not enforce who may change what: the prompt does that.

## Start the review

Paste this to the reviewing agent, with your own target in the first line:

```text
Review src/retry.rs at commit 4c1d9e2 as an adversary. Your job is to find what
is wrong with it, not to approve it.

Keep the ledger in receptacle. Run `receptacle learn` first if you have not used
it. Do not edit the code under review.

1. Declare one entity of type "review" with status "in-progress". Name the
   target, the commit, the reviewer and the author in its body.
2. Declare each finding as an entity of type "finding" with status "open" and
   `part-of` pointing at the review. Give it a `severity` of "blocker", "major"
   or "minor", a title that states the defect, and a body that gives the
   evidence: file and line, and the input or state that makes it fail. Check
   each finding against the code before you raise it. Raise no finding you
   cannot show.
3. Tell me when your pass is done. The author then answers each finding.
4. List what the author has answered:
   receptacle r <review> --backlinks part-of status=answered -f tsv --select severity,disposition,title
   Read each answer with: receptacle get <finding> --field discussion
5. Check each answer against the code itself, not against the author's
   description. If it holds, set the finding's status to "verified". A declined
   finding can be verified too, when the reason is sound. If it does not hold,
   set the status to "contested" and append your reason to `discussion`,
   starting with "Reviewer:".
6. Never set `disposition`, and never set a status to "answered". Those are the
   author's.
7. The review is finished when this prints nothing:
   receptacle r <review> --backlinks part-of status=open,answered,contested -f tsv
   Then set the review's status to "concluded".
```

The rest of this page is what the reviewer and the author then do.

## Raise the findings

```console
$ receptacle declare -c '[{"rec_id":"rv-retry","type":"review","status":"in-progress","title":"Review: the retry wrapper","body":"Target: src/retry.rs at commit 4c1d9e2. Reviewer: Claude. Author: Sam."},{"rec_id":"f-storm","type":"finding","severity":"blocker","status":"open","title":"Retries have no backoff, so an outage becomes a retry storm","body":"src/retry.rs:41 loops with no delay. 200 clients retry at once when the API returns 503.","part-of":{"rec_id":"rv-retry"}},{"rec_id":"f-post","type":"finding","severity":"major","status":"open","title":"POST requests are retried, so a payment can be sent twice","body":"src/retry.rs:28 retries every method. No idempotency key is sent.","part-of":{"rec_id":"rv-retry"}},{"rec_id":"f-name","type":"finding","severity":"minor","status":"open","title":"max_tries counts retries, not tries","body":"src/retry.rs:12. max_tries=3 makes four requests.","part-of":{"rec_id":"rv-retry"}}]'
{"counts":{"created":4,"unchanged":0,"updated":0},"generated":[],"missing":[]}
```

## Author: list what needs an answer

```console
$ receptacle r rv-retry --backlinks part-of status=open,contested -f tsv --select severity,status,title
f-name	minor	open	max_tries counts retries, not tries
f-post	major	open	POST requests are retried, so a payment can be sent twice
f-storm	blocker	open	Retries have no backoff, so an outage becomes a retry storm
```

`receptacle r f-storm` prints one finding with its evidence.

## Author: answer each finding

Set the disposition, then say what was done or why not:

```console
$ receptacle declare -c '[{"rec_id":"f-storm","status":"answered","disposition":"fix"},{"rec_id":"f-post","status":"answered","disposition":"decline"},{"rec_id":"f-name","status":"answered","disposition":"decline"}]'
{"counts":{"created":0,"unchanged":0,"updated":3},"generated":[],"missing":[]}
$ receptacle append f-storm discussion -c 'Author: added exponential backoff with jitter in 7be02aa.'
{"counts":{"created":0,"unchanged":0,"updated":1},"generated":[],"missing":[]}
$ receptacle append f-post discussion -c 'Author: every caller today is a GET.'
{"counts":{"created":0,"unchanged":0,"updated":1},"generated":[],"missing":[]}
$ receptacle append f-name discussion -c 'Author: a rename breaks deployed config files. The doc comment now says it counts retries.'
{"counts":{"created":0,"unchanged":0,"updated":1},"generated":[],"missing":[]}
```

## Reviewer: check the answers

```console
$ receptacle r rv-retry --backlinks part-of status=answered -f tsv --select severity,disposition,title
f-name	minor	decline	max_tries counts retries, not tries
f-post	major	decline	POST requests are retried, so a payment can be sent twice
f-storm	blocker	fix	Retries have no backoff, so an outage becomes a retry storm
```

The fix holds, and one decline is sound. The other is not, so it goes back with
a reason:

```console
$ receptacle declare -c '[{"rec_id":"f-storm","status":"verified"},{"rec_id":"f-name","status":"verified"},{"rec_id":"f-post","status":"contested"}]'
{"counts":{"created":0,"unchanged":0,"updated":3},"generated":[],"missing":[]}
$ receptacle append f-post discussion -c 'Reviewer: the wrapper is public and nothing stops a POST. billing/client.rs:88 adds one next sprint.'
{"counts":{"created":0,"unchanged":0,"updated":1},"generated":[],"missing":[]}
```

## Read the exchange on one finding

```console
$ receptacle get f-post --field discussion
Author: every caller today is a GET.

Reviewer: the wrapper is public and nothing stops a POST. billing/client.rs:88 adds one next sprint.
```

## Settle a contested finding

The author answers again, and the reviewer checks again:

```console
$ receptacle declare -c '{"rec_id":"f-post","status":"answered","disposition":"fix"}'
{"counts":{"created":0,"unchanged":0,"updated":1},"generated":[],"missing":[]}
$ receptacle append f-post discussion -c 'Author: agreed. Only GET, HEAD and PUT are retried as of 9d3f1c0.'
{"counts":{"created":0,"unchanged":0,"updated":1},"generated":[],"missing":[]}
$ receptacle declare -c '{"rec_id":"f-post","status":"verified"}'
{"counts":{"created":0,"unchanged":0,"updated":1},"generated":[],"missing":[]}
```

## Conclude, and print the ledger

The review is finished when nothing is outstanding. The first command prints
nothing:

```console
$ receptacle r rv-retry --backlinks part-of status=open,answered,contested -f tsv
$ receptacle declare -c '{"rec_id":"rv-retry","status":"concluded"}'
{"counts":{"created":0,"unchanged":0,"updated":1},"generated":[],"missing":[]}
$ receptacle r rv-retry --backlinks part-of type=finding --order severity -f tsv --select severity,status,disposition,title
f-storm	blocker	verified	fix	Retries have no backoff, so an outage becomes a retry storm
f-post	major	verified	fix	POST requests are retried, so a payment can be sent twice
f-name	minor	verified	decline	max_tries counts retries, not tries
```

`--order severity` sorts by the word, and `blocker`, `major`, `minor` happen to
sort in the right order.

---

An entity is a JSON object, and a field that holds `{"rec_id": ...}` is a link to
another entity. `-c` keeps a write's reply short. The test suite runs every command
on this page, from an empty directory. Every command and flag is in the
[CLI reference](../cli.md).
