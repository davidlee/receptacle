//! `replace`: changing part of one stored text without resending it (DEC-050).
//!
//! As with [`crate::append`], the result is an ordinary declaration of the
//! field's new value, so [`declare::apply`](crate::declare::apply) stays the only
//! write path.

use serde_json::{Map, Value};

use crate::declare::{Batch, Entities, stored_entity};
use crate::entity::{Decl, ENTITY_ID, refuse_reserved_time};
use crate::error::Reject;
use crate::id::Id;

/// One text to find, and the text that takes its place.
#[derive(Clone, Debug, PartialEq)]
struct Replacement {
    old: String,
    new: String,
}

/// One validated replace: the replacements to make, in order, in one text field
/// of one entity.
#[derive(Clone, Debug, PartialEq)]
pub struct Replace {
    id: Id,
    field: String,
    replacements: Vec<Replacement>,
}

impl Replace {
    /// Reads `{"old": TEXT, "new": TEXT}` or a nonempty array of them, and refuses
    /// the identity field and the reserved names.
    pub fn new(id: Id, field: String, input: Value) -> Result<Self, Reject> {
        if field == ENTITY_ID {
            return Err(Reject::IdentityIsFixed);
        }

        refuse_reserved_time(&field)?;

        let items = match input {
            Value::Array(items) => items,
            one => vec![one],
        };

        if items.is_empty() {
            return Err(Reject::NotAReplacement);
        }

        Ok(Self {
            id,
            field,
            replacements: items
                .iter()
                .map(Replacement::parse)
                .collect::<Result<_, _>>()?,
        })
    }

    /// The declaration this replace amounts to against `store`.
    pub fn declaration(&self, store: &Entities) -> Result<Batch, Reject> {
        let value = stored_entity(store, &self.id)?
            .get(&self.field)
            .ok_or_else(|| Reject::NoSuchField {
                id: self.id.to_string(),
                field: self.field.clone(),
            })?;
        let stored = value.as_str().ok_or_else(|| Reject::FieldNotText {
            id: self.id.to_string(),
            field: self.field.clone(),
        })?;

        let text = self.replacements.iter().enumerate().try_fold(
            stored.to_owned(),
            |text, (index, replacement)| {
                replacement
                    .apply(&text)
                    .map_err(|found| Reject::OldTextNotUnique {
                        position: index + 1,
                        found,
                    })
            },
        )?;

        Ok(Batch {
            generated: Vec::new(),
            declarations: vec![Decl::set(self.id.clone(), &self.field, Value::from(text))?],
            missing: Vec::new(),
        })
    }
}

impl Replacement {
    fn parse(value: &Value) -> Result<Self, Reject> {
        let members = value
            .as_object()
            .filter(|members| members.len() == 2)
            .ok_or(Reject::NotAReplacement)?;
        let old = text_member(members, "old")?;
        let new = text_member(members, "new")?;

        if old.is_empty() {
            return Err(Reject::EmptyOldText);
        }

        Ok(Self { old, new })
    }

    /// `text` with its one occurrence of `old` replaced, or how many times `old`
    /// occurs when that is not once.
    fn apply(&self, text: &str) -> Result<String, usize> {
        let places = occurrences(text, &self.old);

        match places.as_slice() {
            [start] => Ok([&text[..*start], &self.new, &text[start + self.old.len()..]].concat()),
            _ => Err(places.len()),
        }
    }
}

fn text_member(members: &Map<String, Value>, name: &str) -> Result<String, Reject> {
    members
        .get(name)
        .and_then(Value::as_str)
        .map(str::to_owned)
        .ok_or(Reject::NotAReplacement)
}

/// Every place `wanted` starts in `text`. Overlapping places count, because each
/// is one the caller may have meant.
fn occurrences(text: &str, wanted: &str) -> Vec<usize> {
    text.char_indices()
        .map(|(start, _)| start)
        .filter(|start| text[*start..].starts_with(wanted))
        .collect()
}
