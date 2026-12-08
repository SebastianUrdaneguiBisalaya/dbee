//! Applies planned row changes inside one transaction.
//!
//! Parameters are sent as text, so the server converts each to the type of its
//! column, including enums, arrays and custom types.

use std::error::Error as StdError;

use dbee_core::{PlannedStatement, Value};
use tokio_postgres::{
    Client, Error, ToStatement,
    types::{Format, IsNull, ToSql, Type, private::BytesMut, to_sql_checked},
};

use crate::execute::Scope;

/// Returns the rows affected, or `None` if a statement that targets one row
/// matched another number. The caller rolls back then.
pub(crate) async fn apply(
    client: &Client,
    plan: &[PlannedStatement],
) -> Result<Option<u64>, Error> {
    let mut total = 0;
    for planned in plan {
        let affected = execute_text(client, &planned.sql, &planned.params).await?;
        if planned.targets_one_row && affected != 1 {
            return Ok(None);
        }
        total += affected;
    }
    Ok(Some(total))
}

/// Executes `sql` with `values` as text parameters.
pub(crate) async fn execute_text<T: ?Sized + ToStatement>(
    client: &Client,
    sql: &T,
    values: &[Value],
) -> Result<u64, Error> {
    let params: Vec<Text> = values.iter().map(Text::from).collect();
    let params: Vec<&(dyn ToSql + Sync)> = params
        .iter()
        .map(|param| param as &(dyn ToSql + Sync))
        .collect();
    client.execute(sql, &params).await
}

pub(crate) async fn end(client: &Client, scope: Scope, succeeded: bool) -> Result<(), Error> {
    let command = match (scope, succeeded) {
        (Scope::Transaction, true) => "COMMIT",
        (Scope::Transaction, false) => "ROLLBACK",
        (Scope::Savepoint, true) => "RELEASE SAVEPOINT dbee_page",
        (Scope::Savepoint, false) => "ROLLBACK TO SAVEPOINT dbee_page; RELEASE SAVEPOINT dbee_page",
    };
    client.batch_execute(command).await
}

#[derive(Debug)]
struct Text(Option<String>);

impl From<&Value> for Text {
    fn from(value: &Value) -> Self {
        Self(match value {
            Value::Null => None,
            Value::Bool(flag) => Some(flag.to_string()),
            Value::Int(number) => Some(number.to_string()),
            Value::Float(number) => Some(number.to_string()),
            Value::Decimal(text)
            | Value::Text(text)
            | Value::Json(text)
            | Value::Temporal(text)
            | Value::Other(text) => Some(text.clone()),
            Value::Bytes(bytes) => Some(
                std::iter::once("\\x".to_owned())
                    .chain(bytes.iter().map(|byte| format!("{byte:02x}")))
                    .collect(),
            ),
        })
    }
}

impl ToSql for Text {
    fn to_sql(
        &self,
        _: &Type,
        out: &mut BytesMut,
    ) -> Result<IsNull, Box<dyn StdError + Sync + Send>> {
        match &self.0 {
            Some(text) => {
                out.extend_from_slice(text.as_bytes());
                Ok(IsNull::No)
            }
            None => Ok(IsNull::Yes),
        }
    }

    fn accepts(_: &Type) -> bool {
        true
    }

    fn encode_format(&self, _: &Type) -> Format {
        Format::Text
    }

    to_sql_checked!();
}
