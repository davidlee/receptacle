//! The field lists a traversal key and a `$some` clause share: which top-level
//! fields to read references from (§5, DEC-059).
//!
//! One rule reads them, so `follow` and `backlinks` mean the same in either place.
//! Each caller names the key at fault in its own refusal, so this module returns only
//! what was expected.

use serde_json::Value;

/// Which outgoing or incoming fields to read references from (§5).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fields {
    /// `"*"`: every top-level field, in [`crate::entity::scan_refs`] order.
    All,
    /// An array of top-level field names, in query order; duplicates behave as
    /// a set but never reorder the first occurrence.
    Named(Vec<String>),
}

impl Fields {
    /// Parses the wildcard or a list of field names; the error is what was expected.
    pub fn parse(value: &Value) -> Result<Self, &'static str> {
        const EXPECTED: &str = "`*` or an array of top-level field names";

        match value {
            Value::String(field) if field == "*" => Ok(Fields::All),
            Value::Array(items) => {
                let mut labels: Vec<String> = Vec::with_capacity(items.len());

                for item in items {
                    let label = item.as_str().ok_or(EXPECTED)?;

                    if label == "*" {
                        return Err(
                            "an array of field names, because the wildcard is the string `*` on its own",
                        );
                    }

                    // Duplicates are a set for edge selection and must never reorder
                    // the first occurrence (§5).
                    if !labels.iter().any(|asked| asked == label) {
                        labels.push(label.to_owned());
                    }
                }

                Ok(Fields::Named(labels))
            }
            _ => Err(EXPECTED),
        }
    }

    /// Whether `label` is one of these fields.
    pub fn includes(&self, label: &str) -> bool {
        match self {
            Fields::All => true,
            Fields::Named(labels) => labels.iter().any(|asked| asked == label),
        }
    }

    /// Whether these are no fields at all. The wildcard names every field, so it is
    /// never empty.
    pub fn is_empty(&self) -> bool {
        match self {
            Fields::All => false,
            Fields::Named(labels) => labels.is_empty(),
        }
    }
}
