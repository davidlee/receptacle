//! The short form's compiler: one argument line of words, and the specification
//! object it denotes. The human verbs `q`, `r` and `f` share it; they differ in
//! what a [`BareWord`] is.
//!
//! This is a front-end, not a second engine. It emits the object [`crate::spec`]
//! already reads and lets that read it, so "the short form adds no semantics" is
//! structural rather than a convention: the specification is what reads this
//! module's output, and the whole surface is one table of equalities in
//! `tests/dsl.rs`. The decisions are DEC-034 (the verb), DEC-035 (the value rule
//! and its refinement), DEC-036 (bare roots and the escape), DEC-037 (the clap
//! shape above this module), DEC-038 (this seam), DEC-039 (refuse only what the
//! specification cannot spell), DEC-040 (what the guide teaches) and DEC-041 (the
//! selection shorthand).
//!
//! Nothing here reads a store, the filesystem or the environment: `compile` is a
//! pure function of the line it is handed, so a malformed line is refused before
//! a store is opened, locked or recovered (DEC-004's step 1).

use std::collections::BTreeMap;

use serde_json::{Map, Value};

use crate::entity::UPDATED_TIME;
use crate::error::Reject;
use crate::input::refuse_long_integer;
use crate::spec::{DEFAULT_BUDGET, DEFAULT_DEPTH, DEFAULT_LIMIT, FIND_LIMIT};
use crate::timestamp::parse_cutoff;

/// What a bare word, one with no operator, is on the caller's verb.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BareWord {
    /// A root id: `q` and `r`.
    Root,
    /// A word to search for: `f`.
    Search,
}

/// One `q`, `r` or `f` argument line, already lexed by the shell and cut into flags by
/// clap.
pub struct Line<'a> {
    /// The bare positional words, in source order.
    pub tokens: &'a [String],
    /// What the verb makes of a word with no operator.
    pub bare: BareWord,
    /// The flags, as clap handed them over.
    pub flags: Flags,
}

/// The flags `receptacle q` accepts: one per promoted specification key, plus six
/// shorthands.
///
/// The numeric and enumeration flags arrive as text, so that no numeric refusal is
/// clap's: with a direction present, `--depth abc` and `--depth=-1` reach the same
/// specification message, and `--limit all` reaches the front-end's own.
///
/// Each field's comment, or its `help` where that prints a default, is its line in
/// `--help`.
#[derive(Clone, Debug, Default, PartialEq, clap::Args)]
pub struct Flags {
    /// The outgoing fields to traverse, `F[,F]`, or `any` for every field; without a root, every entity is one and the result is not narrowed.
    #[arg(long)]
    pub follow: Option<String>,
    /// The incoming fields to traverse, `F[,F]`, or `any` for every field; without a root, every entity is one and the result is not narrowed.
    #[arg(long)]
    pub backlinks: Option<String>,
    #[arg(long, help = format!("How many hops the traversal goes from the roots (default {DEFAULT_DEPTH}); needs `--follow` or `--backlinks`"))]
    pub depth: Option<String>,
    #[arg(long, help = format!("How many entities the traversal may expand, reading the references of each (default {DEFAULT_BUDGET}); needs `--follow` or `--backlinks`"))]
    pub budget: Option<String>,
    /// The fields to return, `F[,F]`.
    #[arg(long)]
    pub select: Option<String>,
    /// Return `rec_id` alone.
    #[arg(long)]
    pub ids: bool,
    /// The fields to sort by, `F[:asc|:desc][,F...]`, such as `title:desc`; ascending unless told.
    #[arg(long)]
    pub order: Option<String>,
    #[arg(long, help = format!("The most entities to return (default {DEFAULT_LIMIT}, or {FIND_LIMIT} on `f`)"))]
    pub limit: Option<String>,
    /// Return the references among the results too, without walking any; no effect on `f` or `r`.
    #[arg(long)]
    pub edges: bool,
    /// The fields that must be present, `F[,F]`.
    #[arg(long)]
    pub has: Option<String>,
    /// The fields that must be absent, `F[,F]`.
    #[arg(long)]
    pub missing: Option<String>,
    /// One field and the ids it may refer to: `field=id[,id]`.
    #[arg(long)]
    pub refers: Option<String>,
    /// Only what was updated at or after a UTC `YYYY-MM-DD` or `YYYY-MM-DDTHH:MM:SSZ`.
    #[arg(long)]
    pub since: Option<String>,
    /// One root id, given once: for `f`, or an id that a bare token cannot spell; `--from=ID` if it begins with `-`.
    #[arg(long)]
    pub from: Option<String>,
    /// The words to search for, best matches first.
    #[arg(long)]
    pub search: Option<String>,
}

