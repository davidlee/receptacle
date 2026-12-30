# ISS-010: Conventions tests fail when an ancestor of the temp directory holds a .git entry

`tests/conventions.rs` and one unit test in `src/conventions.rs` build their scratch
directories under the system temp directory. `project_root` walks up from there to the
nearest `.git`, so a `/tmp/.git` left by another process becomes the project root and the
tests fail.

Seen twice on 2026-12-30 during SL-013: eight tests in `tests/conventions.rs`, then one unit
test. Each failure named `/tmp/.git`. The entry came and went; a concurrent Codex sandbox is
the likely source, by inference.

Workaround: `TMPDIR=$(mktemp -d /var/tmp/gate.XXXXXX) just check`.

A fix would put a `.git` in each scratch root that expects none above it, or otherwise bound
the walk in the fixture.
