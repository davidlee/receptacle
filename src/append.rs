//! `append`: extending one stored field without resending it (DEC-048).
//!
//! An append is read against the snapshot and becomes an ordinary declaration of
//! the field's new value, so [`declare::apply`](crate::declare::apply) decides the
//! status, the write set and the receipt, as it does for a declaration.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

use crate::declare::{Batch, Entities};
use crate::entity::{
    Decl, ENTITY_ID, Op, is_drop_sentinel, is_reference, reference_id, reference_to,
};
use crate::error::Reject;
use crate::id::Id;

/// The characters trimmed on both sides of the join, so it is one blank line
/// however the two texts end and begin.
const LINE_BREAKS: [char; 2] = ['\n', '\r'];

/// What an append adds to its field.
#[derive(Clone, Debug, PartialEq)]
pub enum Addition {
    /// Text, set off from the text already there by one blank line.
    Text(String),
    /// References, each added unless the field already lists it.
    References(Vec<Id>),
}

/// One validated append: an addition to one field of one entity.
#[derive(Clone, Debug, PartialEq)]
pub struct Append {
    id: Id,
    field: String,
    addition: Addition,
}

impl Append {
    /// Refuses what no store could make valid: the identity field, and text that
    /// is empty once its line breaks are trimmed.
    pub fn new(id: Id, field: String, addition: Addition) -> Result<Self, Reject> {
        if field == ENTITY_ID {
            return Err(Reject::AppendToIdentity);
        }

        let addition = match addition {
            Addition::Text(text) => match text.trim_matches(LINE_BREAKS) {
                "" => return Err(Reject::NothingToAppend),
                trimmed => Addition::Text(trimmed.to_owned()),
            },
            references => references,
        };

        Ok(Self {
            id,
            field,
            addition,
        })
    }

    /// The declaration this append amounts to against `store`.
    pub fn declaration(&self, store: &Entities) -> Result<Batch, Reject> {
        let entity = store.get(&self.id).ok_or_else(|| Reject::UnknownEntity {
            id: self.id.to_string(),
        })?;
        let extended = self.extended(entity.get(&self.field))?;

        // Declaring this value would remove the field, so it cannot be stored.
        if is_drop_sentinel(&extended) {
            return Err(Reject::ReservedText {
                field: self.field.clone(),
            });
        }

        Ok(Batch {
            generated: Vec::new(),
            declarations: vec![Decl {
                id: self.id.clone(),
                ops: BTreeMap::from([(self.field.clone(), Op::Set(extended))]),
            }],
            missing: self.missing(store),
        })
    }

    /// The field's new value, given the one it holds.
    fn extended(&self, stored: Option<&Value>) -> Result<Value, Reject> {
        match (&self.addition, stored) {
            (Addition::Text(text), None) => Ok(Value::from(text.as_str())),
            (Addition::Text(text), Some(Value::String(existing))) => {
                Ok(Value::from(joined(existing, text)))
            }
            (Addition::Text(_), Some(_)) => Err(self.mismatch("text")),
            (Addition::References(ids), None) => Ok(Value::Array(extended_list(&[], ids))),
            (Addition::References(ids), Some(Value::Array(items))) => {
                Ok(Value::Array(extended_list(items, ids)))
            }
            (Addition::References(ids), Some(one)) if is_reference(one) => {
                let list = extended_list(std::slice::from_ref(one), ids);

                // A lone reference stays one until another joins it.
                Ok(if list.len() == 1 {
                    one.clone()
                } else {
                    Value::Array(list)
                })
            }
            (Addition::References(_), Some(_)) => Err(self.mismatch("references")),
        }
    }

    /// The added references that name no stored entity, once each, in order.
    fn missing(&self, store: &Entities) -> Vec<Id> {
        let Addition::References(ids) = &self.addition else {
            return Vec::new();
        };
        let mut seen = BTreeSet::new();

        ids.iter()
            .filter(|id| !store.contains_key(*id) && seen.insert(*id))
            .cloned()
            .collect()
    }

    fn mismatch(&self, expected: &'static str) -> Reject {
        Reject::FieldNotAppendable {
            id: self.id.to_string(),
            field: self.field.clone(),
            expected,
        }
    }
}

/// `added` after `existing`, one blank line between them; alone when there is
/// nothing to set it off from. `added` is already trimmed.
fn joined(existing: &str, added: &str) -> String {
    match existing.trim_end_matches(LINE_BREAKS) {
        "" => added.to_owned(),
        existing => format!("{existing}\n\n{added}"),
    }
}

/// `items` followed by a reference to each of `ids` that no item already is. A
/// reference nested inside an item does not count: the item is something else.
fn extended_list(items: &[Value], ids: &[Id]) -> Vec<Value> {
    let mut list = items.to_vec();

    for id in ids {
        let listed = list
            .iter()
            .any(|item| matches!(reference_id(item), Ok(Some(target)) if target == id.as_str()));

        if !listed {
            list.push(reference_to(id.as_str()));
        }
    }

    list
}