/// Compiles one argument line to the specification object it denotes.
///
/// Tokens are read first, in source order, and then the flags in the fixed order
/// `follow`, `backlinks`, `depth`, `budget`, `select`, `ids`, `order`, `limit`,
/// `edges`, `has`, `missing`, `refers`, `since`, `from`, `search` — the design's table
/// order, not the order they were written. So a line with two defects always reports
/// the same one, however it was spelled on the command line — the discipline
/// [`crate::spec::parse`] already keeps.
pub fn compile(line: &Line<'_>) -> Result<Value, Reject> {
    let mut roots: Vec<Value> = Vec::new();
    let mut words: Vec<&str> = Vec::new();
    let mut filter = Filter::default();
    let mut spec = Map::new();
    let flags = &line.flags;
    // The direction test is the flag's presence and not its value, and `--edges` is not
    // a direction: it asks for an edge set, which is not something to walk.
    let directed = flags.follow.is_some() || flags.backlinks.is_some();

    for token in line.tokens {
        // The classification order of design §1's flowchart: the JSON operand is
        // decided by the first character, before any operator is looked for — a
        // spec of `{"status":"open"}` carries `=` and must not reach the split.
        if token.starts_with('{') {
            return Err(Reject::JsonOperand);
        }

        match spelled_operators(token).as_slice() {
            [] => match line.bare {
                BareWord::Root => roots.push(Value::String(token.clone())),
                BareWord::Search => words.push(token),
            },
            [one] => {
                let (at, spelling, key) = *one;
                let field = &token[..at];

                if field.is_empty() {
                    return Err(unreadable(
                        token,
                        "a condition is field, operator and value",
                    ));
                }

                if let Some((range, operator)) = spelled_range(field, spelling) {
                    return Err(unreadable(
                        token,
                        format!("the short form has no {range}; use -j, with {operator}"),
                    ));
                }

                let raw = &token[at + spelling.len()..];

                filter.add_token(field, spelling, key, raw, token)?;
            }
            found => return Err(ambiguous(token, found)),
        }
    }

    // The flags are read in the order below and no other — follow, backlinks, depth,
    // budget, select, ids, order, limit, edges, has, missing, refers, since, from,
    // search. A line with two flag defects reports the one earliest in that table, so
    // the order the caller typed them in never decides what they are told.
    if let Some(raw) = &flags.follow {
        spec.insert("follow".to_owned(), traversal("--follow", raw)?);
    }

    if let Some(raw) = &flags.backlinks {
        spec.insert("backlinks".to_owned(), traversal("--backlinks", raw)?);
    }

    if let Some(raw) = &flags.depth {
        if !directed {
            return Err(Reject::MissingDirection {
                flag: "--depth".to_owned(),
            });
        }

        // The same rule a token's value gets, so no numeric refusal is clap's and
        // `--depth 2` is the number `2` rather than its text (DEC-035).
        spec.insert("depth".to_owned(), value(raw)?);
    }

    if let Some(raw) = &flags.budget {
        if !directed {
            return Err(Reject::MissingDirection {
                flag: "--budget".to_owned(),
            });
        }

        spec.insert("budget".to_owned(), value(raw)?);
    }

    if let Some(raw) = &flags.select {
        // The pair is one projection spelled two ways, so it is refused by name rather
        // than resolved by precedence (DEC-041) — before the list is read.
        if flags.ids {
            return Err(Reject::ConflictingSelection);
        }

        spec.insert("select".to_owned(), names(&flag_names("--select", raw)?));
    }

    if flags.ids {
        // `--select` was read first and refuses the pair, so reaching here means the
        // projection is `--ids`'s alone: DEC-041's shape, which the guide's recipes use.
        spec.insert(
            "select".to_owned(),
            Value::Array(vec![Value::String("rec_id".to_owned())]),
        );
    }

    if let Some(raw) = &flags.order {
        let entries = flag_names("--order", raw)?
            .into_iter()
            .map(sort_key)
            .collect::<Result<Vec<Value>, Reject>>()?;

        spec.insert("order".to_owned(), Value::Array(entries));
    }

    if let Some(raw) = &flags.limit {
        // There is no unlimited limit to read: the parsed `Limit` has no
        // user-reachable unlimited form (DEC-001 rule 4).
        if raw == "all" {
            return Err(Reject::UnreachableLimit);
        }

        spec.insert("limit".to_owned(), value(raw)?);
    }

    if flags.edges {
        spec.insert("edges".to_owned(), Value::Bool(true));
    }

    // `--has` and `--missing` merge into the same filter as the tokens, because they
    // are conditions of the same predicate: `--has body status=open` is one filter.
    if let Some(raw) = &flags.has {
        for field in flag_names("--has", raw)? {
            filter.add_exists(field, true, raw)?;
        }
    }

    if let Some(raw) = &flags.missing {
        for field in flag_names("--missing", raw)? {
            filter.add_exists(field, false, raw)?;
        }
    }

    if let Some(raw) = &flags.refers {
        filter.add_refers(raw)?;
    }

    if let Some(raw) = &flags.since {
        filter.add_since(raw)?;
    }

    // The escape is one id and not a list — a comma may be part of the id it carries —
    // and it appends to the roots in write order, after the bare ones.
    if let Some(raw) = &flags.from {
        if raw.is_empty() {
            return Err(unreadable(
                "--from=",
                "--from carries one id, and none was given",
            ));
        }

        roots.push(Value::String(raw.clone()));
    }

    // The words are text whatever they look like, so they skip the value rule: the bare
    // ones in order, then `--search`'s. A string with no word in it is the
    // specification's to refuse, and so is `find`'s want of one.
    words.extend(flags.search.as_deref());

    if !words.is_empty() {
        spec.insert("search".to_owned(), Value::String(words.join(" ")));
    }

    // `from` and the filter are written last because the tokens and the flags above
    // are what fill them.
    if !roots.is_empty() {
        spec.insert("from".to_owned(), Value::Array(roots));
    }

    if let Some(predicate) = filter.into_value() {
        // A condition always filters the answer (DEC-046). Beside a direction that is
        // `keep`; without one the two keys select the same, and `where` keeps `--edges`
        // from reporting the rejected roots in `frontier`.
        let key = if directed { "keep" } else { "where" };

        spec.insert(key.to_owned(), predicate);
    }

    Ok(Value::Object(spec))
}

