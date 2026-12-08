//! Decodes PostgreSQL's text representation of values.
//!
//! Text is how the server prints every type, so unknown and custom types never
//! fail: they arrive as [`Value::Other`].

use dbee_core::Value;
use tokio_postgres::types::{Kind, Type};

/// Name of a type as shown next to a column.
pub(crate) fn type_name(kind: &Type) -> String {
    match kind.kind() {
        Kind::Array(element) => format!("{}[]", type_name(element)),
        _ => kind.name().to_owned(),
    }
}

pub(crate) fn decode(kind: &Type, text: Option<&str>) -> Value {
    let Some(text) = text else {
        return Value::Null;
    };
    // A domain prints like the type it restricts.
    if let Kind::Domain(base) = kind.kind() {
        return decode(base, Some(text));
    }
    let parsed = match *kind {
        Type::BOOL => match text {
            "t" => Some(Value::Bool(true)),
            "f" => Some(Value::Bool(false)),
            _ => None,
        },
        Type::INT2 | Type::INT4 | Type::INT8 | Type::OID => text.parse().ok().map(Value::Int),
        Type::FLOAT4 | Type::FLOAT8 => text.parse().ok().map(Value::Float),
        Type::NUMERIC => Some(Value::Decimal(text.to_owned())),
        Type::TEXT | Type::VARCHAR | Type::BPCHAR | Type::NAME => {
            Some(Value::Text(text.to_owned()))
        }
        Type::BYTEA => hex(text).map(Value::Bytes),
        Type::JSON | Type::JSONB => Some(Value::Json(text.to_owned())),
        Type::DATE
        | Type::TIME
        | Type::TIMETZ
        | Type::TIMESTAMP
        | Type::TIMESTAMPTZ
        | Type::INTERVAL => Some(Value::Temporal(text.to_owned())),
        _ => None,
    };
    parsed.unwrap_or_else(|| Value::Other(text.to_owned()))
}

// `bytea_output = hex`, the default. The old escape format stays as text.
fn hex(text: &str) -> Option<Vec<u8>> {
    let digits = text.strip_prefix("\\x")?.as_bytes();
    let (pairs, rest) = digits.as_chunks::<2>();
    if !rest.is_empty() {
        return None;
    }
    pairs
        .iter()
        .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).ok()?, 16).ok())
        .collect()
}
