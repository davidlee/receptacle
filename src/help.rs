//! What a subcommand's `--help` prints below its options (IMP-034): syntax the
//! option lines have no room for, examples, and the guide section to read next.
//!
//! Help holds what a caller needs to write the command line, and the guide
//! ([`crate::learn`]) the rest. Defaults come from the constants the code uses.
//! `tests/readme_example.rs` runs every example, in the store that [`DECLARE`]'s
//! examples make.

use crate::spec::{DEFAULT_BUDGET, DEFAULT_DEPTH, DEFAULT_LIMIT, FIND_LIMIT, FIND_SELECT};

/// `text`, then the line naming the guide section `command` selects.
pub fn guided(command: &str, text: &str) -> String {
    let gap = if text.is_empty() { "" } else { "\n" };
    format!("{text}{gap}Guide: receptacle learn {command}")
}

pub const DECLARE: &str = r#"An object with a new rec_id creates an entity. One with a stored rec_id patches it:
  fields you omit keep their values
  a supplied array or object replaces the whole field
  the string "DROP" removes a top-level field; null is stored as a value
An object without a rec_id is given a generated one, listed in the reply.
Inside a field, an object with a rec_id is a reference to that entity. Any other
fields on it are declared on that entity. In the reply, "missing" lists references
to entities that are not stored. The write succeeds even so.

Examples:
  receptacle declare '{"rec_id":"q-query","type":"question","status":"open","priority":3,"title":"Which limit?","body":"Bounded."}'
  receptacle declare '{"rec_id":"a-100","type":"answer","title":"A limit of 100","answers":{"rec_id":"q-query"}}'
  receptacle declare '{"rec_id":"q-query","owner":"sam","priority":"DROP"}'
"#;

pub const MINT: &str = "\
Examples:
  receptacle mint 2
";

pub const APPEND: &str = "\
Appending text twice adds it twice. If a call may have been interrupted, read the
field before repeating it.

Examples:
  receptacle append q-query body 'It applies to searches too.'
  receptacle append q-query see --refs a-100
";

pub const REPLACE: &str = r#"Each old text must occur exactly once in the field. Several replacements apply in
order, each to the result of the one before. If one is refused, nothing is written.

Examples:
  receptacle replace q-query body '{"old":"Bounded.","new":"Bounded by depth."}'
  receptacle replace q-query body '[{"old":"Bounded","new":"Limited"},{"old":" by depth","new":""}]'
"#;

pub const GET: &str = "\
Ids that are not stored are listed in \"missing\", at exit 0. With --field, an id or
a field that is not stored is refused with exit 2.

Examples:
  receptacle get q-query a-100
  receptacle get q-query --field body
";

pub const CENSUS: &str = "\
The reply holds \"entities\", \"types\", \"relations\", \"dangling\" and \"values\". Run it
before querying a store you did not write: a query does not refuse a misspelled
type, field or relation.
";

pub const DELETE: &str = r#"The reply is {"deleted":[ID,...],"missing":[ID,...]}. An id that is not stored is
listed in "missing", at exit 0.

Examples:
  receptacle delete a-100
"#;

/// The JSON specification, for `query`; `find` and `render` point here.
pub fn query() -> String {
    format!(
        r#"Keys, all optional:
  from       a root rec_id or an array of them; absent means every entity
  where      a predicate that chooses the roots
  follow     "*" or an array of fields: walk outgoing references
  backlinks  "*" or an array of fields: walk incoming references
  depth      hops from the roots, default {DEFAULT_DEPTH}
  keep       a predicate that filters the result, after any walk
  search     words; an entity matches if it holds any of them
  select     an array of fields to return; default all but rec_created, rec_updated
  order      [{{"field":NAME,"direction":"asc"|"desc"}}]; direction is optional, default asc
  limit      the most entities to return, default {DEFAULT_LIMIT}
  budget     the most entities a walk may expand, default {DEFAULT_BUDGET}
  edges      true returns the references among the results, without a walk

A predicate maps fields to conditions, which must all hold. A plain value means
equal; an object of operators tests the field:
  $eq $ne $in $exists $contains $refers $gt $gte $lt $lte $elemMatch
In place of a field: $and, $or, $not, and $some for a condition on a neighbour.
A missing field fails every operator but $exists, $ne included.
For the operators, run receptacle learn predicates; for $refers, $some and
$elemMatch, receptacle learn relations.

Examples:
  receptacle query '{{"where":{{"type":"question","status":"open"}},"select":["title"]}}'
  receptacle query '{{"from":"q-query","backlinks":["answers"],"keep":{{"type":"answer"}}}}'
  receptacle query '{{"where":{{"$some":{{"follow":["answers"],"where":{{"status":"open"}}}}}}}}'
"#
    )
}

/// The conditions `q`, `r` and `f` share.
const CONDITIONS: &str = "  status=open           the field equals the value
  status=open,resolved  the field equals one of the values
  status!=open          the field is present and differs
  title~limit           the text contains the value, or the array has it as a member
Conditions must all hold. A value that reads as JSON has that type: done=true is a
boolean and priority=3 a number. For the text 3, use -j.
";

/// The line `q` and `r` share.
fn rooted_tokens() -> String {
    format!(
        "Tokens:
  q-query               a root: the entity with this rec_id; several are all included
{CONDITIONS}"
    )
}

pub fn q() -> String {
    format!(
        "{}
Examples:
  receptacle q type=question status=open --select title
  receptacle q q-query --backlinks answers
  receptacle q --has title --order type,title:desc --limit 5
",
        rooted_tokens()
    )
}

pub fn find() -> String {
    format!(
        r#"Takes the keys of receptacle query --help. "search" is required, "limit" defaults to
{FIND_LIMIT}, and "select" to {select}.

Examples:
  receptacle find '{{"search":"limit"}}'
  receptacle find '{{"search":"bounded","where":{{"type":"question"}},"limit":3}}'
"#,
        select = FIND_SELECT.join(" and ")
    )
}

pub fn f() -> String {
    format!(
        "Tokens:
  limit                 a word to search for; any one of several is enough
{CONDITIONS}
Examples:
  receptacle f limit bounded
  receptacle f limit type=question
  receptacle f limit --from=q-query --backlinks answers
"
    )
}

pub const RENDER: &str = r#"Takes the keys of receptacle query --help.

Examples:
  receptacle render '{"from":"q-query"}'
  receptacle render '{"where":{"type":"question"},"select":["status","title"]}' -f tsv
"#;

pub fn r() -> String {
    format!(
        "{}
Examples:
  receptacle r q-query
  receptacle r type=question -f tsv --select status,title
  receptacle r q-query --backlinks answers --select title -i
",
        rooted_tokens()
    )
}

pub const CONVENTIONS: &str = "\
Examples:
  receptacle conventions
  receptacle conventions hygiene
";
