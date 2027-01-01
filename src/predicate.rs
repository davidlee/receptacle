//! The predicate `where` and `keep` share: a closed interpreter over **one
//! entity's top-level fields** (§6).
//!
//! `where` applies one to the roots of a walk and `keep` to what the walk reached
//! (DEC-046). Which is [`crate::select`]'s business: the whole surface here is one
//! JSON [`Value`] in and a `bool` out. There is no coercion, regex,
//! JSONPath, nested-field syntax or executable predicate: a field name addresses
//! a top-level member of the object, and the eleven operators (`$eq`, `$ne`, `$in`,
//! `$exists`, `$contains`, `$refers`, `$gt`, `$gte`, `$lt`, `$lte`, `$elemMatch`)
//! plus the four clauses are the whole language.
//!
//! `$elemMatch` is the one operator that takes a predicate: it tests it on an object
//! embedded in the field, whose members are that predicate's top-level fields (IMP-031).
//!
//! Three of the clauses combine predicates over that one entity. The fourth, `$some`,
//! asks about its neighbours, which this module cannot see. So a parsed [`Predicate`]
//! cannot be evaluated until [`crate::relation`] has replaced each `$some` with what to
//! look for on the candidate itself ([`Resolved`]).
//!
//! This module and everything it reaches touch neither the store, nor the clock,
//! nor the filesystem (VA-1): there is no `crate::store`, no `std::fs` and no
//! `SystemTime`/`Instant` below this point, which is what lets a predicate be
//! decided against an entity a test built in memory.
//!
//! The AST is the design's (§6.1) and the parsing is the design's (§6.2),
//! including the disambiguation rule that makes `$` reserved inside a condition
//! object: a literal object carrying operator-shaped keys is reachable only as
//! an explicit `$eq` operand.

use std::cmp::Ordering;
use std::collections::BTreeSet;

use serde_json::{Map, Number, Value};

use crate::entity::{ENTITY_ID, reference_id, references, scan_refs};
use crate::error::Reject;
use crate::fields::Fields;
use crate::numeric;

/// A predicate over one entity's top-level fields and its neighbours (§6.1).
///
/// `S` is what a `$some` clause carries: the [`Neighbour`] it asks for as parsed, and
/// the [`Resolved`] test once the store has answered it. Only the second can be evaluated.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Predicate<S = Neighbour> {
    /// One top-level field, with every condition ANDed.
    Field(String, Vec<Condition<S>>),
    /// Every predicate holds; an empty list is true.
    And(Vec<Predicate<S>>),
    /// At least one predicate holds; an empty list is false.
    Or(Vec<Predicate<S>>),
    /// The predicate does not hold.
    Not(Box<Predicate<S>>),
    /// At least one neighbour is as described (DEC-059).
    Some(S),
}

/// The neighbour a `$some` clause asks for: a stored entity, across one reference.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Neighbour {
    pub direction: Direction,
    /// The fields the reference may sit in; never empty.
    pub fields: Fields,
    /// What the neighbour must satisfy; the identity predicate when the clause has none.
    pub r#where: Box<Predicate>,
}

/// Which end of the reference holds it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    /// The entity tested refers to the neighbour.
    Follow,
    /// The neighbour refers to the entity tested.
    Backlinks,
}

/// A set of stored entities' ids.
pub type Ids<'a> = BTreeSet<&'a str>;

/// A `$some` clause once the store has answered it: a test of the candidate alone.
///
/// The two directions differ because an embedded object can be asked only one of them.
/// It has no `rec_id`, so its outgoing references are all it has to test.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Resolved<'a> {
    /// The candidate refers, from one of `fields`, to one of `neighbours`: the stored
    /// entities that satisfy the clause's `where`.
    Follow { fields: Fields, neighbours: Ids<'a> },
    /// The candidate is one of these entities, which a matching neighbour refers to.
    Backlinks(Ids<'a>),
}

/// What a predicate is tested on, which decides what its `$some` clauses may ask.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Scope {
    /// A stored entity.
    Entity,
    /// An object embedded in one, which `$elemMatch` selected.
    Embedded,
}

/// One condition on one top-level field (§6.1).
///
/// `S` is [`Predicate`]'s, for the predicate `$elemMatch` carries.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Condition<S = Neighbour> {
    /// Present and structurally equal to the operand.
    Eq(Value),
    /// Present and not structurally equal to the operand.
    Ne(Value),
    /// Present and equal to one of the operand array's values.
    In(Vec<Value>),
    /// Present, or absent, as the operand boolean says.
    Exists(bool),
    /// A string field containing the operand substring, or an array field
    /// holding a structurally equal member.
    Contains(Value),
    /// Holding a reference to one of these ids, at any depth of the field: the
    /// rule a walk follows, so a filter and a traversal agree on what refers.
    Refers(Vec<String>),
    /// Of the limit's type, and on the admitted side of it.
    Bound {
        side: Side,
        inclusive: bool,
        limit: Limit,
    },
    /// Holding an embedded object the predicate holds of: the field's value when that
    /// is a plain object, or a plain object that is a member of its array (IMP-031).
    ElemMatch(Box<Predicate<S>>),
}

/// Which side of its limit a bound admits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    /// The limit is a lower bound.
    Above,
    /// The limit is an upper bound.
    Below,
}

/// A bound's operand: the two JSON types that have an order here.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Limit {
    Number(Number),
    String(String),
}

impl Limit {
    fn new(operand: &Value) -> Option<Self> {
        match operand {
            Value::Number(number) => Some(Self::Number(number.clone())),
            Value::String(text) => Some(Self::String(text.clone())),
            _ => None,
        }
    }

    /// How `value` orders against this limit; `None` across types, which have no
    /// order here. Strings compare by their UTF-8 bytes.
    fn order(&self, value: &Value) -> Option<Ordering> {
        match (value, self) {
            (Value::Number(value), Self::Number(limit)) => Some(numeric::compare(value, limit)),
            (Value::String(value), Self::String(limit)) => {
                Some(value.as_bytes().cmp(limit.as_bytes()))
            }
            _ => None,
        }
    }
}

/// The operators a field condition may use, before their operands are read.
enum Operator {
    Eq,
    Ne,
    In,
    Exists,
    Contains,
    Refers,
    Bound(Side, bool),
    ElemMatch,
}

impl Operator {
    /// The one list of operator names: what it does not name, the language does
    /// not define, at either level of a predicate.
    fn parse(name: &str) -> Option<Self> {
        match name {
            "$eq" => Some(Self::Eq),
            "$ne" => Some(Self::Ne),
            "$in" => Some(Self::In),
            "$exists" => Some(Self::Exists),
            "$contains" => Some(Self::Contains),
            "$refers" => Some(Self::Refers),
            "$gt" => Some(Self::Bound(Side::Above, false)),
            "$gte" => Some(Self::Bound(Side::Above, true)),
            "$lt" => Some(Self::Bound(Side::Below, false)),
            "$lte" => Some(Self::Bound(Side::Below, true)),
            "$elemMatch" => Some(Self::ElemMatch),
            _ => None,
        }
    }
}

/// Parses the predicate given as the specification key `key` (§6.2), which is
/// named when its value is not a predicate object at all.
///
/// Keys are examined in the object's own (lexical) order, and sibling keys are
/// ANDed, so a predicate object with more than one defect always reports the same
/// one. Once the AST is built, a field whose conditions cannot all hold is
/// refused — but only where the predicate demands that field (§2) — and so is a
/// `$not` of what every entity satisfies.
pub fn parse(key: &str, value: &Value) -> Result<Predicate, Reject> {
    let members = value
        .as_object()
        .ok_or_else(|| invalid(key, "a predicate object"))?;
    let predicate = parse_predicate(members, Scope::Entity)?;

    match refusal(&predicate, true) {
        Some(refusal) => Err(refusal),
        None => Ok(predicate),
    }
}

