# IMP-029: An entity's file name says nothing about which entity it holds

Split from IMP-003, cluster 3, on 2026-12-31, when the rest of that item was finished.

A store is meant to be readable on disk, but each entity's file is named by a generated
internal uid:

```text
.receptacle/4l7RMumw7ImGSehz1jxFT.json     holds entity "a"
```

So `ls` and `git log` do not say which entity changed. The only map is `index.json`.

## Evidence

- `finding-receptacle-10` in the first-use store: opaque names undercut the
  inspectability that justifies one file per entity.
- Usage sample (RFC-001): metanoia agents searched `.receptacle/` with `rg` for an id to
  find its file, at least five times.

## What a cure has to answer

IMP-003 suggested a sanitised id as the name, with a generated uid where the id is
unsafe. Not designed. It would have to settle:

- Ids are opaque and case-sensitive. Two that differ only by case, or that sanitise to the
  same text, need different files, including on a file system that ignores case.
- `lock`, `index.json` and the journal's file names are taken, and an id can be longer
  than a file name may be.
- A path stays the same until its entity is deleted, as the brief requires, so existing
  files would keep their names. A store would then hold both kinds.
- `docs/store-format.md` says the name is a generated uid, so STD-001 applies, and
  STD-002 if any rule about a valid name tightens.

## Agreed design, 2026-12-31 (DEC-062), to be built without a slice

This section stands in for design and plan.

A new entity's file is `<rec_id>.json` when the id is plain, and `<uid>.json`, as now, when
it is not.

### Rules

- **Plain** means 1 to 100 characters, all ASCII letters, digits, `_`, `-` or `.`, and the
  first a letter, digit or `_`. So no hidden files, no separators, and room under a 255-byte
  file name limit for `.json.tmp`.
- **A name already in use falls back to a uid.** In use means mapped by the index, chosen
  earlier in the batch, reserved by the store (`index.json`, `manifest.json`), or present in
  the directory. Names are compared ignoring ASCII case on every platform, so a store cloned
  from Linux to macOS holds no two files that collide there.
- **A path is stable until its entity is deleted**, as now. The index stays the only map: a
  reader never derives a path from an id.

### No format change

The index already accepts any safe basename, on read and on write. Checked on 0.6.2: a store
with its files and index renamed this way loads, updates and deletes. So `format_version`
stays 3, older binaries read new stores, and STD-002 does not apply, because no rule about
stored validity tightens. `docs/store-format.md` and the brief both say the name is a
generated uid independent of the public id. Both must change, and STD-001 applies.

### Where it lands

`translate` and `fresh_basename` in `src/store/journal.rs`: the id is tried first, then uids.

### Stores that already exist

A one-off script beside `scripts/convert-smut-store` renames an existing store's files by
the same rules and rewrites the index, under the store's lock. Without it, the 210 entities
in metanoia, where the need was seen, would keep their names. An interruption must leave a
store that receptacle still accepts. David runs it on metanoia and vigil; the build tests it
on copies.

Not chosen: renaming a file when its entity next changes, which gives up stable paths, and
leaving existing files alone.

### Evidence

metanoia (210 entities) and vigil (3) both have their store in git, so the name shows in
every diff and log. All 213 ids are plain, the longest is 34 characters, and none differ
only by case.

### Done when

- Tests cover a plain id, each way an id is not plain, both sides of the length limit, an id
  whose name is reserved (`index`, `INDEX`, `manifest`), two ids that differ only by case in
  one batch and in two, a name another entity's uid file already holds, a file present but
  not indexed, delete then declare again, and an update leaving the path alone.
- A store with generated names still loads, and an update keeps those names.
- `docs/store-format.md` and the brief say how a name is chosen, that a reader must use the
  index, and that ids appear in paths. The store-format doc names the script.
- The script is run on copies of real stores: every entity reads back the same before and
  after, and a second run changes nothing.
- Existing tests pass unedited, except pins that say a new entity's file name is a uid.
- `just check` is clean and IMP-029 is resolved.

## Built, 2026-12-31

- Naming: `new_basename`, `is_plain` and `is_free` in `src/store/journal.rs`.
- Script: `scripts/rename-entity-files`. It stages the renames as a `journal.commit/` under
  the lock, and `receptacle` replays it. The alternative, a complete store swapped into
  place, would replace the `lock` inode while a command waits on it.
- A name that another entity's file holds is not taken, so two files that hold each other's
  names stay as they are. A chain of such names is renamed over several batches.
- Checked on copies of metanoia (210 renamed) and vigil (3 renamed), with this build and
  with 0.6.2: every entity's bytes, `get` and `census` are the same before and after, the
  `lock` inode is the same, and a second run changes nothing. The script was killed before
  each of its durable steps on vigil, and at 11 sampled steps on metanoia. The next command
  recovered the store every time, to all old names or all new ones. There is no automated
  test of the script, as with `convert-smut-store`.
- Not run on the original stores. David does that.
