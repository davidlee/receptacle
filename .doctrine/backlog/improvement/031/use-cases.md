# Two candidate walkthroughs for IMP-031

**Compare alternatives against requirements** would make a standalone
walkthrough. It follows a link from inside an object. **Trace a finding
across a codebase** would extend [Record research findings](../../../../docs/use-cases/record-research-findings.md).
It gives the stronger reason to want the operator, since a source location
rarely needs an identity of its own.

Both examples are invented. [IMP-031](backlog-031.md) still needs a real
store and a question someone actually needed to answer. Run each example's
shell blocks in order in a fresh directory with Receptacle 0.6.5 and jq.
They compute the expected answers today. The JSON query blocks use the
proposed `$elemMatch` syntax.

## Compare alternatives against requirements

You're choosing a backup tool. Two candidates have each failed one check.
**Which candidates fail a mandatory requirement?**

Keep the requirements in one place so the team can revise priorities.
Keep the observations with each candidate. Each assessment names one
requirement, the result and the reason.

```sh
receptacle declare -c '[
  {"rec_id":"offline","type":"requirement","title":"Works offline","priority":"mandatory"},
  {"rec_id":"incremental","type":"requirement","title":"Incremental backups","priority":"optional"},
  {"rec_id":"a","type":"candidate","title":"Tool A","assessments":[
    {"requirement":{"rec_id":"offline"},"result":"fail","reason":"Requires an online licence check."},
    {"requirement":{"rec_id":"incremental"},"result":"pass","reason":"Copies changed blocks."}
  ]},
  {"rec_id":"b","type":"candidate","title":"Tool B","assessments":[
    {"requirement":{"rec_id":"offline"},"result":"pass","reason":"Restored a backup without a network."},
    {"requirement":{"rec_id":"incremental"},"result":"fail","reason":"Copies the entire volume each time."}
  ]},
  {"rec_id":"c","type":"candidate","title":"Tool C","assessments":[]}
]'
```

The proposed query picks one assessment, then follows its own
`requirement` reference. A walk starting at the candidate would use the
outer field name `assessments`.

```json
{
  "where": {
    "type": "candidate",
    "assessments": {
      "$elemMatch": {
        "result": "fail",
        "$some": {
          "follow": ["requirement"],
          "where": {"type": "requirement", "priority": "mandatory"}
        }
      }
    }
  },
  "select": []
}
```

Check the answer today by looking up each failed assessment's target.

```sh
failed_mandatory() {
  receptacle query '{}' | jq -e '
    if .truncated then error("incomplete store") else .objects end
    | INDEX(.[]; .rec_id) as $by_id
    | [.[] | select(.type == "candidate")
       | select(any(.assessments[];
           .result == "fail" and
           ($by_id[.requirement.rec_id] |
            .type == "requirement" and .priority == "mandatory")))
       | .rec_id]'
}
failed_mandatory
```

Expect `["a"]`. B has both a failure and a mandatory requirement, but they
belong to different assessments. C has no recorded failure. Its absence
from the result tells us nothing about whether it passes.

Now the backup window shrinks. Incremental backups become mandatory.

```sh
receptacle declare -c '{"rec_id":"incremental","priority":"mandatory"}'
failed_mandatory
```

Expect `["a","b"]`. Only the requirement changed. Neither candidate needed
a new assessment.

This tests how the operator binds a result to a linked requirement. If you
also need to start at a requirement and find failures via incoming links,
give each assessment an identity. That model already supports both
directions with nested `$some`. IMP-031 cannot qualify incoming links.

## Trace a finding across a codebase

A subagent traces a retry through a caller and an implementation. Instead
of the existing walkthrough's single location per finding, record every
site supporting the claim. Rechecking the caller can leave the
implementation unchecked.

Before refactoring `src/retry.rs`, ask **which findings cite an implementation
in this file last checked at a different commit from HEAD?** Here HEAD is
`4c1d9e2`. A different SHA gives a reason to recheck the evidence. The code
itself may be unchanged.

```sh
receptacle declare -c '[
  {"rec_id":"f1","type":"finding","title":"Each retry gets the full timeout","evidence":[
    {"file":"src/http/client.rs","function":"Client::send","line":42,"role":"caller","sha":"4c1d9e2"},
    {"file":"src/retry.rs","function":"with_retry","line":28,"role":"implementation","sha":"9d3f1c0"}
  ]},
  {"rec_id":"f2","type":"finding","title":"The limit includes the first attempt","evidence":[
    {"file":"src/retry.rs","line":31,"role":"implementation","sha":"4c1d9e2"},
    {"file":"src/config.rs","line":7,"role":"implementation","sha":"9d3f1c0"}
  ]},
  {"rec_id":"f3","type":"finding","title":"Backoff adds jitter","evidence":[
    {"file":"src/retry.rs","line":50,"role":"caller","sha":"9d3f1c0"},
    {"file":"src/backoff.rs","line":12,"role":"implementation","sha":"9d3f1c0"}
  ]},
  {"rec_id":"f4","type":"finding","title":"Cancellation interrupts both retry paths","evidence":[
    {"file":"src/retry.rs","line":35,"role":"implementation","sha":"4c1d9e2"},
    {"file":"src/retry.rs","line":78,"role":"implementation","sha":"9d3f1c0"}
  ]},
  {"rec_id":"f5","type":"finding","title":"Retries share a connection pool","evidence":[]}
]'
```

The proposed query tests all three conditions on one location.

```json
{
  "where": {
    "type": "finding",
    "evidence": {
      "$elemMatch": {
        "file": "src/retry.rs",
        "role": "implementation",
        "sha": {"$ne": "4c1d9e2"}
      }
    }
  },
  "select": []
}
```

Check it today with the same three tests inside one `any`. The explicit
presence check preserves Receptacle's rule that `$ne` fails on a missing field.

```sh
receptacle query '{"where":{"type":"finding"},"select":["evidence"]}' |
  jq -e '
    if .truncated then error("incomplete findings") else .objects end
    | [.[] | select(any(.evidence[];
        .file == "src/retry.rs" and .role == "implementation" and
        has("sha") and .sha != "4c1d9e2"))
       | .rec_id]'
```

Expect `["f1","f4"]`.

| Finding | Why |
| --- | --- |
| f1 | The implementation in the selected file needs rechecking. |
| f2 | Only the other file has a different SHA. |
| f3 | The selected file contains the caller. The implementation is elsewhere. |
| f4 | One of the two implementation sites still needs rechecking. |
| f5 | There is no location to test. |

Recheck the matching locations and write each finding's complete revised
`evidence` list. Declaring an array replaces it, so preserve the other sites.
