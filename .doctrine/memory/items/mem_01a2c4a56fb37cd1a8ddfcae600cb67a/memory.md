Seen 2026-12-30 on cargo 1.100.0-beta.7, after the 0.4.0 release was packaged.

`cargo build` and `cargo run` reported Fresh with newer files in `src/`, so
`target/debug/receptacle` lacked the new verb. `touch` did not help. The unit's dep-info named
`package/receptacle-0.4.0/src/main.rs`: it was tracking the packaged copy (that packaging's
verify build shared the unit is inferred from this, not traced in cargo).

- `cargo test` and `cargo clippy` recompiled correctly, so `just check` was sound.
- To run the binary by hand, set `CARGO_TARGET_DIR` to a scratch directory. The version
  bump to 0.4.1 also cleared it. `cargo clean -p receptacle` clears it too, until the next
  `cargo package` (reproduced and tested 2027-01-01).
- Symptom to recognise: `unknown command` for a verb whose tests pass.

Seen again 2027-01-01, after 0.7.0 was packaged. Touching the packaged copy, not `src/`, cleared it:
`touch target/package/receptacle-0.7.0/src/*.rs`, then `cargo build`.
