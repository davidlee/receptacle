//! Answers the `$some` clauses of a predicate: which entities have a matching
//! neighbour (DEC-059).
//!
//! [`crate::predicate`] tests one entity and never sees the store. A clause is about
//! other entities, so [`resolve`] turns each into a test of the candidate alone before
//! any entity is tested, innermost clause first. A clause therefore costs a fixed number
//! of passes over the store, however many entities are tested and however deep clauses
//! nest.
//!
//! References are read only through [`scan_refs`], as a walk reads them. No budget
//! applies, so an answer of "none" is complete.

use crate::entity::{Entities, scan_refs};
use crate::predicate::{Direction, Ids, Neighbour, Predicate, Resolved};

/// `predicate` with each `$some` clause replaced by its answer from `store`.
pub fn resolve<'a>(predicate: &Predicate, store: &'a Entities) -> Predicate<Resolved<'a>> {
    predicate.map_some(&|neighbour| answer(neighbour, store))
}

/// What to look for on a candidate to know it has a neighbour as `asked`.
///
/// An outgoing clause is answered with the neighbours themselves, because its candidate
/// may be an embedded object, which only its own references can identify. A dangling
/// reference names no stored entity, so it names no neighbour.
///
/// An incoming clause is answered with the entities referred to. It may also collect ids
/// that only dangling references name. They are no stored entity's, so nothing tested
/// can match them.
fn answer<'a>(asked: &Neighbour, store: &'a Entities) -> Resolved<'a> {
    let r#where = resolve(&asked.r#where, store);
    let neighbours: Ids<'a> = store
        .iter()
        .filter(|(_, entity)| r#where.holds(entity))
        .map(|(id, _)| id.as_str())
        .collect();

    match asked.direction {
        Direction::Follow => Resolved::Follow {
            fields: asked.fields.clone(),
            neighbours,
        },
        Direction::Backlinks => Resolved::Backlinks(
            store
                .iter()
                .filter(|(source, _)| neighbours.contains(source.as_str()))
                .flat_map(|(_, entity)| scan_refs(entity))
                .filter(|(field, _)| asked.fields.includes(field))
                .map(|(_, target)| target)
                .collect(),
        ),
    }
}
