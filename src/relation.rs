//! Answers the `$some` clauses of a predicate: which entities have a matching
//! neighbour (DEC-059).
//!
//! [`crate::predicate`] tests one entity and never sees the store. A clause is about
//! other entities, so [`resolve`] turns each into the set of ids it holds of before any
//! entity is tested, innermost clause first. A clause therefore costs a fixed number of
//! passes over the store, however many entities are tested and however deep clauses nest.
//!
//! References are read only through [`scan_refs`], as a walk reads them. No budget
//! applies, so an answer of "none" is complete.

use crate::declare::Entities;
use crate::entity::scan_refs;
use crate::predicate::{Direction, Ids, Neighbour, Predicate};

/// `predicate` with each `$some` clause replaced by the ids it holds of in `store`.
pub fn resolve<'a>(predicate: &Predicate, store: &'a Entities) -> Predicate<Ids<'a>> {
    predicate.map_some(&|neighbour| holders(neighbour, store))
}

/// The ids of the entities with at least one neighbour as `asked`.
///
/// An incoming clause may also collect ids that only dangling references name. They are
/// no stored entity's, so nothing tested can match them.
fn holders<'a>(asked: &Neighbour, store: &'a Entities) -> Ids<'a> {
    let r#where = resolve(&asked.r#where, store);
    let matching: Ids<'a> = store
        .iter()
        .filter(|(_, entity)| r#where.holds(entity))
        .map(|(id, _)| id.as_str())
        .collect();

    let references = store.iter().flat_map(|(source, entity)| {
        scan_refs(entity)
            .filter(|(field, _)| asked.fields.includes(field))
            .map(|(_, target)| (source.as_str(), target))
    });

    match asked.direction {
        Direction::Follow => references
            .filter(|(_, target)| matching.contains(target))
            .map(|(source, _)| source)
            .collect(),
        Direction::Backlinks => references
            .filter(|(source, _)| matching.contains(source))
            .map(|(_, target)| target)
            .collect(),
    }
}
