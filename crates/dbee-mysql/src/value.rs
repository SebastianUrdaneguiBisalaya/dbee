//! Converts values between MySQL and dbee.
//!
//! Prepared statements answer in a binary format and the rest as text, so both
//! are read here.

use dbee_core::{Column, Value};
use mysql_async::{
    Column as Field, Value as Raw,
    consts::{ColumnFlags, ColumnType},
};

// The character set of binary strings and blobs.
const BINARY: u16 = 63;

pub(crate) fn column(field: &Field) -> Column {
    Column {
        name: field.name_str().into_owned(),
        type_name: type_name(field),
    }
}

fn type_name(field: &Field) -> String {
    use ColumnType::*;
    let flags = field.flags();
    let binary = field.character_set() == BINARY;
    let pick = |bytes: &'static str, text: &'static str| if binary { bytes } else { text };
    let name = match field.column_type() {
        _ if flags.contains(ColumnFlags::ENUM_FLAG) => "enum",
        _ if flags.contains(ColumnFlags::SET_FLAG) => "set",
        MYSQL_TYPE_TINY => "tinyint",
        MYSQL_TYPE_SHORT => "smallint",
        MYSQL_TYPE_INT24 => "mediumint",
        MYSQL_TYPE_LONG => "int",
        MYSQL_TYPE_LONGLONG => "bigint",
        MYSQL_TYPE_FLOAT => "float",
        MYSQL_TYPE_DOUBLE => "double",
        MYSQL_TYPE_DECIMAL | MYSQL_TYPE_NEWDECIMAL => "decimal",
        MYSQL_TYPE_BIT => "bit",
        MYSQL_TYPE_YEAR => "year",
        MYSQL_TYPE_DATE | MYSQL_TYPE_NEWDATE => "date",
        MYSQL_TYPE_TIME | MYSQL_TYPE_TIME2 => "time",
        MYSQL_TYPE_DATETIME | MYSQL_TYPE_DATETIME2 => "datetime",
        MYSQL_TYPE_TIMESTAMP | MYSQL_TYPE_TIMESTAMP2 => "timestamp",
        MYSQL_TYPE_JSON => "json",
        MYSQL_TYPE_GEOMETRY => "geometry",
        MYSQL_TYPE_STRING => pick("binary", "char"),
        MYSQL_TYPE_VARCHAR | MYSQL_TYPE_VAR_STRING => pick("varbinary", "varchar"),
        MYSQL_TYPE_TINY_BLOB | MYSQL_TYPE_MEDIUM_BLOB | MYSQL_TYPE_LONG_BLOB | MYSQL_TYPE_BLOB => {
            pick("blob", "text")
        }
        _ => "unknown",
    };
    if flags.contains(ColumnFlags::UNSIGNED_FLAG)
        && !matches!(field.column_type(), MYSQL_TYPE_BIT | MYSQL_TYPE_YEAR)
    {
        format!("{name} unsigned")
    } else {
        name.to_owned()
    }
}

pub(crate) fn decode(field: &Field, raw: Raw) -> Value {
    convert(
        field.column_type(),
        field.character_set() == BINARY,
        usize::from(field.decimals()),
        raw,
    )
}

fn convert(kind: ColumnType, binary: bool, decimals: usize, raw: Raw) -> Value {
    use ColumnType::*;
    match raw {
        Raw::NULL => Value::Null,
        Raw::Int(number) => Value::Int(number),
        Raw::UInt(number) => unsigned(number),
        // The shortest text of the `f32`, not its `f64` expansion.
        Raw::Float(number) => number
            .to_string()
            .parse()
            .map_or(Value::Float(number.into()), Value::Float),
        Raw::Double(number) => Value::Float(number),
        Raw::Date(year, month, day, hour, minute, second, micros) => {
            let date = format!("{year:04}-{month:02}-{day:02}");
            Value::Temporal(match kind {
                MYSQL_TYPE_DATE | MYSQL_TYPE_NEWDATE => date,
                _ => format!(
                    "{date} {hour:02}:{minute:02}:{second:02}{}",
                    fraction(micros, decimals)
                ),
            })
        }
        Raw::Time(negative, days, hours, minutes, seconds, micros) => {
            let sign = if negative { "-" } else { "" };
            let hours = days * 24 + u32::from(hours);
            Value::Temporal(format!(
                "{sign}{hours:02}:{minutes:02}:{seconds:02}{}",
                fraction(micros, decimals)
            ))
        }
        // Bits arrive as big-endian bytes in both formats.
        Raw::Bytes(bytes) if kind == MYSQL_TYPE_BIT => unsigned(
            bytes
                .iter()
                .fold(0, |number, byte| (number << 8) | u64::from(*byte)),
        ),
        Raw::Bytes(bytes) => text(kind, binary, bytes),
    }
}

