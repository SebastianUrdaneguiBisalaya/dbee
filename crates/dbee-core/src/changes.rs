//! Pending edits to the rows of a table and the SQL that applies them.
//!
//! A row is only changed or deleted when its whole primary key identifies it.
//! Values always travel as parameters.

use serde::{Deserialize, Serialize};

use crate::{Error, Result, SqlDialect, TableRef, TableStructure, Value};

/// A column and a value for it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Field {
    /// Column name.
    pub column: String,
    /// Its value.
    pub value: Value,
}

/// One pending edit.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum RowChange {
    /// Adds a row. Omitted columns take their defaults.
    Insert {
        /// Columns to set.
        values: Vec<Field>,
    },
    /// Changes one row.
    Update {
        /// Primary key of the row as it was loaded.
        key: Vec<Field>,
        /// New values.
        values: Vec<Field>,
    },
    /// Removes one row.
    Delete {
        /// Primary key of the row.
        key: Vec<Field>,
    },
}

/// Edits to apply to one table, all or none.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChangeSet {
    /// Table being edited.
    pub table: TableRef,
    /// Edits in the order to apply them.
    pub changes: Vec<RowChange>,
}

/// A parameterized statement generated from a [`RowChange`].
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlannedStatement {
    /// SQL with placeholders. This is what runs, with `params`.
    pub sql: String,
    /// Values of the placeholders, in order.
    pub params: Vec<Value>,
    /// The statement with its values written in, only to show the user.
    pub preview: String,
    /// Whether it must affect exactly one row.
    pub targets_one_row: bool,
}

// Builds the executed SQL and its preview side by side.
struct Builder {
    dialect: SqlDialect,
    sql: String,
    preview: String,
    params: Vec<Value>,
}

impl Builder {
    fn text(&mut self, text: &str) {
        self.sql.push_str(text);
        self.preview.push_str(text);
    }

    fn value(&mut self, value: &Value) {
        self.params.push(value.clone());
        self.sql
            .push_str(&self.dialect.placeholder(self.params.len()));
        self.preview.push_str(&self.dialect.literal(value));
    }

    fn assignments(&mut self, fields: &[Field], separator: &str) -> Result<()> {
        for (index, field) in fields.iter().enumerate() {
            if index > 0 {
                self.text(separator);
            }
            let column = self.dialect.quote_identifier(&field.column)?;
            self.text(&format!("{column} = "));
            self.value(&field.value);
        }
        Ok(())
    }
}

impl ChangeSet {
    /// Generates the statements, checking them against the table's structure.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidInput`] for unknown or repeated columns, an
    /// update without values, or a key that is not the complete primary key.
    pub fn plan(
        &self,
        structure: &TableStructure,
        dialect: SqlDialect,
    ) -> Result<Vec<PlannedStatement>> {
        let table = dialect.quote_table(&self.table)?;
        self.changes
            .iter()
            .map(|change| {
                let mut builder = Builder {
                    dialect,
                    sql: String::new(),
                    preview: String::new(),
                    params: Vec::new(),
                };
                match change {
                    RowChange::Insert { values } => {
                        check_columns(structure, values)?;
                        insert(&mut builder, &table, values)?;
                    }
                    RowChange::Update { key, values } => {
                        check_columns(structure, values)?;
                        check_key(structure, key)?;
                        if values.is_empty() {
                            return Err(invalid("an update needs at least one value"));
                        }
                        builder.text(&format!("UPDATE {table} SET "));
                        builder.assignments(values, ", ")?;
                        builder.text(" WHERE ");
                        builder.assignments(key, " AND ")?;
                    }
                    RowChange::Delete { key } => {
                        check_key(structure, key)?;
                        builder.text(&format!("DELETE FROM {table} WHERE "));
                        builder.assignments(key, " AND ")?;
                    }
                }
                Ok(PlannedStatement {
                    sql: builder.sql,
                    params: builder.params,
                    preview: builder.preview,
                    targets_one_row: !matches!(change, RowChange::Insert { .. }),
                })
            })
            .collect()
    }
}