/// Builds one predicate object's AST, recursing through the clauses.
///
/// The contradiction check is deliberately not here: this function re-enters
/// itself for every clause operand, so a check at its end would run once per
/// operand — and one of those operands is not demanded. [`parse`] is the single
/// external ingress, and it calls [`refusal`] once over the finished AST.
///
/// `scope` is what the predicate will be tested on. The combining clauses pass it on,
/// `$elemMatch` enters an embedded object, and a `$some` clause's `where` returns to a
/// stored entity.
fn parse_predicate(members: &Map<String, Value>, scope: Scope) -> Result<Predicate, Reject> {
    let mut clauses = Vec::new();

    for (key, value) in members {
        match key.as_str() {
            "$and" => clauses.push(Predicate::And(parse_all("$and", value, scope)?)),
            "$or" => clauses.push(Predicate::Or(parse_all("$or", value, scope)?)),
            "$not" => clauses.push(Predicate::Not(Box::new(parse_operand(
                "$not", value, scope,
            )?))),
            "$some" => clauses.push(parse_some(value, scope)?),
            operator if operator.starts_with('$') => {
                // A defined operator in the wrong position is a different defect
                // from a name the language does not define.
                return Err(match (Operator::parse(operator), scope) {
                    (Some(_), Scope::Entity) => Reject::MisplacedPredicateOperator {
                        operator: operator.to_owned(),
                    },
                    (Some(_), Scope::Embedded) => Reject::EmbeddedOperator {
                        operator: operator.to_owned(),
                    },
                    (None, _) => unknown(operator),
                });
            }
            field => clauses.push(parse_field(field, value)?),
        }
    }

    // `$and` of nothing is true, so an empty object is the identity predicate.
    Ok(if clauses.len() == 1 {
        clauses.pop().expect("exactly one clause")
    } else {
        Predicate::And(clauses)
    })
}

/// Parses `$and` or `$or`: an array of predicate objects.
fn parse_all(operator: &str, value: &Value, scope: Scope) -> Result<Vec<Predicate>, Reject> {
    const EXPECTED: &str = "an array of predicate objects";

    let items = value
        .as_array()
        .ok_or_else(|| invalid_predicate(operator, EXPECTED))?;

    items
        .iter()
        .map(|item| {
            let members = item
                .as_object()
                .ok_or_else(|| invalid_predicate(operator, EXPECTED))?;

            parse_predicate(members, scope)
        })
        .collect()
}

/// Parses the operand of `$not` or `$elemMatch`: exactly one predicate object.
fn parse_operand(operator: &str, value: &Value, scope: Scope) -> Result<Predicate, Reject> {
    let members = value
        .as_object()
        .ok_or_else(|| invalid_predicate(operator, "a predicate object"))?;

    parse_predicate(members, scope)
}

/// Parses `$some`: a direction with its fields, and optionally what the neighbour must
/// satisfy (DEC-059).
///
/// Nothing can refer to an embedded object, which has no `rec_id`, so of one the clause
/// may only `follow`. `backlinks` is refused there and not left to fail: under a `$not`
/// it would hold of everything. The neighbour is a stored entity whatever asked for it.
fn parse_some(value: &Value, scope: Scope) -> Result<Predicate, Reject> {
    let expected = match scope {
        Scope::Entity => {
            "an object with exactly one of follow and backlinks, and an optional where"
        }
        Scope::Embedded => "an object with follow, and an optional where",
    };

    let malformed = || invalid_predicate("$some", expected);
    let mut asked = None;
    let mut r#where = Predicate::And(Vec::new());

    for (member, value) in value.as_object().ok_or_else(malformed)? {
        let direction = match member.as_str() {
            "follow" => Direction::Follow,
            "backlinks" if scope == Scope::Embedded => return Err(Reject::EmbeddedBacklinks),
            "backlinks" => Direction::Backlinks,
            "where" => {
                let members = value
                    .as_object()
                    .ok_or_else(|| invalid_member(member, "a predicate object"))?;
                r#where = parse_predicate(members, Scope::Entity)?;
                continue;
            }
            _ => {
                return Err(Reject::UnknownSomeMember {
                    member: member.to_owned(),
                });
            }
        };

        let fields = Fields::parse(value).map_err(|expected| invalid_member(member, expected))?;

        // No reference sits in no field, so the clause could never hold.
        if fields.is_empty() {
            return Err(invalid_member(
                member,
                "`*` or an array naming at least one field",
            ));
        }

        if asked.replace((direction, fields)).is_some() {
            return Err(malformed());
        }
    }

    let (direction, fields) = asked.ok_or_else(malformed)?;

    Ok(Predicate::Some(Neighbour {
        direction,
        fields,
        r#where: Box::new(r#where),
    }))
}

/// Parses one field's value into its conditions (§6.2's disambiguation rule).
///
/// A value with no `$`-prefixed key is a literal and means `$eq`; a value with
/// only `$`-prefixed keys is an operator object whose operators are all ANDed; a
/// value mixing the two is refused, because the design gives it no behaviour.
fn parse_field(field: &str, value: &Value) -> Result<Predicate, Reject> {
    let Some(members) = value.as_object() else {
        return Ok(Predicate::Field(
            field.to_owned(),
            vec![Condition::Eq(value.clone())],
        ));
    };

    if !members.keys().any(|key| key.starts_with('$')) {
        // `{}` has no `$` key, so it is the literal `Eq({})` and not an empty
        // operator object that cannot exist.
        return Ok(Predicate::Field(
            field.to_owned(),
            vec![Condition::Eq(value.clone())],
        ));
    }

    if let Some(key) = members.keys().find(|key| !key.starts_with('$')) {
        return Err(Reject::MixedPredicateObject {
            field: field.to_owned(),
            key: key.to_owned(),
        });
    }

    let conditions = members
        .iter()
        .map(|(operator, operand)| parse_condition(operator, operand))
        .collect::<Result<Vec<Condition>, Reject>>()?;

    Ok(Predicate::Field(field.to_owned(), conditions))
}

/// Parses one operator inside a field condition. The four clauses are
/// predicate-level keys, so inside a condition object they are misplaced.
///
/// No operator depends on what the field belongs to: `$elemMatch` selects an embedded
/// object whether it starts from an entity or from another embedded object.
fn parse_condition(name: &str, operand: &Value) -> Result<Condition, Reject> {
    let operator = Operator::parse(name).ok_or_else(|| match clause_operand(name) {
        Some(operand) => Reject::MisplacedPredicateClause {
            clause: name.to_owned(),
            operand,
        },
        None => unknown(name),
    })?;

    match operator {
        Operator::Eq => Ok(Condition::Eq(operand.clone())),
        Operator::Ne => Ok(Condition::Ne(operand.clone())),
        Operator::In => operand
            .as_array()
            .map(|values| Condition::In(values.clone()))
            .ok_or_else(|| invalid_predicate(name, "an array of values")),
        Operator::Exists => operand
            .as_bool()
            .map(Condition::Exists)
            .ok_or_else(|| invalid_predicate(name, "a boolean")),
        Operator::Contains => Ok(Condition::Contains(operand.clone())),
        Operator::Refers => ids(operand)
            .map(Condition::Refers)
            .ok_or_else(|| invalid_predicate(name, "an id or an array of ids")),
        Operator::Bound(side, inclusive) => Limit::new(operand)
            .map(|limit| Condition::Bound {
                side,
                inclusive,
                limit,
            })
            .ok_or_else(|| invalid_predicate(name, "a number or a string")),
        Operator::ElemMatch => parse_operand(name, operand, Scope::Embedded)
            .map(|predicate| Condition::ElemMatch(Box::new(predicate))),
    }
}