/// The value a bare token denotes: a JSON scalar — boolean, number or null — when
/// the token is one, its own text otherwise. A number compares as a number, so
/// `priority=1.0` equals no stored integer and no string.
///
/// A JSON *string* literal is deliberately not accepted here. The shell has
/// already removed the quotes the caller typed, so a token that still looks like a
/// quoted string is one whose quotes were meant — unquoting it would strip two
/// characters nobody asked to lose.
///
/// Whitespace around a literal was quoted for the same reason, so it makes the token
/// text, although JSON would ignore it.
///
/// An integer beyond 64 bits is refused, as it is in a JSON request. The advice
/// differs, because no token spells a string that looks like a number.
fn value(raw: &str) -> Result<Value, Reject> {
    refuse_long_integer(raw).map_err(|_| {
        unreadable(
            raw,
            "the integer does not fit in 64 bits and would be rounded; if a field stores it \
             as a string, compare with -j",
        )
    })?;

    Ok(match serde_json::from_str(raw) {
        Ok(literal @ (Value::Bool(_) | Value::Number(_) | Value::Null))
            if raw.trim_ascii() == raw =>
        {
            literal
        }
        _ => Value::String(raw.to_owned()),
    })
}

/// The operator spellings, longest first so `!=` is matched before `=`.
///
/// `predicate`'s `Operator` lists the JSON names the language defines. This table is
/// separate on purpose: its spellings are the short form's own vocabulary, and the
/// JSON names are what it emits (IMP-016). A new operator joins `Operator` first,
/// and this table only if the short form spells it.
const OPERATORS: [(&str, &str); 3] = [("!=", "$ne"), ("=", "$eq"), ("~", "$contains")];

/// The operator `--has` and `--missing` supply, because its own spelling is
/// shell-hostile.
const EXISTS: &str = "$exists";
/// The operator `--refers` supplies. It is a flag because `=` compares values
/// whatever the field stores, and a punctuation of its own would change how existing
/// tokens read (ISS-007).
const REFERS: &str = "$refers";
/// The operator `--since` supplies.
const AT_LEAST: &str = "$gte";
/// What a comma list on `=` denotes.
const IN: &str = "$in";
/// The operator that carries a comma list, spelled as the caller types it.
const EQUALS: &str = "=";

