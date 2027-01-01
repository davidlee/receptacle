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

## Outcome (2027-01-01)

Built without a slice, in one session.

**Authoring a local set.** The Conventions section of the guide now gives the
two directories (`REPOSITORY/.config/receptacle/conventions/NAME.md` and
`CONFIG_HOME/receptacle/conventions/NAME.md`), how each root is found, and the
frontmatter rules: none is required, `summary` and `version` are read, `title`,
`name`, `id` and `type` are refused, other keys are ignored. It prints one
example set, `team.md`. The example is the constants `EXAMPLE_SET` and
`EXAMPLE_SET_PATH` in `src/learn.rs`.

**Cuts to the hygiene set.** Rule 7 keeps the `retracted` / `superseded`
distinction and loses the passage about the store the release was built from.
The `epistemic-records` announcement is removed; the work stays on IMP-004.

**Citation advice.** David chose the first wording on 2027-01-01, and let the
reviewer agree the changes that followed. The set no longer says to give a
citation its own `rec_id` when confidence varies by claim. It says an embedded
citation in each claim records that, and that a citation becomes an entity
when something else must refer to it, or when a query must return the
citations themselves. The warnings about a shared citation and about deleting
a claim remain.

**Tests.** `tests/conventions.rs` takes the example from the guide's printed
text, writes it to the path the guide names, loads it by name and checks its
listing row. A unit test in `src/learn.rs` pins
the sentences that state the directories and the frontmatter rules.

**Version (IMP-017).** No bump. The shipped set takes the crate's version, and
0.7.0 is tagged. The set's text had already changed after that tag (IMP-032),
so a copy seeded from a build of `main` carries `0.7.0` with newer text until
the next release raises the crate version. IMP-017 owns the comparison.

**Word count of `learn all`:** 7,377 before, 7,589 after.

## Review (2027-01-01)

A Codex session (`receptacle.9`) reviewed commit 592e2eb by reading the source;
it ran no tests. No blockers, three findings.

- **Medium, fixed.** The guide prints the example indented, and a copied indent
  or CRLF endings make the frontmatter part of the body without an error. The
  guide now says so. The test had compared lines one by one and loaded a
  constant; it now extracts the printed block and loads those bytes.
- **Low, fixed.** The rule for when a link needs its own entity overstated: from
  a known target, `backlinks` with `$elemMatch` already finds the owners of
  embedded links. The test is now "return the link itself in a query". Wording
  agreed with the reviewer. The query the reviewer described was not run.
- **Low, partly taken.** The guide now says a dotfile or a file without `.md` is
  not read. Left out as too fine for the guide: keys are one word, and `.git`
  must be a file or a directory.

`learn all` is 7,634 words after the fixes.
