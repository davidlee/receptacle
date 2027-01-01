# IMP-039: The conventions listing is hard to read: unlabelled fields, a binary path no one can open, and no next step

<!-- Backlog item body — context, detail, links. The structured, queried fields
     live in the sister `backlog-NNN.toml`; this prose is free-form and is never
     structurally parsed (the storage rule). -->

Raised by David on 2027-01-01, after IMP-038. With no local set, the listing
is one row, and he could not tell what it was for:

```
$ receptacle conventions
hygiene  binary  general structure and relations  conventions/hygiene.md
```

His reading: "only hygiene is a valid subcommand". The row is a set's name,
its layer, its summary and its path, and `hygiene` is an operand, not a
subcommand. Nothing printed says so.

## Faults

1. **The fields have no labels.** Four fields, two spaces apart, and no header.
2. **A `binary` row's path is not a file.** `conventions/hygiene.md` is the
   leaf the bytes are embedded under. A reader cannot open it.
3. **No next step.** The listing does not say that
   `receptacle conventions NAME` prints a set, or that a local set can be added
   (the guide's Conventions section now says where, IMP-038).

## Constraints

- The listing is one row per file, in the loader's order, and tests in
  `tests/conventions.rs` compare whole rows. A header or a footer changes that
  contract; check whether anything parses the listing before changing stdout.
  Stderr, or `conventions --help`, may be the better place for the hint.
- `project` and `user` rows print a real path, and shadowed and failed rows
  use the third field. Those cases work and should keep working.

## Neighbours

- IMP-032: the onboarding page points at the conventions.
- IMP-038: the guide says how to write a local set.

Size: one agent session or less. No slice.

## Outcome (2027-01-01)

Built without a slice, in one session. The listing now reads:

```
NAME     LAYER   SUMMARY                          FILE
hygiene  binary  general structure and relations  built in

Print a set:       receptacle conventions NAME
How to add a set:  receptacle learn conventions
```

- **Labels.** A header, and columns aligned to the widest field. Row order, field
  order, and the `shadowed`, `did not load: …` and `-` texts are unchanged.
- **File.** A binary row prints `built in`. Project and user rows still print
  their path.
- **Next step.** Two commands follow the rows, on stdout, so that a reader who
  sees only the listing sees them.

**Parsers of the listing.** A search of this repository and `~/dev` found none
outside `tests/conventions.rs`. Scripts elsewhere were not checked; one that
reads the first line as a row would now read the header.

**Known cost.** A long `did not load` reason widens the SUMMARY column for every
row.

**Tests.** `tests/conventions.rs` reads rows through one helper, `rows`, so only
one integration test pins the exact layout. `docs/cli.md` describes the columns.
`just check` passes.
