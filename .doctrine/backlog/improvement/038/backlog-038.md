# IMP-038: Conventions: how to author a local set, and cuts to the hygiene set

Source: the 2027-01-01 critical review of receptacle 0.7.0's agent help (see
ISS-012). This item is part of its sixth priority.

Size: one agent session, mostly text: `src/conventions/hygiene.md` (68 lines)
and the "Conventions" section of `src/learn.rs`.

The review calls the built-in hygiene set broadly good, and names its advice
on modelling relations, provenance, retraction and supersession as valuable.
Keep that.

## Changes

1. **Say how to author a local set.** The guide gives precedence (project,
   then user config home, then binary) and how to print a set. It does not
   give the directory, the file name or the required frontmatter. Add them,
   with one minimal set that loads, under test.
2. **Remove project autobiography.** The passage on what "the store this
   release is built from" got wrong. The retraction / supersession
   distinction stands without it.
3. **Remove the deferred `epistemic-records` announcement**
   (`src/conventions/hygiene.md` line 66). A set that does not ship does not
   help a user of this binary. The work itself stays on IMP-004.
4. **Reconsider the citation advice.** The set recommends giving a citation
   its own `rec_id` when confidence varies by claim. The reviewer's objection:
   an embedded citation owned by each claim already expresses that variation,
   and the set's preceding rule (independent identity, amendment, traversal)
   is the better test. This changes modelling advice: put the proposed wording
   to David before it lands.

Earlier discovery of the conventions (a pointer on the onboarding page) is
IMP-032's.

## Neighbours

- IMP-004: the `epistemic-records` set.
- IMP-011: the `type` discriminator is advice an author never sees.
- IMP-017: an installed conventions copy goes stale silently. Changing the
  shipped set's text makes installed copies stale; check whether the set's
  version must be bumped.
