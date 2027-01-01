# IDE-012: Census: list the fields of embedded objects

`receptacle census` (the store survey) lists an entity's own fields and not those of an
object embedded in one. Since IMP-031, `$elemMatch` queries can test those fields, so their
names matter. `learn` and `docs/cli.md` state the exception.

David agreed on 2027-01-01 to record this and not to build it yet.

**Start when** a real store holds embedded objects and is too large to read whole. None is
known: the metanoia store, scanned for IMP-031, held no plain embedded object.

## For

- The guides promise that a name `census` does not list is not used. Embedded fields are
  the exception.
- A misspelled field inside `$elemMatch` answers empty at exit 0, and `census` is where the
  guides send a caller to check a name.
- Reading a few entities shows that a field exists. It cannot show that one does not.
- It would separate roles. In IMP-031's fresh-agent check, `census` counted five `evidence`
  references to sources, and one of them was a `reviewer`. `follow` inside `$elemMatch`
  needs those inner names.

## Against

- Some objects are maps whose keys are data, such as dates or paths. Each key would be
  listed, without limit. A cap would break the promise that names are complete. This needs
  an answer before anything is built.
- A name such as `evidence.confidence` looks like a path. Queries have no path syntax, and
  that name answers empty at exit 0.
- All three agents in the check recovered with one extra query, on a very small store.
- There is a workaround, which shows typical objects:
  `receptacle query '{"where":{"evidence":{"$exists":true}},"select":["evidence"],"limit":5}'`

## Sketch, not a design

List them nested under their field, one level deep, counting objects. Leave `values` alone.
