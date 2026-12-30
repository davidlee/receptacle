//! One stored value as text a person or a shell reads, shared by every surface
//! that prints a field outside JSON (DEC-049).

use serde_json::Value;

use crate::entity::reference_id;

/// Text as itself, a reference as its id, a list of references as their ids
/// joined by commas, and anything else as compact JSON.
pub fn plain(value: &Value) -> String {
    if let Value::String(text) = value {
        return text.clone();
    }

    match listed_ids(value) {
        Some(ids) => ids.join(","),
        None => value.to_string(),
    }
}

/// The ids `value` holds when it is a reference, or a nonempty array of nothing
/// but references.
fn listed_ids(value: &Value) -> Option<Vec<&str>> {
    let items = match value {
        Value::Array(items) if !items.is_empty() => items.as_slice(),
        one => std::slice::from_ref(one),
    };

    items
        .iter()
        .map(|item| reference_id(item).ok().flatten())
        .collect()
}
