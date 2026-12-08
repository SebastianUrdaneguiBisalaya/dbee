//! Database values in a driver-independent form.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// A single cell value.
///
/// Types that JavaScript numbers or dates cannot hold exactly travel as text.
/// This only affects transport: the database keeps its own column types.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "type", content = "value", rename_all = "camelCase")]
pub enum Value {
    /// SQL `NULL`.
    Null,
    /// Boolean.
    Bool(bool),
    /// Signed integer, serialized as text to keep all 64 bits.
    Int(
        #[serde(with = "int_as_text")]
        #[ts(type = "string")]
        i64,
    ),
    /// Floating point. `NaN` and infinities are serialized as text.
    Float(
        #[serde(with = "float")]
        #[ts(type = "number | string")]
        f64,
    ),
    /// Exact decimal with every digit the database returned.
    Decimal(String),
    /// Text.
    Text(String),
    /// Binary data.
    Bytes(Vec<u8>),
    /// JSON document as returned by the database.
    Json(String),
    /// Date, time or timestamp in the database's own text format.
    Temporal(String),
    /// Any other type, in its text representation.
    Other(String),
}

mod int_as_text {
    use serde::{Deserialize, Deserializer, Serializer, de::Error};

    pub fn serialize<S: Serializer>(value: &i64, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(value)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<i64, D::Error> {
        String::deserialize(deserializer)?
            .parse()
            .map_err(D::Error::custom)
    }
}

mod float {
    use serde::{Deserialize, Deserializer, Serializer, de::Error};

    // JSON has no NaN or infinity and would silently turn them into null.
    pub fn serialize<S: Serializer>(value: &f64, serializer: S) -> Result<S::Ok, S::Error> {
        if value.is_finite() {
            serializer.serialize_f64(*value)
        } else {
            serializer.collect_str(value)
        }
    }

    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Repr {
        Number(f64),
        Text(String),
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<f64, D::Error> {
        match Repr::deserialize(deserializer)? {
            Repr::Number(number) => Ok(number),
            Repr::Text(text) => text.parse().map_err(D::Error::custom),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Value;

    #[test]
    fn precision_survives_serialization() {
        for value in [
            Value::Int(i64::MAX),
            Value::Decimal("12345678901234.123456".into()),
            Value::Float(f64::NEG_INFINITY),
            Value::Float(1.5),
            Value::Null,
        ] {
            let json = serde_json::to_string(&value).unwrap();
            assert_eq!(serde_json::from_str::<Value>(&json).unwrap(), value);
        }
        let json = serde_json::to_string(&Value::Int(i64::MAX)).unwrap();
        assert!(json.contains("\"9223372036854775807\""));
    }
}