fn text(kind: ColumnType, binary: bool, bytes: Vec<u8>) -> Value {
    use ColumnType::*;
    let text = match String::from_utf8(bytes) {
        Ok(text) => text,
        Err(error) => return Value::Bytes(error.into_bytes()),
    };
    match kind {
        MYSQL_TYPE_TINY | MYSQL_TYPE_SHORT | MYSQL_TYPE_INT24 | MYSQL_TYPE_LONG
        | MYSQL_TYPE_LONGLONG | MYSQL_TYPE_YEAR => match text.parse() {
            Ok(number) => Value::Int(number),
            Err(_) => Value::Decimal(text),
        },
        MYSQL_TYPE_FLOAT | MYSQL_TYPE_DOUBLE => match text.parse() {
            Ok(number) => Value::Float(number),
            Err(_) => Value::Other(text),
        },
        MYSQL_TYPE_DECIMAL | MYSQL_TYPE_NEWDECIMAL => Value::Decimal(text),
        MYSQL_TYPE_DATE
        | MYSQL_TYPE_NEWDATE
        | MYSQL_TYPE_TIME
        | MYSQL_TYPE_TIME2
        | MYSQL_TYPE_DATETIME
        | MYSQL_TYPE_DATETIME2
        | MYSQL_TYPE_TIMESTAMP
        | MYSQL_TYPE_TIMESTAMP2 => Value::Temporal(text),
        MYSQL_TYPE_JSON => Value::Json(text),
        _ if binary => Value::Bytes(text.into_bytes()),
        _ => Value::Text(text),
    }
}

fn unsigned(number: u64) -> Value {
    i64::try_from(number).map_or_else(|_| Value::Decimal(number.to_string()), Value::Int)
}

fn fraction(micros: u32, decimals: usize) -> String {
    let digits = format!("{micros:06}");
    match digits.get(..decimals) {
        Some(shown) if !shown.is_empty() => format!(".{shown}"),
        _ => String::new(),
    }
}

/// The parameter of a value.
pub(crate) fn parameter(value: &Value) -> Raw {
    match value {
        Value::Null => Raw::NULL,
        Value::Bool(flag) => Raw::Int(i64::from(*flag)),
        Value::Int(number) => Raw::Int(*number),
        Value::Float(number) => Raw::Double(*number),
        // As a string, a large unsigned key would be compared as a float.
        Value::Decimal(text) => text
            .parse()
            .map(Raw::Int)
            .or_else(|_| text.parse().map(Raw::UInt))
            .unwrap_or_else(|_| Raw::Bytes(text.clone().into_bytes())),
        Value::Text(text) | Value::Json(text) | Value::Temporal(text) | Value::Other(text) => {
            Raw::Bytes(text.clone().into_bytes())
        }
        Value::Bytes(bytes) => Raw::Bytes(bytes.clone()),
    }
}

#[cfg(test)]
mod tests {
    use dbee_core::Value;
    use mysql_async::{Value as Raw, consts::ColumnType::*};

    use super::{convert, parameter};

    #[test]
    fn both_formats_decode_alike() {
        let bytes = |text: &str| Raw::Bytes(text.into());
        let big = Value::Decimal(u64::MAX.to_string());
        assert_eq!(
            convert(MYSQL_TYPE_LONGLONG, true, 0, Raw::UInt(u64::MAX)),
            big
        );
        assert_eq!(
            convert(MYSQL_TYPE_LONGLONG, true, 0, bytes(&u64::MAX.to_string())),
            big
        );
        assert_eq!(
            convert(MYSQL_TYPE_FLOAT, true, 0, Raw::Float(0.1)),
            Value::Float(0.1)
        );
        let at = Value::Temporal("2026-01-02 03:04:05.120".into());
        let raw = Raw::Date(2026, 1, 2, 3, 4, 5, 120_000);
        assert_eq!(convert(MYSQL_TYPE_DATETIME, true, 3, raw), at);
        let time = Raw::Time(true, 1, 2, 3, 4, 0);
        assert_eq!(
            convert(MYSQL_TYPE_TIME, true, 0, time),
            Value::Temporal("-26:03:04".into())
        );
        assert_eq!(
            convert(MYSQL_TYPE_BIT, true, 0, Raw::Bytes(vec![1, 1])),
            Value::Int(257)
        );
        assert_eq!(
            convert(MYSQL_TYPE_BLOB, true, 0, bytes("a")),
            Value::Bytes(b"a".to_vec())
        );
    }

    #[test]
    fn large_keys_stay_integers() {
        let key = parameter(&Value::Decimal(u64::MAX.to_string()));
        assert_eq!(key, Raw::UInt(u64::MAX));
        assert_eq!(
            parameter(&Value::Decimal("1.50".into())),
            Raw::Bytes(b"1.50".to_vec())
        );
    }
}