/// The range spelling and its JSON operator, when `field` ends in the character that
/// makes a range of the `=` after it.
///
/// `n>=3` would otherwise compare a field named `n>`, and answer empty for a caller who
/// meant a range. `-j` still compares such a field.
fn spelled_range(field: &str, spelling: &str) -> Option<(&'static str, &'static str)> {
    match field.chars().next_back() {
        Some('>') if spelling == EQUALS => Some((">=", "$gte")),
        Some('<') if spelling == EQUALS => Some(("<=", "$lte")),
        _ => None,
    }
}

/// The operators that take one value each, so a comma list on them is a list this
/// surface has no spelling for, and how the JSON spells it.
const SINGLE_VALUE: [(&str, &str); 2] = [
    ("!=", "$not around $in"),
    ("~", "$or around a $contains for each"),
];

/// The wildcard's spelling on this surface: `*` would glob, so the word the guide
/// teaches is `any`.
const ANY: &str = "any";
/// What `any` denotes: the specification's own wildcard.
const WILDCARD: &str = "*";

/// The two directions a sort key may carry, and the one it means when none is written.
const ASCENDING: &str = "asc";
const DESCENDING: &str = "desc";

/// Every operator a token carries, with its byte offset, in source order.
///
/// Scanning the table rather than the characters keeps one spelling of the
/// operators in the module, and `!=` is taken whole so its `=` is never counted
/// twice. A token with no operator is a root id: the caller's own text.
fn spelled_operators(token: &str) -> Vec<(usize, &'static str, &'static str)> {
    let mut found = Vec::new();
    let mut at = 0;

    while let Some(rest) = token.get(at..) {
        match OPERATORS
            .iter()
            .find(|(spelling, _)| rest.starts_with(*spelling))
        {
            Some(&(spelling, key)) => {
                found.push((at, spelling, key));
                at += spelling.len();
            }
            None => match rest.chars().next() {
                Some(character) => at += character.len_utf8(),
                None => break,
            },
        }
    }

    found
}

/// The refusal for a token carrying more than one operator.
///
/// The same operator twice is one token the front-end cannot split into field and
/// value, because the second operator may sit in either half; two different
/// operators are a token nobody can split without guessing. Naming either repair in
/// the token's own characters is the whole migration story (DEC-039), and the
/// same-operator sentence names neither half, so it stays true of both.
fn ambiguous(token: &str, found: &[(usize, &'static str, &'static str)]) -> Reject {
    let (_, first, _) = found[0];
    let (_, second, _) = found[1];

    if found.iter().all(|(_, spelling, _)| *spelling == first) {
        unreadable(
            token,
            format!(
                "it carries two {first}, so the short form cannot tell the field from \
                 the value; use -j"
            ),
        )
    } else {
        unreadable(
            token,
            format!("it carries both {first} and {second}; use -j for the same predicate as JSON"),
        )
    }
}

/// A refusal that quotes the caller's own words.
fn unreadable(token: impl Into<String>, reason: impl Into<String>) -> Reject {
    Reject::UnreadableToken {
        token: token.into(),
        reason: reason.into(),
    }
}

/// What a comma list's members are, for the one sentence that names an empty one.
#[derive(Clone, Copy)]
enum ListKind {
    /// An `=` token's operand list: `status=open,resolved`.
    Values,
    /// A flag's list of field names: `--select title,body`.
    Names,
    /// A list of targets: `--refers concerns=a,b`, or `append`'s `--refs a,b`.
    Ids,
}

impl ListKind {
    /// The word the refusal calls the members.
    fn word(self) -> &'static str {
        match self {
            ListKind::Values => "values",
            ListKind::Names => "names",
            ListKind::Ids => "ids",
        }
    }
}

/// The refusal an empty member earns, in whichever list it was written.
fn empty_member(spelled: &str, kind: ListKind) -> Reject {
    unreadable(
        spelled,
        format!(
            "a comma list is a list of {}, and one is empty",
            kind.word()
        ),
    )
}

/// The members of a comma list, in the order written — this module's only splitter.
///
/// A comma means a list only where the surface says so: on `=` it is `$in`, on
/// `--refers` it is any of the ids, and on a flag list it is one name per field. An empty member is refused rather than padded or
/// dropped, because the list the caller wrote is not the list they meant, and `spelled`
/// is how that refusal quotes them.
fn members<'a>(raw: &'a str, spelled: &str, kind: ListKind) -> Result<Vec<&'a str>, Reject> {
    let listed: Vec<&str> = raw.split(',').collect();

    if listed.iter().any(|member| member.is_empty()) {
        return Err(empty_member(spelled, kind));
    }

    Ok(listed)
}

