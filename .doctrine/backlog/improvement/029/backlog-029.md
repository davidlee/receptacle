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
