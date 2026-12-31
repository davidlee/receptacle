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

## Proposed design, 2026-12-31 (not agreed)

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

### Open: stores that already exist

New names alone do nothing for the 210 entities in metanoia, where the need was seen.

1. **A one-off script beside `scripts/convert-smut-store`** (recommended). It renames the
   files and rewrites the index under the store's lock. receptacle gains no code for it.
2. Rename a file when its entity next changes. The journal can already put one name and
   remove another in one commit, but the brief's rule of a stable path goes.
3. Leave existing files as they are.

### Evidence

metanoia (210 entities) and vigil (3) both have their store in git, so the name shows in
every diff and log. All 213 ids are plain, the longest is 34 characters, and none differ
only by case.
