# ISS-009: The test harness can panic writing stdin to a binary that never reads it

<!-- Backlog item body — context, detail, links. The structured, queried fields
     live in the sister `backlog-NNN.toml`; this prose is free-form and is never
     structurally parsed (the storage rule). -->

`Scratch::run_in` in `tests/common/mod.rs` writes the stdin fixture with
`.expect("stdin accepts the fixture")`. A command that never reads stdin, such as
`receptacle r` with no words, may exit first, and the write then fails with a broken
pipe.

Observed once: `an_empty_r_line_renders_the_empty_specification` in
`tests/cli_contract.rs` failed in one feature run during an SL-013 PHASE-05 mutation
probe, and not in 30 reruns. The cause above is inferred from reading the harness;
the failure message was not kept.

Likely fix: tolerate `BrokenPipe` alone in that write.