/// The names a flag's list holds, quoting the list as the caller typed it — the list's
/// own text, or the flag with `=` when it is empty and there is no text to quote.
fn flag_names<'a>(flag: &str, raw: &'a str) -> Result<Vec<&'a str>, Reject> {
    flag_members(flag, raw, ListKind::Names)
}

/// The ids a flag's list holds, quoted as [`flag_names`] quotes its own.
pub fn flag_ids<'a>(flag: &str, raw: &'a str) -> Result<Vec<&'a str>, Reject> {
    flag_members(flag, raw, ListKind::Ids)
}

fn flag_members<'a>(flag: &str, raw: &'a str, kind: ListKind) -> Result<Vec<&'a str>, Reject> {
    members(raw, &quoted(flag, raw), kind)
}

/// How a refusal quotes a flag's value: as typed, or the flag with `=` when the value is
/// empty and there is no text to quote.
fn quoted(flag: &str, raw: &str) -> String {
    if raw.is_empty() {
        format!("{flag}=")
    } else {
        raw.to_owned()
    }
}

/// A list of field names as the specification spells it: an array, in the order written.
fn names(fields: &[&str]) -> Value {
    Value::Array(
        fields
            .iter()
            .map(|field| Value::String((*field).to_owned()))
            .collect(),
    )
}

/// A traversal flag's value as the specification spells it: the wildcard `"*"` when the
/// whole value is the word `any`, and otherwise the list of field names written.
///
/// `any` inside a longer list is refused rather than read as a field name: the wildcard
/// stands alone, and a caller who wrote it beside a name meant both.
fn traversal(flag: &str, raw: &str) -> Result<Value, Reject> {
    if raw == ANY {
        return Ok(Value::String(WILDCARD.to_owned()));
    }

    let fields = flag_names(flag, raw)?;

    if fields.contains(&ANY) {
        return Err(unreadable(raw, "any is the wildcard, and stands alone"));
    }

    Ok(names(&fields))
}

/// One `--order` entry: `field`, or `field:direction`.
///
/// The direction defaults to `asc`, and the emitted entry always spells it out rather
/// than leaving the key ambiguous. A direction that is neither word is refused with the
/// entry as typed, because there is no third direction to fall back to.
fn sort_key(entry: &str) -> Result<Value, Reject> {
    let (field, direction) = match entry.split_once(':') {
        Some((field, direction)) => (field, direction),
        None => (entry, ASCENDING),
    };

    if direction != ASCENDING && direction != DESCENDING {
        return Err(Reject::UnknownDirection {
            entry: entry.to_owned(),
        });
    }

    let mut key = Map::new();
    key.insert("field".to_owned(), Value::String(field.to_owned()));
    key.insert("direction".to_owned(), Value::String(direction.to_owned()));

    Ok(Value::Object(key))
}

/// The line's one predicate under construction: one condition per operator per
/// field. [`compile`] decides which specification key carries it.
#[derive(Default)]
struct Filter {
    /// Field, then the operator's spelling, then its condition. A `BTreeMap` so the
    /// emitted object has one key order and the same line compiles to the same
    /// bytes twice in a row.
    fields: BTreeMap<String, BTreeMap<&'static str, Condition>>,
}

/// One condition, and the token it was read from.
struct Condition {
    /// The token as typed, so a repeat can quote both tokens the caller wrote.
    spelled: String,
    /// The key inside the field's condition object.
    key: &'static str,
    /// The operand the condition carries.
    operand: Value,
}

impl Filter {
    /// Adds the condition a bare token carries.
    fn add_token(
        &mut self,
        field: &str,
        spelling: &'static str,
        key: &'static str,
        raw: &str,
        token: &str,
    ) -> Result<(), Reject> {
        // A comma list is a list only where the surface says so: on `=` it is `$in`. On
        // the single-value operators it has no spelling at all, which is said before the
        // value is read — the operator is what cannot hold it, so the value is not the
        // thing to complain about.
        if raw.contains(',') {
            if spelling == EQUALS {
                let listed = members(raw, token, ListKind::Values)?;

                return self.insert(
                    field,
                    spelling,
                    Condition {
                        spelled: token.to_owned(),
                        key: IN,
                        operand: Value::Array(
                            listed.into_iter().map(value).collect::<Result<_, _>>()?,
                        ),
                    },
                );
            }

            if let Some((_, json)) = SINGLE_VALUE.iter().find(|(own, _)| *own == spelling) {
                return Err(unreadable(
                    token,
                    format!(
                        "a comma list means one of them, which {spelling} cannot express; \
                         use -j, with {json}"
                    ),
                ));
            }
        }

        self.insert(
            field,
            spelling,
            Condition {
                spelled: token.to_owned(),
                key,
                operand: value(raw)?,
            },
        )
    }

