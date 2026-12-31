//! Counts what a store uses: its types, their fields, the relations between types,
//! and the values that look like a vocabulary (DEC-060).
//!
//! The whole store is read and nothing is cut, so a type, field or relation the
//! census does not list is not used. Values carry no such promise: [`values`] leaves
//! out any field whose strings read as text and not as a vocabulary.
//!
//! References are read only through [`scan_refs`], as a walk reads them.

use std::cmp::Reverse;
use std::collections::BTreeMap;

use serde_json::{Value, json};

use crate::declare::Entities;
use crate::entity::{ENTITY_ID, is_reserved_time, scan_refs};

/// The field that names an entity's type, by the convention the guide teaches.
const TYPE: &str = "type";

/// An entity's `type`, or `None` when it has none or one that is not a string. An
/// id is never read for a type.
type Type<'a> = Option<&'a str>;

/// References to stored entities, by field, then source type, then target type. They
/// nest because a store uses few fields between many types, and a row per relation
/// would repeat each name.
type Relations<'a> = BTreeMap<&'a str, BTreeMap<&'a str, Counts<&'a str>>>;

/// A reference to nothing stored, as its source type and field.
type Dangling<'a> = (Type<'a>, &'a str);

/// How often each key occurs, in key order.
type Counts<K> = BTreeMap<K, usize>;

/// The census of `store`, as the reply `receptacle census` prints.
pub fn census(store: &Entities) -> Value {
    let (relations, dangling) = references(store);

    json!({
        "entities": store.len(),
        "types": types(store),
        "relations": relations,
        "dangling": largest_first(dangling, |count| *count)
            .map(|((source, field), count)| {
                json!({"source": source, "field": field, "count": count})
            })
            .collect::<Value>(),
        "values": values(store),
    })
}

/// Each type, with its entities and how many of them carry each field.
fn types(store: &Entities) -> Value {
    let mut types: BTreeMap<Type, (usize, Counts<&str>)> = BTreeMap::new();

    for entity in store.values() {
        let (count, fields) = types.entry(type_of(entity)).or_default();
        *count += 1;

        for (field, _) in caller_fields(entity) {
            *fields.entry(field).or_default() += 1;
        }
    }

    largest_first(types, |(count, _)| *count)
        .map(|(r#type, (count, fields))| json!({"type": r#type, "count": count, "fields": fields}))
        .collect()
}

/// Every reference occurrence, counted by whether its target is stored.
fn references(store: &Entities) -> (Relations<'_>, Counts<Dangling<'_>>) {
    let mut relations = Relations::new();
    let mut dangling = Counts::new();

    for entity in store.values() {
        let source = type_of(entity);

        for (field, target) in scan_refs(entity) {
            let count = match store.get(target) {
                Some(target) => relations
                    .entry(field)
                    .or_default()
                    .entry(type_key(source))
                    .or_default()
                    .entry(type_key(type_of(target)))
                    .or_default(),
                None => dangling.entry((source, field)).or_default(),
            };
            *count += 1;
        }
    }

    (relations, dangling)
}

/// The one-word values of each field whose values are used at least twice each on
/// average, which keeps out paths, hashes and one-word titles.
///
/// `type` is left out because [`types`] reports it.
fn values(store: &Entities) -> BTreeMap<&str, Counts<&str>> {
    let mut values: BTreeMap<&str, Counts<&str>> = BTreeMap::new();

    for (field, value) in store.values().flat_map(caller_fields) {
        if field != TYPE {
            for word in one_word_values(value) {
                *values.entry(field).or_default().entry(word).or_default() += 1;
            }
        }
    }

    values.retain(|_, uses| uses.values().sum::<usize>() >= 2 * uses.len());

    values
}

fn type_of(entity: &Value) -> Type<'_> {
    entity.get(TYPE).and_then(Value::as_str)
}

/// `type` as a JSON key, which cannot be null. A type named "null" shares the key.
fn type_key(r#type: Type<'_>) -> &str {
    r#type.unwrap_or("null")
}

/// An entity's top-level fields but its id and the times receptacle records.
fn caller_fields(entity: &Value) -> impl Iterator<Item = (&str, &Value)> {
    entity
        .as_object()
        .into_iter()
        .flatten()
        .map(|(field, value)| (field.as_str(), value))
        .filter(|(field, _)| *field != ENTITY_ID && !is_reserved_time(field))
}

/// The nonempty strings without whitespace that `value` is, or holds as an array's
/// items.
fn one_word_values(value: &Value) -> impl Iterator<Item = &str> {
    value
        .as_array()
        .map_or(std::slice::from_ref(value), Vec::as_slice)
        .iter()
        .filter_map(Value::as_str)
        .filter(|text| !text.is_empty() && !text.contains(char::is_whitespace))
}

/// The entries of `counted` by descending `count`, equal counts in key order.
fn largest_first<K: Ord, V>(
    counted: BTreeMap<K, V>,
    count: impl Fn(&V) -> usize,
) -> impl Iterator<Item = (K, V)> {
    let mut entries: Vec<(K, V)> = counted.into_iter().collect();
    entries.sort_by_key(|(_, counted)| Reverse(count(counted)));

    entries.into_iter()
}
