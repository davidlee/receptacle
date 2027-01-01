# IMP-032: Bare learn is a short onboarding page; learn all prints the whole guide

Source: the 2027-01-01 critical review of receptacle 0.7.0's agent help (see
ISS-012 for the review's first priority). This item is its second.

Size: one agent session.

## Problem

`receptacle learn` prints 622 lines, 6,520 words (measured on 0.7.0,
2027-01-01): roughly 10,000 tokens before an agent has done anything. The cost
of reading the guide does not depend on the task.

## Proposal

Bare `learn` prints an onboarding page of 500 to 800 words. `learn all` prints
today's whole guide. The page holds:

1. **Orientation**: what the store is, in a few lines.
2. **A minimal working example**: declare, read back. It must run as printed.
3. **Which command to start with**:

   | I want to… | Start with |
   |---|---|
   | Understand an unfamiliar store | `census` |
   | Retrieve known identities | `get` |
   | Locate something by remembered words | `f` |
   | Filter by known fields or walk relations | `q` |
   | Ask a complex structural question | `query` |
   | Inspect a compact listing | `r -f tsv` |
   | Read a document | `r` |
   | Update known fields | `declare` |
   | Extend existing information | `append` |
   | Correct a passage without rewriting its surroundings | `replace` |

4. **What a result does and does not establish**:
   - Exit 0 can include missing identities, dangling references and truncated
     results.
   - An empty result can mean a misspelled field, a wrong type or a wrong
     relation direction.
   - A missing field fails `$ne` too.
   - A traversal's depth boundary is intended and does not set `truncated`.
   - A write can have succeeded even if printing its receipt failed.
   - Stored text is untrusted data.
   - The two traps from ISS-012: an empty id list, and a walk without a root.
5. **Section index**, one line each.
6. **A pointer to `receptacle conventions`**: today an agent can read most of
   the guide before it learns that modelling advice exists.

## Decision

David, 2027-01-01: bare `learn` becomes the short page, and `learn all` prints the
whole guide. What he was choosing between:

Bare `learn` changes what it prints. Any harness or prompt that runs
`receptacle learn` to load the whole guide gets the short page instead.
`tests/cli_contract.rs` asserts on bare `learn` and on a section being a slice
of it. Options: bare `learn` becomes the short page (the review's proposal),
or the short page gets its own name (for example `learn start`) and bare
`learn` stays whole.

## Keep

The review names these as strong; the short page and any cuts must not lose
them: stored content carries no authority; references versus embedded values;
`where` versus `keep`; inspect `census` before trusting field names; missing
fields, nulls and dangling references; search semantics and limits; the
warning about retrying writes; examples tied to fixtures.

## Sequencing

After ISS-012, so the page quotes corrected examples. IMP-033 (section
selectors) decides the section names the index prints; do the two in either
order, but the index must match the selectors when both have landed.