    /// Adds one `$exists` condition, from `--has` or `--missing`.
    fn add_exists(&mut self, field: &str, present: bool, spelled: &str) -> Result<(), Reject> {
        self.insert(
            field,
            EXISTS,
            Condition {
                spelled: spelled.to_owned(),
                key: EXISTS,
                operand: Value::Bool(present),
            },
        )
    }

    /// Adds the `$refers` condition `--refers field=id[,id]` carries.
    ///
    /// Ids are text and never read as JSON scalars, because a `rec_id` is always a
    /// string.
    fn add_refers(&mut self, spelled: &str) -> Result<(), Reject> {
        let (field, raw) = spelled
            .split_once('=')
            .filter(|(field, _)| !field.is_empty())
            .ok_or_else(|| {
                unreadable(
                    spelled,
                    "--refers takes a field, = and the ids it may refer to",
                )
            })?;

        let operand = match members(raw, spelled, ListKind::Ids)?.as_slice() {
            [id] => Value::from(*id),
            ids => Value::from(ids.to_vec()),
        };

        self.insert(
            field,
            REFERS,
            Condition {
                spelled: spelled.to_owned(),
                key: REFERS,
                operand,
            },
        )
    }

    /// Adds the lower bound `--since` carries on the update time.
    fn add_since(&mut self, spelled: &str) -> Result<(), Reject> {
        let cutoff = parse_cutoff(spelled).ok_or_else(|| {
            unreadable(
                quoted("--since", spelled),
                "--since takes a date YYYY-MM-DD or a time YYYY-MM-DDTHH:MM:SSZ, both UTC",
            )
        })?;

        self.insert(
            UPDATED_TIME,
            AT_LEAST,
            Condition {
                spelled: spelled.to_owned(),
                key: AT_LEAST,
                operand: Value::String(cutoff),
            },
        )
    }

    /// One condition per operator per field.
    ///
    /// An exact repeat collapses into the condition already there. A repeat the
    /// emitted object cannot carry is refused in the caller's own tokens, because
    /// the condition object has one key per operator — and only the case that is
    /// truly unsatisfiable is refused in the contradiction voice, which would be
    /// false of the others (DEC-027, DEC-039).
    fn insert(
        &mut self,
        field: &str,
        spelling: &'static str,
        condition: Condition,
    ) -> Result<(), Reject> {
        let held = self.fields.entry(field.to_owned()).or_default();

        let Some(previous) = held.get(spelling) else {
            held.insert(spelling, condition);

            return Ok(());
        };

        if previous.key == condition.key && previous.operand == condition.operand {
            return Ok(());
        }

        let contradiction = match spelling {
            // Two different single values cannot both hold, and the condition object
            // carries one `$eq`, so this joins DEC-027/DEC-030's family rather than
            // starting a second one.
            EQUALS if previous.key == condition.key && condition.key != IN => {
                Some("$eq is given two different values")
            }
            // `$exists: true` beside `$exists: false`: unsatisfiable for a store that
            // has the field and for one that does not.
            EXISTS => Some("$exists is given both true and false"),
            _ => None,
        };

        match contradiction {
            Some(contradiction) => Err(Reject::ContradictoryFieldConditions {
                field: field.to_owned(),
                contradiction: contradiction.to_owned(),
            }),
            None => Err(unreadable(
                format!("{} {}", previous.spelled, condition.spelled),
                format!("the short form carries one {spelling} per field; use -j"),
            )),
        }
    }

    /// The predicate object, or nothing when no condition was read — `{}` is a
    /// request with no filter, and an empty predicate is not the same thing.
    fn into_value(self) -> Option<Value> {
        if self.fields.is_empty() {
            return None;
        }

        let mut predicate = Map::new();

        for (field, conditions) in self.fields {
            let mut condition = Map::new();

            for (_, held) in conditions {
                condition.insert(held.key.to_owned(), held.operand);
            }

            predicate.insert(field, Value::Object(condition));
        }

        Some(Value::Object(predicate))
    }
}
