# ISS-008: The flake's source fileset omits docs/, which tests/readme_example.rs embeds

<!-- Backlog item body — context, detail, links. The structured, queried fields
     live in the sister `backlog-NNN.toml`; this prose is free-form and is never
     structurally parsed (the storage rule). -->

Found by reading while planning SL-013; not run.

`crateSrc` in `flake.nix` lists `Cargo.toml`, `Cargo.lock`, `README.md`, `src` and
`tests`. `tests/readme_example.rs` does `include_str!("../docs/cli.md")`, and the
package keeps `doCheck` on, so its test build should fail to compile. Adding
`./docs` to the fileset should fix it. Confirm with `nix build` first.
