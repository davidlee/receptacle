//! The one JSON parse behind requests and stored files: it refuses a duplicate key,
//! which an ordinary parse answers by dropping a value.
//!
//! It knows neither boundary. Each caller turns a [`Defect`] into its own refusal.

use std::cell::RefCell;
use std::fmt;

use serde::de::{self, DeserializeSeed, Deserializer, MapAccess, SeqAccess, Visitor};
use serde_json::{Map, Number, Value};

/// Why some bytes are not one acceptable JSON value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Defect {
    /// One object gives a key twice.
    DuplicateKey {
        /// The key that appears twice.
        key: String,
    },
    /// Something other than whitespace follows the value.
    TrailingInput {
        /// What the parser reported.
        reason: String,
    },
    /// The bytes do not start with a JSON value.
    Malformed {
        /// What the parser reported.
        reason: String,
    },
}

impl fmt::Display for Defect {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Defect::DuplicateKey { key } => {
                write!(formatter, "one object gives the key {key:?} twice")
            }
            Defect::TrailingInput { reason } | Defect::Malformed { reason } => {
                write!(formatter, "malformed JSON: {reason}")
            }
        }
    }
}

/// Parses `bytes` as one JSON value.
///
/// The duplicate check is inside the visitor, not a scan of the built value: each
/// object's keys are checked as `next_key` yields them, so the second assignment
/// is refused before any `Value` holds the first one. It recurses, because every
/// nested value is deserialized with the same seed.
pub fn parse(bytes: &[u8]) -> Result<Value, Defect> {
    let duplicate = RefCell::new(None);
    let mut deserializer = serde_json::Deserializer::from_slice(bytes);
    let seed = Strict {
        duplicate: &duplicate,
    };

    let value = seed
        .deserialize(&mut deserializer)
        .map_err(|error| match duplicate.take() {
            Some(key) => Defect::DuplicateKey { key },
            None => Defect::Malformed {
                reason: error.to_string(),
            },
        })?;

    deserializer.end().map_err(|error| Defect::TrailingInput {
        reason: error.to_string(),
    })?;

    Ok(value)
}

/// A JSON value's deserializer, carrying the object key that turned out to be a
/// duplicate out of serde's error type.
struct Strict<'a> {
    duplicate: &'a RefCell<Option<String>>,
}

impl<'de> DeserializeSeed<'de> for Strict<'_> {
    type Value = Value;

    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<Value, D::Error> {
        deserializer.deserialize_any(self)
    }
}

impl<'de> Visitor<'de> for Strict<'_> {
    type Value = Value;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a JSON value")
    }

    fn visit_bool<E: de::Error>(self, value: bool) -> Result<Value, E> {
        Ok(Value::Bool(value))
    }

    fn visit_i64<E: de::Error>(self, value: i64) -> Result<Value, E> {
        Ok(Value::Number(Number::from(value)))
    }

    fn visit_u64<E: de::Error>(self, value: u64) -> Result<Value, E> {
        Ok(Value::Number(Number::from(value)))
    }

    fn visit_f64<E: de::Error>(self, value: f64) -> Result<Value, E> {
        Number::from_f64(value)
            .map(Value::Number)
            .ok_or_else(|| de::Error::custom("a JSON number is finite"))
    }

    fn visit_str<E: de::Error>(self, value: &str) -> Result<Value, E> {
        Ok(Value::String(value.to_owned()))
    }

    fn visit_string<E: de::Error>(self, value: String) -> Result<Value, E> {
        Ok(Value::String(value))
    }

    fn visit_none<E: de::Error>(self) -> Result<Value, E> {
        Ok(Value::Null)
    }

    fn visit_unit<E: de::Error>(self) -> Result<Value, E> {
        Ok(Value::Null)
    }

    fn visit_some<D: Deserializer<'de>>(self, deserializer: D) -> Result<Value, D::Error> {
        deserializer.deserialize_any(self)
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut access: A) -> Result<Value, A::Error> {
        let duplicate = self.duplicate;
        let mut items = Vec::new();

        while let Some(item) = access.next_element_seed(Strict { duplicate })? {
            items.push(item);
        }

        Ok(Value::Array(items))
    }

    fn visit_map<A: MapAccess<'de>>(self, mut access: A) -> Result<Value, A::Error> {
        let duplicate = self.duplicate;
        let mut fields = Map::new();

        while let Some(key) = access.next_key::<String>()? {
            if fields.contains_key(&key) {
                *duplicate.borrow_mut() = Some(key);

                return Err(de::Error::custom("a duplicate key"));
            }

            let value = access.next_value_seed(Strict { duplicate })?;
            fields.insert(key, value);
        }

        Ok(Value::Object(fields))
    }
}