/// The shape of what the clause `name` takes, as a refusal shows it; `None` when the
/// language has no such clause.
fn clause_operand(name: &str) -> Option<&'static str> {
    match name {
        "$and" | "$or" => Some(r#"[{"<field>": <condition>}, ...]"#),
        "$not" => Some(r#"{"<field>": <condition>}"#),
        "$some" => Some(r#"{"follow": ["<field>"]}"#),
        _ => None,
    }
}

/// The ids an operand names, one or an array of them; `None` when any is not a
/// nonempty string.
fn ids(operand: &Value) -> Option<Vec<String>> {
    let id = |value: &Value| {
        value
            .as_str()
            .filter(|id| !id.is_empty())
            .map(str::to_owned)
    };

    match operand {
        Value::Array(items) => items.iter().map(id).collect(),
        one => id(one).map(|id| vec![id]),
    }
}

fn unknown(operator: &str) -> Reject {
    Reject::UnknownPredicateOperator {
        operator: operator.to_owned(),
    }
}

/// The refusal of a specification value that is not `expected`.
pub(crate) fn invalid(key: &str, expected: &str) -> Reject {
    Reject::InvalidSpecificationValue {
        key: key.to_owned(),
        expected: expected.to_owned(),
    }
}

fn invalid_predicate(operator: &str, expected: &str) -> Reject {
    Reject::InvalidPredicateValue {
        operator: operator.to_owned(),
        expected: expected.to_owned(),
    }
}

fn invalid_member(member: &str, expected: &str) -> Reject {
    Reject::InvalidSomeMember {
        member: member.to_owned(),
        expected: expected.to_owned(),
    }
}

/// Returns the contradiction that makes one field's conditions impossible, or
/// `None` when some value satisfies them all (§2).
///
/// Reads only the condition list, and decides every case by evaluating
/// [`Condition::holds`] — the same evaluation the query uses — so a refusal
/// cannot disagree with the query it refuses. The steps are fixed, so the
/// sentence does not depend on the object's key order or on the caller's `$in`
/// array order: the first branch that fires names it.
///
/// An `$elemMatch` is evaluated on a bounded value only when its predicate has no
/// `$some` at any depth ([`Condition::has_some`]): otherwise only the store can answer.
/// That leaves some contradictions unrefused and refuses nothing satisfiable. What the
/// predicate itself demands is [`refusal`]'s to judge.
fn contradiction(conditions: &[Condition]) -> Option<String> {
    // 1. No value is a member of nothing.
    if conditions
        .iter()
        .any(|condition| matches!(condition, Condition::In(values) if values.is_empty()))
    {
        return Some("$in is given an empty list".to_owned());
    }

    if conditions
        .iter()
        .any(|condition| matches!(condition, Condition::Refers(ids) if ids.is_empty()))
    {
        return Some("$refers is given an empty list".to_owned());
    }

    // 2. Absence beside anything else cannot hold: `$exists:false` requires the
    //    field absent, and every other condition requires it present.
    if conditions.len() > 1
        && conditions
            .iter()
            .any(|condition| matches!(condition, Condition::Exists(false)))
    {
        return Some("$exists: false beside any other condition".to_owned());
    }

    // What remains is decided by evaluation, which a `$some` would need the store for.
    let conditions: Vec<Condition<Resolved>> = conditions
        .iter()
        .filter(|condition| !condition.has_some())
        .map(|condition| condition.map_some(&|_| unreachable!("no condition left has a $some")))
        .collect();
    let holds = |condition: &Condition<Resolved>, value: &Value| condition.holds(Some(value));

    let mut ranked: Vec<_> = conditions
        .iter()
        .filter_map(|condition| Some((condition.rank()?, condition)))
        .collect();
    ranked.sort_by_key(|((place, _), _)| *place);

    // 3. `$eq` pins the field to one value, so the rest is decided by evaluating
    //    it: `$ne`, `$in`, then the ranked operators. `$exists:true` cannot fail
    //    on a present value, so it needs no sentence.
    if let Some(pinned) = conditions.iter().find_map(|condition| match condition {
        Condition::Eq(value) => Some(value),
        _ => None,
    }) {
        let failed = |operator: fn(&Condition<Resolved>) -> bool| {
            conditions
                .iter()
                .any(|condition| operator(condition) && !holds(condition, pinned))
        };

        if failed(|condition| matches!(condition, Condition::Ne(_))) {
            return Some("$eq and $ne are given the same value".to_owned());
        }

        if failed(|condition| matches!(condition, Condition::In(_))) {
            return Some("$in does not list the $eq value".to_owned());
        }

        return ranked
            .iter()
            .find(|(_, condition)| !holds(condition, pinned))
            .map(|((_, operator), _)| format!("{operator} is not satisfied by the $eq value"));
    }

    // 4. `$in` bounds the field to a finite set, so some member of it must
    //    survive the remaining conditions. With neither `$eq` nor `$in` the
    //    field is unbounded and nothing is provable, crossed bounds included.
    //    Each condition may find its witness in a different member.
    let members = conditions.iter().find_map(|condition| match condition {
        Condition::In(values) => Some(values),
        _ => None,
    })?;

    let excluded = conditions.iter().find_map(|condition| match condition {
        Condition::Ne(value) => Some(value),
        _ => None,
    });

    let survives = |member: &Value| excluded.is_none_or(|excluded| member != excluded);

    if excluded.is_some() && !members.iter().any(survives) {
        return Some("$ne contradicts every value $in lists".to_owned());
    }

    ranked
        .iter()
        .find(|(_, condition)| {
            !members
                .iter()
                .filter(|member| survives(member))
                .any(|member| holds(condition, member))
        })
        .map(|((_, operator), _)| format!("{operator} is not satisfied by any value $in lists"))
}

/// Walks the parsed predicate carrying whether it must hold, and returns why it
/// cannot meet that demand, judging a [`Predicate::Field`] only where it must hold (§2).
///
/// Demand is propagated, never inferred from `$not` parity: `And` passes it to
/// every child, `Not` flips it, and `Or` determines its children only when the
/// `Or` itself must not hold — so a false disjunct is left to the others.
///
/// An `And` that must *not* hold needs one false child, so it is refused only when no
/// child can be false. An `And` of nothing is the base case: it is always true.
///
/// A `$some` that must hold needs a neighbour, so its own `where` must be able to hold.
/// One that must not hold is never refused: any entity may have no neighbour.
///
/// An `$elemMatch` is the same: a field that must hold needs an embedded object, so the
/// operator's predicate must be able to hold, and a field that must not hold may always
/// be absent.
fn refusal(predicate: &Predicate, demanded: bool) -> Option<Reject> {
    match predicate {
        Predicate::Field(field, conditions) if demanded => contradiction(conditions)
            .map(|contradiction| Reject::ContradictoryFieldConditions {
                field: field.clone(),
                contradiction,
            })
            .or_else(|| {
                conditions.iter().find_map(|condition| match condition {
                    Condition::ElemMatch(embedded) => refusal(embedded, true),
                    _ => None,
                })
            }),
        Predicate::Field(..) => None,
        Predicate::And(children) if demanded => {
            children.iter().find_map(|child| refusal(child, true))
        }
        Predicate::And(children) => {
            let refusals: Option<Vec<Reject>> =
                children.iter().map(|child| refusal(child, false)).collect();

            refusals.map(|refusals| {
                refusals
                    .into_iter()
                    .next()
                    .unwrap_or(Reject::NegatedTautology)
            })
        }
        Predicate::Or(children) if !demanded => {
            children.iter().find_map(|child| refusal(child, false))
        }
        Predicate::Or(_) => None,
        Predicate::Not(inner) => refusal(inner, !demanded),
        Predicate::Some(neighbour) if demanded => refusal(&neighbour.r#where, true),
        Predicate::Some(_) => None,
    }
}

impl<S> Predicate<S> {
    /// Whether a `$some` clause sits in this predicate at any depth, so that only the
    /// store can answer it.
    fn has_some(&self) -> bool {
        match self {
            Predicate::Field(_, conditions) => conditions.iter().any(Condition::has_some),
            Predicate::And(predicates) | Predicate::Or(predicates) => {
                predicates.iter().any(Self::has_some)
            }
            Predicate::Not(predicate) => predicate.has_some(),
            Predicate::Some(_) => true,
        }
    }

    /// The same predicate, with what each `$some` clause carries replaced by `some` of it.
    pub fn map_some<T>(&self, some: &impl Fn(&S) -> T) -> Predicate<T> {
        let all = |predicates: &[Self]| {
            predicates
                .iter()
                .map(|predicate| predicate.map_some(some))
                .collect()
        };

        match self {
            Predicate::Field(field, conditions) => Predicate::Field(
                field.clone(),
                conditions
                    .iter()
                    .map(|condition| condition.map_some(some))
                    .collect(),
            ),
            Predicate::And(predicates) => Predicate::And(all(predicates)),
            Predicate::Or(predicates) => Predicate::Or(all(predicates)),
            Predicate::Not(predicate) => Predicate::Not(Box::new(predicate.map_some(some))),
            Predicate::Some(carried) => Predicate::Some(some(carried)),
        }
    }
}

impl Predicate<Resolved<'_>> {
    /// Whether `entity` satisfies this predicate (§6.3): one full stored entity, `rec_id`
    /// included, or an object embedded in one that `$elemMatch` selected.
    ///
    /// A non-object entity is treated as carrying no field at all, so every
    /// field condition sees an absent value.
    pub fn holds(&self, entity: &Value) -> bool {
        match self {
            Predicate::Field(field, conditions) => {
                let value = entity.as_object().and_then(|members| members.get(field));

                conditions.iter().all(|condition| condition.holds(value))
            }
            Predicate::And(predicates) => {
                predicates.iter().all(|predicate| predicate.holds(entity))
            }
            Predicate::Or(predicates) => predicates.iter().any(|predicate| predicate.holds(entity)),
            Predicate::Not(predicate) => !predicate.holds(entity),
            Predicate::Some(Resolved::Follow { fields, neighbours }) => scan_refs(entity)
                .any(|(field, target)| fields.includes(field) && neighbours.contains(target)),
            Predicate::Some(Resolved::Backlinks(holders)) => entity
                .get(ENTITY_ID)
                .and_then(Value::as_str)
                .is_some_and(|id| holders.contains(id)),
        }
    }
}

/// The objects `$elemMatch` may select in a field's value: the value itself, or the
/// immediate members of its array, where each is a plain object.
///
/// A reference is not one: the entity it names is tested in its own right, through
/// `$some`. Nor is a scalar, a `null` or a nested array.
fn embedded_objects(value: &Value) -> impl Iterator<Item = &Value> {
    let members = match value {
        Value::Array(items) => items.as_slice(),
        one => std::slice::from_ref(one),
    };

    members
        .iter()
        .filter(|member| member.is_object() && matches!(reference_id(member), Ok(None)))
}

impl<S> Condition<S> {
    /// Whether this is an `$elemMatch` with a `$some` in its predicate at any depth.
    fn has_some(&self) -> bool {
        matches!(self, Condition::ElemMatch(embedded) if embedded.has_some())
    }

    /// The same condition, with what each `$some` clause of an embedded predicate
    /// carries replaced by `some` of it.
    fn map_some<T>(&self, some: &impl Fn(&S) -> T) -> Condition<T> {
        match self {
            Condition::Eq(operand) => Condition::Eq(operand.clone()),
            Condition::Ne(operand) => Condition::Ne(operand.clone()),
            Condition::In(operands) => Condition::In(operands.clone()),
            Condition::Exists(want) => Condition::Exists(*want),
            Condition::Contains(operand) => Condition::Contains(operand.clone()),
            Condition::Refers(ids) => Condition::Refers(ids.clone()),
            Condition::Bound {
                side,
                inclusive,
                limit,
            } => Condition::Bound {
                side: *side,
                inclusive: *inclusive,
                limit: limit.clone(),
            },
            Condition::ElemMatch(embedded) => {
                Condition::ElemMatch(Box::new(embedded.map_some(some)))
            }
        }
    }

    /// This condition's place among those `contradiction` judges after `$ne` and
    /// `$in`, with the operator it names; `None` for the four decided earlier.
    /// Exhaustive, so a new condition cannot be left out unnoticed.
    fn rank(&self) -> Option<(u8, &'static str)> {
        match self {
            Condition::Contains(_) => Some((0, "$contains")),
            Condition::Refers(_) => Some((1, "$refers")),
            Condition::Bound {
                side, inclusive, ..
            } => Some(match (side, inclusive) {
                (Side::Above, false) => (2, "$gt"),
                (Side::Above, true) => (3, "$gte"),
                (Side::Below, false) => (4, "$lt"),
                (Side::Below, true) => (5, "$lte"),
            }),
            Condition::ElemMatch(_) => Some((6, "$elemMatch")),
            Condition::Eq(_) | Condition::Ne(_) | Condition::In(_) | Condition::Exists(_) => None,
        }
    }
}

impl Condition<Resolved<'_>> {
    /// Whether this condition holds of `field`: that field's value, or `None`
    /// when the entity does not carry it.
    ///
    /// Missing is distinct from present-`null`: only `$exists` can hold of a
    /// missing field, and its boolean decides. Equality is `serde_json`'s; only
    /// the bounds order values, and there `1` and `1.0` are one.
    fn holds(&self, field: Option<&Value>) -> bool {
        match self {
            Condition::Eq(operand) => field.is_some_and(|value| value == operand),
            Condition::Ne(operand) => field.is_some_and(|value| value != operand),
            Condition::In(operands) => {
                field.is_some_and(|value| operands.iter().any(|operand| operand == value))
            }
            Condition::Exists(want) => field.is_some() == *want,
            Condition::Contains(operand) => match (field, operand) {
                (Some(Value::String(text)), Value::String(fragment)) => {
                    text.contains(fragment.as_str())
                }
                (Some(Value::Array(items)), operand) => items.iter().any(|item| item == operand),
                _ => false,
            },
            // A malformed reference can only be a caller's `$eq` or `$in` operand,
            // judged by `contradiction`. No stored field equals it, so it refers to
            // nothing.
            Condition::Refers(ids) => {
                field
                    .and_then(|value| references(value).ok())
                    .is_some_and(|targets| {
                        targets
                            .iter()
                            .any(|target| ids.iter().any(|id| id == target))
                    })
            }
            Condition::Bound {
                side,
                inclusive,
                limit,
            } => field
                .and_then(|value| limit.order(value))
                .is_some_and(|order| match order {
                    Ordering::Less => *side == Side::Below,
                    Ordering::Equal => *inclusive,
                    Ordering::Greater => *side == Side::Above,
                }),
            Condition::ElemMatch(embedded) => field
                .is_some_and(|value| embedded_objects(value).any(|object| embedded.holds(object))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use serde_json::json;

    /// The predicate as `where` gives it; the key matters only to the refusal that
    /// names it, which `tests/keep.rs` pins for both.
    fn parse(value: &Value) -> Result<Predicate, Reject> {
        super::parse("where", value)
    }

    fn parsed(input: Value) -> Predicate {
        parse(&input).expect("the fixture predicate is valid")
    }

    fn refused(input: Value) -> Reject {
        parse(&input).expect_err("the fixture predicate should have been refused")
    }

    fn field<S>(name: &str, conditions: Vec<Condition<S>>) -> Predicate<S> {
        Predicate::Field(name.to_owned(), conditions)
    }

    #[test]
    fn parse_builds_an_eq_condition_from_a_literal_value() {
        // §6.2: a value with no `$` key is a literal and means `$eq`.
        assert_eq!(
            parsed(json!({"type": "question"})),
            field("type", vec![Condition::Eq(json!("question"))])
        );
        assert_eq!(
            parsed(json!({"tags": ["open", 1]})),
            field("tags", vec![Condition::Eq(json!(["open", 1]))])
        );
        // An object without a `$` key is one literal, `{}` included.
        assert_eq!(
            parsed(json!({"meta": {"a": 1}})),
            field("meta", vec![Condition::Eq(json!({"a": 1}))])
        );
        assert_eq!(
            parsed(json!({"meta": {}})),
            field("meta", vec![Condition::Eq(json!({}))])
        );
    }

    #[test]
    fn parse_ands_the_operators_of_one_operator_object() {
        // §6.2: a value with only `$` keys is an operator object, and its
        // operators are ANDed in the object's own (lexical) order.
        assert_eq!(
            parsed(json!({"type": {"$in": ["question", "decision"], "$exists": true}})),
            field(
                "type",
                vec![
                    Condition::Exists(true),
                    Condition::In(vec![json!("question"), json!("decision")]),
                ]
            )
        );
        // `$` is reserved inside a condition object, so a literal object that
        // carries `$` keys is reachable only as an explicit `$eq` operand.
        assert_eq!(
            parsed(json!({"meta": {"$eq": {"$ref": "x"}}})),
            field("meta", vec![Condition::Eq(json!({"$ref": "x"}))])
        );
    }

    #[test]
    fn parse_refuses_a_mixed_object_naming_the_field() {
        // §6.2: a value mixing a literal key with an operator key names no
        // behaviour, so it is refused rather than guessed at.
        let rejection = refused(json!({"meta": {"$eq": 1, "x": 2}}));

        assert_eq!(
            rejection,
            Reject::MixedPredicateObject {
                field: "meta".to_owned(),
                key: "x".to_owned(),
            }
        );
    }

    #[test]
    fn parse_builds_the_clauses_and_ands_sibling_keys() {
        // §6.2: `$and` and `$or` take arrays of predicate objects, `$not` takes
        // one, and a field condition beside a clause is one more conjunct.
        assert_eq!(parsed(json!({"$and": []})), Predicate::And(Vec::new()));
        assert_eq!(parsed(json!({"$or": []})), Predicate::Or(Vec::new()));
        assert_eq!(
            parsed(json!({"$not": {"status": "open"}})),
            Predicate::Not(Box::new(field(
                "status",
                vec![Condition::Eq(json!("open"))]
            )))
        );
        assert_eq!(
            parsed(json!({"$not": {"$not": {"status": "open"}}})),
            Predicate::Not(Box::new(Predicate::Not(Box::new(field(
                "status",
                vec![Condition::Eq(json!("open"))]
            )))))
        );
        // `{}` has no key to AND, and `$and` of nothing is true, so an empty
        // `where` parses to the identity predicate.
        assert_eq!(parsed(json!({})), Predicate::And(Vec::new()));
        assert_eq!(
            parsed(json!({"type": "question", "$or": [{"status": "open"}]})),
            Predicate::And(vec![
                Predicate::Or(vec![field("status", vec![Condition::Eq(json!("open"))])]),
                field("type", vec![Condition::Eq(json!("question"))]),
            ])
        );
    }

    #[test]
    fn parse_refuses_a_wrong_operand_or_an_unknown_operator_naming_it() {
        // §6.2: `$and`/`$or` take an array of predicate objects, `$not` one
        // predicate object, `$in` an array and `$exists` a boolean; every
        // refusal names the operator it is about.
        for (input, operator) in [
            (json!({"$and": 1}), "$and"),
            (json!({"$and": [1]}), "$and"),
            (json!({"$or": "x"}), "$or"),
            (json!({"$or": [{"a": 1}, []]}), "$or"),
            (json!({"$not": []}), "$not"),
        ] {
            assert_eq!(
                refused(input.clone()),
                Reject::InvalidPredicateValue {
                    operator: operator.to_owned(),
                    expected: if operator == "$not" {
                        "a predicate object".to_owned()
                    } else {
                        "an array of predicate objects".to_owned()
                    },
                },
                "{input}"
            );
        }

        assert_eq!(
            refused(json!({"x": {"$in": 1}})),
            Reject::InvalidPredicateValue {
                operator: "$in".to_owned(),
                expected: "an array of values".to_owned(),
            }
        );
        assert_eq!(
            refused(json!({"x": {"$exists": null}})),
            Reject::InvalidPredicateValue {
                operator: "$exists".to_owned(),
                expected: "a boolean".to_owned(),
            }
        );
    }

    #[test]
    fn parse_refuses_an_unknown_operator_at_either_level() {
        // §6.2: a name the language does not define is unknown at either level. A
        // defined name at the wrong level is refused as misplaced, not unknown.
        for (input, operator) in [
            (json!({"$foo": 1}), "$foo"),
            (json!({"x": {"$foo": 1}}), "$foo"),
        ] {
            assert_eq!(
                refused(input.clone()),
                Reject::UnknownPredicateOperator {
                    operator: operator.to_owned(),
                },
                "{input}"
            );
        }
    }

    #[test]
    fn parse_refuses_a_clause_inside_a_condition_object_showing_its_place() {
        for (operand, shown) in [
            (
                json!({"$and": []}),
                r#"{"$and": [{"<field>": <condition>}, ...]}"#,
            ),
            (
                json!({"$or": []}),
                r#"{"$or": [{"<field>": <condition>}, ...]}"#,
            ),
            (
                json!({"$not": {"$eq": 1}}),
                r#"{"$not": {"<field>": <condition>}}"#,
            ),
            (
                json!({"$some": {"follow": "*"}}),
                r#"{"$some": {"follow": ["<field>"]}}"#,
            ),
        ] {
            let message = refused(json!({ "x": operand })).to_string();

            assert!(
                message.contains("belongs beside the fields") && message.ends_with(shown),
                "{operand}: {message}"
            );
        }
    }

    #[test]
    fn the_clauses_evaluate_as_the_identities_say() {
        // §6.3: `And` of nothing is true, `Or` of nothing is false, and `Not`
        // negates its one predicate.
        let entity = json!({"rec_id": "a", "status": "open"});
        let open = field("status", vec![Condition::Eq(json!("open"))]);

        assert!(Predicate::And(Vec::new()).holds(&entity));
        assert!(!Predicate::Or(Vec::new()).holds(&entity));
        assert!(Predicate::And(vec![open.clone()]).holds(&entity));
        assert!(Predicate::Or(vec![Predicate::Or(Vec::new()), open.clone()]).holds(&entity));
        assert!(!Predicate::Not(Box::new(open.clone())).holds(&entity));
        assert!(Predicate::Not(Box::new(Predicate::Not(Box::new(open)))).holds(&entity));
    }

    #[test]
    fn each_operator_holds_exactly_where_the_table_says() {
        // §6.3's rows, including `$ne`'s "a missing field does not match" and
        // `$contains`'s "other combinations do not match".
        let entity = json!({
            "rec_id": "a",
            "type": "question",
            "tags": ["open", {"k": 2}],
            "count": 3,
            "body": null,
        });

        assert!(field("type", vec![Condition::Eq(json!("question"))]).holds(&entity));
        assert!(!field("type", vec![Condition::Eq(json!("decision"))]).holds(&entity));

        assert!(field("type", vec![Condition::Ne(json!("decision"))]).holds(&entity));
        assert!(!field("type", vec![Condition::Ne(json!("question"))]).holds(&entity));
        // `$ne` needs the field present: absent is not "not equal".
        assert!(!field("absent", vec![Condition::Ne(json!(null))]).holds(&entity));

        assert!(
            field(
                "type",
                vec![Condition::In(vec![json!("decision"), json!("question")])]
            )
            .holds(&entity)
        );
        assert!(!field("type", vec![Condition::In(vec![json!("decision")])]).holds(&entity));

        assert!(field("body", vec![Condition::Exists(true)]).holds(&entity));
        assert!(!field("body", vec![Condition::Exists(false)]).holds(&entity));
        assert!(field("absent", vec![Condition::Exists(false)]).holds(&entity));
        assert!(!field("absent", vec![Condition::Exists(true)]).holds(&entity));

        // `$contains` on a string field is a substring test.
        assert!(field("type", vec![Condition::Contains(json!("uest"))]).holds(&entity));
        assert!(!field("type", vec![Condition::Contains(json!("answer"))]).holds(&entity));
        // On an array field it is structural membership, object members included.
        assert!(field("tags", vec![Condition::Contains(json!({"k": 2}))]).holds(&entity));
        assert!(!field("tags", vec![Condition::Contains(json!("closed"))]).holds(&entity));
        // Every other combination does not match, and does not refuse either: a
        // number field answers no `$contains`, and a string field with a
        // non-string operand answers none — `$contains` never coerces.
        assert!(!field("count", vec![Condition::Contains(json!("3"))]).holds(&entity));
        assert!(!field("count", vec![Condition::Contains(json!(3))]).holds(&entity));
        assert!(!field("type", vec![Condition::Contains(json!(3))]).holds(&entity));
        assert!(!field("body", vec![Condition::Contains(json!(null))]).holds(&entity));
    }

    #[test]
    fn missing_and_present_null_are_different_fields() {
        // §6.3: present `null` is present, and presence is what `$exists`
        // decides; a missing field fails every operator but `$exists`.
        let absent = json!({"rec_id": "a"});
        let null = json!({"rec_id": "a", "f": null});

        assert!(field("f", vec![Condition::Exists(true)]).holds(&null));
        assert!(field("f", vec![Condition::Exists(false)]).holds(&absent));
        assert!(field("f", vec![Condition::Eq(json!(null))]).holds(&null));
        assert!(!field("f", vec![Condition::Eq(json!(null))]).holds(&absent));
        assert!(!field("f", vec![Condition::Ne(json!(null))]).holds(&null));
        assert!(!field("f", vec![Condition::Ne(json!(null))]).holds(&absent));
    }

    #[test]
    fn structural_equality_is_serde_json_equality() {
        // §6.3: no new comparator. Object key order is irrelevant, and an
        // integer is distinct from its float spelling, so `1` does not match
        // `1.0`.
        let object = serde_json::from_str::<Value>(r#"{"b": 2, "a": 1}"#).expect("a JSON object");

        assert!(
            field("meta", vec![Condition::Eq(json!({"a": 1, "b": 2}))])
                .holds(&json!({"meta": object}))
        );
        assert!(field("n", vec![Condition::Eq(json!(1))]).holds(&json!({"n": 1})));
        assert!(!field("n", vec![Condition::Eq(json!(1.0))]).holds(&json!({"n": 1})));
        assert!(field("n", vec![Condition::Eq(json!(1.0))]).holds(&json!({"n": 1.0})));
    }

    #[test]
    fn a_non_object_entity_carries_no_field() {
        // §6.3: fields are looked up among the entity object's members, so a
        // non-object entity treats every field as absent.
        for entity in [json!([]), json!("a"), json!(1), json!(null)] {
            assert!(field("f", vec![Condition::Exists(false)]).holds(&entity));
            assert!(!field("f", vec![Condition::Exists(true)]).holds(&entity));
            assert!(Predicate::And(Vec::new()).holds(&entity));
        }
    }

    /// One condition object per reachable branch of §2, with the `contradiction`
    /// sentence §3 pins for it.
    fn contradiction_branches() -> impl Iterator<Item = (Value, &'static str)> {
        [
            (json!({ "$in": [] }), "$in is given an empty list"),
            (
                json!({ "$exists": false, "$eq": "open" }),
                "$exists: false beside any other condition",
            ),
            (
                json!({ "$eq": "open", "$ne": "open" }),
                "$eq and $ne are given the same value",
            ),
            (
                json!({ "$eq": "open", "$in": ["closed"] }),
                "$in does not list the $eq value",
            ),
            (
                json!({ "$eq": "open", "$contains": "zzz" }),
                "$contains is not satisfied by the $eq value",
            ),
            (
                json!({ "$ne": "open", "$in": ["open"] }),
                "$ne contradicts every value $in lists",
            ),
            (
                json!({ "$contains": "zzz", "$in": ["open"] }),
                "$contains is not satisfied by any value $in lists",
            ),
        ]
        .into_iter()
    }

    #[test]
    fn parse_refuses_a_contradiction_naming_the_field_and_the_reason() {
        // §3: one sentence per branch, pinned text — a contract, not wording.
        //
        // A caller composing a predicate at runtime from variables can now
        // synthesise a contradiction and get exit 2 where it previously got an
        // empty result; a computed `$in` list that happens to be empty is the
        // common shape. `from: []` remains the documented spelling for an
        // intentional empty result (DEC-027, §7).
        for (conditions, contradiction) in contradiction_branches() {
            let input = json!({ "status": conditions });

            assert_eq!(
                refused(input.clone()),
                Reject::ContradictoryFieldConditions {
                    field: "status".to_owned(),
                    contradiction: contradiction.to_owned(),
                },
                "{input}"
            );
        }

        // The field is named once, by the frame, and the reason once, by the
        // clause: the whole rendered refusal.
        assert_eq!(
            refused(json!({ "status": { "$eq": 1, "$ne": 1 } })).to_string(),
            "field status cannot be satisfied: $eq and $ne are given the same value"
        );
    }

    #[test]
    fn a_contradiction_is_refused_only_where_it_is_demanded() {
        // §2: demand is propagated, not counted. A conjunct must hold if the
        // `And` must, `Not` flips demand, and an `Or` reaches its children only
        // when it must not hold.
        let contradiction = || json!({ "status": { "$eq": "open", "$ne": "open" } });
        let sentence = "$eq and $ne are given the same value";

        for input in [
            // The root is demanded.
            contradiction(),
            // `And` passes demand down.
            json!({ "$and": [contradiction()] }),
            // Two `$not`s restore demand.
            json!({ "$not": { "$not": contradiction() } }),
        ] {
            assert_eq!(
                refused(input.clone()),
                Reject::ContradictoryFieldConditions {
                    field: "status".to_owned(),
                    contradiction: sentence.to_owned(),
                },
                "{input}"
            );
        }

        for input in [
            // One `$not`: a false inner predicate makes `$not` true.
            json!({ "$not": contradiction() }),
            // A must-hold `$or` still has its other disjuncts to decide.
            json!({ "$or": [contradiction()] }),
            // A `$not` over an `And` leaves the conjuncts undemanded.
            json!({ "$not": { "$and": [contradiction()] } }),
            // A `$not` over a must-hold `$or` reaches the `Or` demanded false,
            // and an `Or` that must not hold hands its children `false`.
            json!({ "$not": { "$or": [contradiction()] } }),
        ] {
            parse(&input).expect("the predicate has an answer, so it is not refused");
        }
    }

    #[test]
    fn parse_accepts_satisfiable_combinations() {
        // §5's positive controls: each would fail if the rule were widened.
        for conditions in [
            json!({ "$eq": 1, "$in": [1] }),
            json!({ "$eq": "open", "$contains": "pen" }),
            json!({ "$ne": 1, "$in": [2] }),
            json!({ "$exists": true, "$eq": 1 }),
            json!({ "$contains": "pen" }),
            json!({ "$in": ["open"], "$contains": "pen" }),
            json!({ "$ne": 1 }),
        ] {
            let input = json!({ "f": conditions });

            parse(&input).expect("some value satisfies these conditions");
        }

        // §2 step 2 refuses `$exists:false` *beside* another condition, and
        // that "beside" is the whole rule: alone, it is satisfied by every
        // entity without the field.
        parse(&json!({ "f": { "$exists": false } })).expect("absence is satisfiable");
    }

    #[test]
    fn the_sentence_is_chosen_by_the_fixed_order() {
        // §2 fixes the order — `$in []`, `$exists:false`, then `$eq` deciding
        // `$ne`, `$in`, `$contains`, else `$in` deciding `$ne` then `$contains`.
        // The object's keys are lexical (`serde_json` keeps a `BTreeMap`), so a
        // list-order implementation would reach `$contains` before `$ne` here.
        for (conditions, contradiction) in [
            (
                json!({ "$eq": 1, "$ne": 1, "$contains": "z" }),
                "$eq and $ne are given the same value",
            ),
            // `$contains` before `$in` would report the wrong step-3 branch.
            (
                json!({ "$eq": "a", "$in": ["b"], "$contains": "zzz" }),
                "$in does not list the $eq value",
            ),
            // Step 4 applies `$ne` before `$contains`.
            (
                json!({ "$in": ["a"], "$ne": "a", "$contains": "zzz" }),
                "$ne contradicts every value $in lists",
            ),
            (
                json!({ "$in": ["a"], "$ne": "b", "$contains": "zzz" }),
                "$contains is not satisfied by any value $in lists",
            ),
            // The same `$in` list in both array orders: the sentence depends on
            // neither the caller's order nor the object's key order.
            (
                json!({ "$in": ["a", "b"], "$contains": "zzz" }),
                "$contains is not satisfied by any value $in lists",
            ),
            (
                json!({ "$in": ["b", "a"], "$contains": "zzz" }),
                "$contains is not satisfied by any value $in lists",
            ),
            // Cross-step precedence: step 1 before step 2 before step 3.
            (
                json!({ "$in": [], "$exists": false }),
                "$in is given an empty list",
            ),
            (
                json!({ "$eq": 1, "$ne": 1, "$exists": false }),
                "$exists: false beside any other condition",
            ),
            // Evaluation, not a second semantics: `1` and `1.0` are distinct
            // under `serde_json` equality, so the `$in` list does not hold the
            // pinned value — and the integer list beside it does.
            (
                json!({ "$eq": 1, "$in": [1.0] }),
                "$in does not list the $eq value",
            ),
        ] {
            let input = json!({ "status": conditions });

            assert_eq!(
                refused(input.clone()),
                Reject::ContradictoryFieldConditions {
                    field: "status".to_owned(),
                    contradiction: contradiction.to_owned(),
                },
                "{input}"
            );
        }

        parse(&json!({ "status": { "$eq": 1, "$in": [1] } }))
            .expect("the integer list holds the pinned value");
    }

    #[test]
    fn a_contradiction_spanning_and_clauses_is_not_refused() {
        // A pin. §2 checks one field's condition list, so a contradiction split
        // across `$and` clauses is out of scope by decision (DEC-027).
        // Breaking this test is a decision, not a cleanup.
        parse(&json!({ "$and": [{ "f": { "$eq": 1 } }, { "f": { "$ne": 1 } }] }))
            .expect("the check is inside one field's list by construction");
    }

    #[test]
    fn a_single_disjunct_or_is_not_refused() {
        // A pin. A must-hold `$or` stops the walk, so its disjuncts are not
        // analysed and this shape — which does empty the query — is accepted.
        // Closing it alone would imply the rest of `$or` is analysed (§7), and
        // `{"$or": []}` staying legal (false, selecting nothing) is part of the
        // same decision. Breaking this test is a decision, not a cleanup.
        parse(&json!({ "$or": [{ "f": { "$eq": 1, "$ne": 1 } }] }))
            .expect("a must-hold `$or` stops the walk");
        parse(&json!({ "$or": [] })).expect("an empty `$or` is false, and legal");
    }

    #[test]
    fn an_unbounded_contains_is_not_refused() {
        // A pin. `$contains` over a value the request does not bound has no
        // finite answer, so it is the one shape the rule cannot decide; the test
        // says it is a limit, not an oversight (§7, DEC-027).
        // Breaking this test is a decision, not a cleanup.
        parse(&json!({ "f": { "$contains": "zzz" } }))
            .expect("an unbounded `$contains` is not provable either way");
        parse(&json!({ "f": { "$contains": "zzz", "$ne": 1 } }))
            .expect("`$ne` does not bound the field to a value");
    }

    const OPERATORS: [&str; 4] = ["$gt", "$gte", "$lt", "$lte"];

    fn contradicted(conditions: Value) -> String {
        match refused(json!({ "f": conditions })) {
            Reject::ContradictoryFieldConditions { contradiction, .. } => contradiction,
            other => panic!("expected a contradiction, got {other:?}"),
        }
    }

    #[test]
    fn a_bound_takes_only_a_number_or_a_string() {
        for operator in OPERATORS {
            for operand in [json!(null), json!(true), json!([1]), json!({"a": 1})] {
                let condition = json!({ "f": { operator: operand } });

                for input in [condition.clone(), json!({ "$not": condition })] {
                    assert_eq!(
                        refused(input.clone()),
                        Reject::InvalidPredicateValue {
                            operator: operator.to_owned(),
                            expected: "a number or a string".to_owned(),
                        },
                        "{input}"
                    );
                }
            }

            // Out of place it is a defined operator, not an unknown name.
            assert_eq!(
                refused(json!({ operator: 1 })),
                Reject::MisplacedPredicateOperator {
                    operator: operator.to_owned(),
                }
            );
        }
    }

    #[test]
    fn a_pinned_value_must_satisfy_each_bound() {
        for (conditions, sentence) in [
            (
                json!({ "$eq": 2, "$gt": 2 }),
                "$gt is not satisfied by the $eq value",
            ),
            (
                json!({ "$eq": 2, "$gte": 3 }),
                "$gte is not satisfied by the $eq value",
            ),
            (
                json!({ "$eq": 2, "$lt": 2 }),
                "$lt is not satisfied by the $eq value",
            ),
            (
                json!({ "$eq": 2, "$lte": 1 }),
                "$lte is not satisfied by the $eq value",
            ),
            // A bound never holds across types.
            (
                json!({ "$eq": "2", "$gt": 1 }),
                "$gt is not satisfied by the $eq value",
            ),
            (
                json!({ "$eq": 2, "$ne": 2, "$gt": 2 }),
                "$eq and $ne are given the same value",
            ),
            (
                json!({ "$eq": 2, "$in": [1], "$gt": 2 }),
                "$in does not list the $eq value",
            ),
        ] {
            assert_eq!(contradicted(conditions.clone()), sentence, "{conditions}");
        }
    }

    #[test]
    fn some_listed_value_must_satisfy_each_bound() {
        for (conditions, sentence) in [
            (
                json!({ "$in": [1, 2], "$gt": 2 }),
                "$gt is not satisfied by any value $in lists",
            ),
            (
                json!({ "$in": [1, 2], "$gte": 3 }),
                "$gte is not satisfied by any value $in lists",
            ),
            (
                json!({ "$in": [1, 2], "$lt": 1 }),
                "$lt is not satisfied by any value $in lists",
            ),
            (
                json!({ "$in": [1, 2], "$lte": 0 }),
                "$lte is not satisfied by any value $in lists",
            ),
            // Only the members `$ne` leaves are witnesses.
            (
                json!({ "$in": [1, 9], "$ne": 9, "$gt": 2 }),
                "$gt is not satisfied by any value $in lists",
            ),
            (
                json!({ "$in": [9], "$ne": 9, "$gt": 2 }),
                "$ne contradicts every value $in lists",
            ),
        ] {
            assert_eq!(contradicted(conditions.clone()), sentence, "{conditions}");
        }
    }

    #[test]
    fn the_first_failed_operator_in_the_fixed_order_is_named_however_they_are_listed() {
        // Every condition here fails of "a". Dropping them from the front, one at
        // a time, walks the whole order. A JSON object cannot permute its keys,
        // so the condition list is reversed directly.
        let order = [
            ("$contains", json!("zz")),
            ("$refers", json!("b")),
            ("$gt", json!("b")),
            ("$gte", json!("b")),
            ("$lt", json!("a")),
            ("$lte", json!("0")),
            ("$elemMatch", json!({})),
        ];

        for (pin, operand, ending) in [
            ("$eq", json!("a"), "the $eq value"),
            ("$in", json!(["a"]), "any value $in lists"),
        ] {
            for start in 0..order.len() {
                let mut members = Map::from_iter([(pin.to_owned(), operand.clone())]);
                members.extend(
                    order[start..]
                        .iter()
                        .map(|(name, value)| ((*name).to_owned(), value.clone())),
                );
                let mut conditions = members
                    .iter()
                    .map(|(name, value)| parse_condition(name, value).expect("a valid operand"))
                    .collect::<Vec<_>>();
                let sentence = format!("{} is not satisfied by {ending}", order[start].0);

                assert_eq!(contradiction(&conditions), Some(sentence.clone()));
                conditions.reverse();
                assert_eq!(contradiction(&conditions), Some(sentence));
            }
        }
    }

    #[test]
    fn a_bound_is_refused_only_where_it_cannot_be_witnessed_and_is_demanded() {
        for conditions in [
            json!({ "$eq": 2, "$gte": 2, "$lte": 2 }),
            // Each condition finds its own witness.
            json!({ "$in": [1, 9], "$gt": 2, "$lt": 8 }),
            // Crossed bounds with nothing to bound the field: false, not refused.
            json!({ "$gt": 8, "$lt": 2 }),
            json!({ "$ne": 1, "$gt": 8, "$lt": 2 }),
        ] {
            parse(&json!({ "f": conditions })).expect("not provably impossible");
        }

        let impossible = json!({ "n": { "$eq": 2, "$gt": 2 } });
        refused(impossible.clone());
        parse(&json!({ "$not": impossible })).expect("one negation undemands the field");
        refused(json!({ "$not": { "$not": impossible } }));
    }
}

#[cfg(test)]
mod properties {
    use super::*;
    use crate::entity::Entities;
    use crate::id::Id;
    use crate::relation;
    use proptest::prelude::*;
    use serde_json::json;

    /// Entities the leaves tell apart, among them one with no neighbour, one that is
    /// its own, and one that refers only to what is not stored. Then one for each of
    /// [`embedding`]'s values, in its `x`.
    fn store() -> Entities {
        let embedding = embedding()
            .into_iter()
            .enumerate()
            .map(|(place, x)| json!({"rec_id": format!("x{place}"), "x": x}));

        [
            json!({"rec_id": "a"}),
            json!({"rec_id": "b", "y": 1, "r": {"rec_id": "c"}}),
            json!({"rec_id": "c", "y": 2, "r": [{"rec_id": "b"}, {"rec_id": "e"}]}),
            json!({"rec_id": "d", "z": 1, "r": {"rec_id": "gone"}}),
            json!({"rec_id": "e", "y": 1, "z": 1, "r": {"rec_id": "e"}}),
        ]
        .into_iter()
        .chain(embedding)
        .map(|entity| (Id::new(entity["rec_id"].as_str().expect("an id")), entity))
        .collect()
    }

    /// Values of a field that `$elemMatch` tells apart: with no candidate, with one or
    /// several, referring to what is stored and what is not, and holding an `x` in turn.
    fn embedding() -> Vec<Value> {
        vec![
            json!(1),
            json!([]),
            json!({"y": 1}),
            json!([{"y": 2}, {"z": 1}]),
            json!([{"y": 1, "r": {"rec_id": "b"}}]),
            json!([{"y": 1, "r": {"rec_id": "gone"}}, {"rec_id": "b"}]),
            json!([{"x": {"y": 1}}, {"x": [{"y": 2, "r": {"rec_id": "c"}}]}]),
        ]
    }

    /// Predicate objects for `scope`, at most `depth` clauses deep, over leaves that are
    /// true of every candidate, of some and of none. Only an entity is asked `backlinks`.
    fn predicate(scope: Scope, depth: u32) -> BoxedStrategy<Value> {
        let leaf = prop_oneof![
            Just(json!({})),
            Just(json!({"y": 1})),
            Just(json!({"z": 1})),
            Just(json!({"r": {"$refers": "b"}})),
            Just(json!({"y": {"$eq": 1, "$ne": 1}})),
        ];

        if depth == 0 {
            return leaf.boxed();
        }

        let inner = predicate(scope, depth - 1);
        let operands = prop::collection::vec(inner.clone(), 0..3);
        let direction = match scope {
            Scope::Entity => prop_oneof![Just("follow"), Just("backlinks")].boxed(),
            Scope::Embedded => Just("follow").boxed(),
        };

        // Weighted towards an `$elemMatch` with a `$some` in it: the one combination a
        // bounded value must not decide.
        prop_oneof![
            1 => leaf,
            1 => operands.clone().prop_map(|all| json!({"$and": all})),
            1 => operands.prop_map(|any| json!({"$or": any})),
            1 => inner.prop_map(|negated| json!({"$not": negated})),
            2 => (direction, predicate(Scope::Entity, depth - 1)).prop_map(
                |(direction, inner)| json!({"$some": {direction: ["r"], "where": inner}})
            ),
            3 => (beside_elem_match(), predicate(Scope::Embedded, depth - 1)).prop_map(
                |(mut conditions, inner)| {
                    conditions.insert("$elemMatch".to_owned(), inner);
                    json!({ "x": conditions })
                }
            ),
        ]
        .boxed()
    }

    /// The conditions an `$elemMatch` sits beside: none, or what bounds its field.
    fn beside_elem_match() -> impl Strategy<Value = Map<String, Value>> {
        let value = prop::sample::select(embedding());
        let beside = |operator: &str, operand| Map::from_iter([(operator.to_owned(), operand)]);

        prop_oneof![
            Just(Map::new()),
            value.clone().prop_map(move |pinned| beside("$eq", pinned)),
            prop::collection::vec(value, 1..3)
                .prop_map(move |listed| beside("$in", Value::Array(listed))),
        ]
    }

    /// The same claim for every pair of one field's operators, over a pool in which
    /// each pair has a value that satisfies it if any value can.
    #[test]
    fn a_refused_pair_of_conditions_holds_of_no_value() {
        let values = [
            json!(null),
            json!(1),
            json!(2),
            json!("a"),
            json!("ab"),
            json!(["a", 1]),
            json!({"rec_id": "b"}),
            json!([{"rec_id": "b"}, "a"]),
            json!({"n": 1}),
            json!([{"n": 1}, {"n": 2}]),
            json!(["a", {"rec_id": "b"}, {"n": 2}]),
        ];
        let mut conditions = vec![
            ("$exists", json!(true)),
            ("$exists", json!(false)),
            ("$in", json!([])),
            ("$in", json!([1, "a"])),
            ("$contains", json!("a")),
            ("$refers", json!("b")),
            ("$elemMatch", json!({})),
            ("$elemMatch", json!({"n": 2})),
            ("$elemMatch", json!({"$not": {"n": 1}})),
            ("$elemMatch", json!({"$not": {"$some": {"follow": "*"}}})),
        ];
        for value in &values {
            conditions.extend([("$eq", value.clone()), ("$ne", value.clone())]);
        }
        for bound in [json!(1), json!(2), json!("a"), json!("ab")] {
            for operator in ["$gt", "$gte", "$lt", "$lte"] {
                conditions.push((operator, bound.clone()));
            }
        }
        let entities: Vec<Value> = std::iter::once(json!({"rec_id": "e"}))
            .chain(values.map(|value| json!({"rec_id": "e", "y": value})))
            .collect();

        let store = Entities::new();

        for (left, first) in &conditions {
            for (right, second) in &conditions {
                let request = json!({"y": {*left: first, *right: second}});
                let predicate =
                    parse_predicate(request.as_object().expect("an object"), Scope::Entity)
                        .expect("the predicate is well formed");
                if refusal(&predicate, true).is_none() {
                    continue;
                }

                let predicate = relation::resolve(&predicate, &store);
                for entity in &entities {
                    assert!(!predicate.holds(entity), "{request} holds of {entity}");
                }
            }
        }
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(4096))]

        /// DEC-027's soundness claim: no refused predicate has an answer.
        #[test]
        fn a_refused_predicate_holds_of_no_entity(value in predicate(Scope::Entity, 4)) {
            let members = value.as_object().expect("a predicate is an object");
            let predicate = parse_predicate(members, Scope::Entity)
                .expect("the predicate is well formed");

            if refusal(&predicate, true).is_some() {
                let store = store();
                let predicate = relation::resolve(&predicate, &store);

                for entity in store.values() {
                    prop_assert!(!predicate.holds(entity), "{value} holds of {entity}");
                }
            }
        }
    }
}