fn insert(builder: &mut Builder, table: &str, values: &[Field]) -> Result<()> {
    if values.is_empty() {
        builder.text(&format!("INSERT INTO {table} DEFAULT VALUES"));
        return Ok(());
    }
    let columns = values
        .iter()
        .map(|field| builder.dialect.quote_identifier(&field.column))
        .collect::<Result<Vec<_>>>()?;
    builder.text(&format!(
        "INSERT INTO {table} ({}) VALUES (",
        columns.join(", ")
    ));
    for (index, field) in values.iter().enumerate() {
        if index > 0 {
            builder.text(", ");
        }
        builder.value(&field.value);
    }
    builder.text(")");
    Ok(())
}

// SQLite reads an unknown quoted name as a string, so names are checked here.
fn check_columns(structure: &TableStructure, fields: &[Field]) -> Result<()> {
    for (index, field) in fields.iter().enumerate() {
        if !structure.columns.iter().any(|c| c.name == field.column) {
            return Err(invalid("unknown column"));
        }
        if fields[..index].iter().any(|f| f.column == field.column) {
            return Err(invalid("a column appears twice"));
        }
    }
    Ok(())
}

fn check_key(structure: &TableStructure, key: &[Field]) -> Result<()> {
    check_columns(structure, key)?;
    let primary: Vec<&str> = structure
        .columns
        .iter()
        .filter(|column| column.primary_key_position.is_some())
        .map(|column| column.name.as_str())
        .collect();
    if primary.is_empty() {
        return Err(invalid(
            "the table has no primary key, so a row cannot be identified",
        ));
    }
    let complete = key.len() == primary.len()
        && key
            .iter()
            .all(|field| primary.contains(&field.column.as_str()) && field.value != Value::Null);
    if complete {
        Ok(())
    } else {
        Err(invalid("the key must be the whole primary key"))
    }
}

fn invalid(message: &str) -> Error {
    Error::InvalidInput {
        message: message.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ColumnInfo;

    fn structure(columns: &[(&str, Option<u32>)]) -> TableStructure {
        TableStructure {
            columns: columns
                .iter()
                .map(|(name, key)| ColumnInfo {
                    name: (*name).into(),
                    type_name: "text".into(),
                    nullable: true,
                    default: None,
                    primary_key_position: *key,
                })
                .collect(),
            indexes: Vec::new(),
            foreign_keys: Vec::new(),
        }
    }

    fn field(column: &str, value: &str) -> Field {
        Field {
            column: column.into(),
            value: Value::Text(value.into()),
        }
    }

    fn set(change: RowChange) -> ChangeSet {
        ChangeSet {
            table: TableRef {
                schema: Some("s".into()),
                name: "odd\"name".into(),
            },
            changes: vec![change],
        }
    }

    #[test]
    fn values_are_parameters_and_identifiers_are_quoted() {
        let table = structure(&[("a", Some(1)), ("b\"; --", None)]);
        let plan = set(RowChange::Update {
            key: vec![field("a", "1")],
            values: vec![field("b\"; --", "x'); DROP TABLE t; --")],
        })
        .plan(&table, SqlDialect::Postgres)
        .unwrap();
        assert_eq!(
            plan[0].sql,
            r#"UPDATE "s"."odd""name" SET "b""; --" = $1 WHERE "a" = $2"#
        );
        assert!(plan[0].preview.contains("'x''); DROP TABLE t; --'"));
        assert!(plan[0].targets_one_row);
    }

    #[test]
    fn rows_without_a_complete_key_are_refused() {
        let composite = structure(&[("a", Some(1)), ("b", Some(2))]);
        let keyless = structure(&[("a", None)]);
        let null_key = vec![Field {
            column: "a".into(),
            value: Value::Null,
        }];
        let single = structure(&[("a", Some(1))]);
        for (table, key) in [
            (&composite, vec![field("a", "1")]),
            (&keyless, vec![field("a", "1")]),
            (&keyless, Vec::new()),
            (&single, null_key),
            (&single, vec![field("nope", "1")]),
        ] {
            let outcome = set(RowChange::Delete { key }).plan(table, SqlDialect::Sqlite);
            assert!(outcome.is_err());
        }
    }
}
