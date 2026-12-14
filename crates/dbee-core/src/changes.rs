//! Pending edits to the rows of a table and the SQL that applies them.
//!
//! A row is only changed or deleted when its primary key, or a unique index on
//! `NOT NULL` columns, identifies it, and while it still holds the values that
//! were loaded. Values always travel as parameters.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{Error, Result, SqlDialect, TableRef, TableStructure, Value};

/// A column and a value for it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct Field {
    /// Column name.
    pub column: String,
    /// Its value.
    pub value: Value,
}

/// One pending edit.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum RowChange {
    /// Adds a row. Omitted columns take their defaults.
    Insert {
        /// Columns to set.
        values: Vec<Field>,
    },
    /// Changes one row.
    Update {
        /// Primary key or unique index of the row, as it was loaded.
        key: Vec<Field>,
        /// Loaded values of at least every column in `values`.
        original: Vec<Field>,
        /// New values.
        values: Vec<Field>,
    },
    /// Removes one row.
    Delete {
        /// Primary key or unique index of the row.
        key: Vec<Field>,
        /// Loaded values of every column outside the key.
        original: Vec<Field>,
    },
}

/// Edits to apply to one table, all or none.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct ChangeSet {
    /// Table being edited.
    pub table: TableRef,
    /// Edits in the order to apply them.
    pub changes: Vec<RowChange>,
}

/// A parameterized statement generated from a [`RowChange`].
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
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
pub(crate) struct Builder {
    dialect: SqlDialect,
    sql: String,
    preview: String,
    params: Vec<Value>,
}

impl Builder {
    pub(crate) fn new(dialect: SqlDialect) -> Self {
        Self {
            dialect,
            sql: String::new(),
            preview: String::new(),
            params: Vec::new(),
        }
    }

    pub(crate) fn dialect(&self) -> SqlDialect {
        self.dialect
    }

    pub(crate) fn finish(self, targets_one_row: bool) -> PlannedStatement {
        PlannedStatement {
            sql: self.sql,
            params: self.params,
            preview: self.preview,
            targets_one_row,
        }
    }

    pub(crate) fn text(&mut self, text: &str) {
        self.sql.push_str(text);
        self.preview.push_str(text);
    }

    pub(crate) fn value(&mut self, value: &Value) {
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

    // Adds a condition per loaded value outside the key.
    fn unchanged(
        &mut self,
        structure: &TableStructure,
        key: &[Field],
        original: &[Field],
    ) -> Result<()> {
        for field in original {
            if key.iter().any(|k| k.column == field.column) {
                continue;
            }
            let type_name = structure
                .columns
                .iter()
                .find(|column| column.name == field.column)
                .map_or("", |column| column.type_name.as_str());
            let column = self.dialect.quote_identifier(&field.column)?;
            self.text(" AND ");
            self.text(&self.dialect.unchanged(&column, type_name));
            self.value(&field.value);
        }
        Ok(())
    }
}

impl TableStructure {
    /// Columns that identify one row, if any. Without them rows can only be
    /// inserted.
    pub fn row_key(&self) -> Option<Vec<String>> {
        let key = row_keys(self).into_iter().next()?;
        Some(key.into_iter().map(str::to_owned).collect())
    }
}

impl ChangeSet {
    /// Generates the statements, checking them against the table's structure.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidInput`] for unknown or repeated columns, an
    /// update without values, missing original values, or a key that is neither
    /// the primary key nor a usable unique index.
    pub fn plan(
        &self,
        structure: &TableStructure,
        dialect: SqlDialect,
    ) -> Result<Vec<PlannedStatement>> {
        let table = dialect.quote_table(&self.table)?;
        self.changes
            .iter()
            .map(|change| {
                let mut builder = Builder::new(dialect);
                match change {
                    RowChange::Insert { values } => {
                        check_columns(structure, values)?;
                        insert(&mut builder, &table, values)?;
                    }
                    RowChange::Update {
                        key,
                        original,
                        values,
                    } => {
                        check_columns(structure, values)?;
                        check_key(structure, key)?;
                        check_original(structure, original, values.iter().map(|f| &f.column))?;
                        if values.is_empty() {
                            return Err(invalid("an update needs at least one value"));
                        }
                        builder.text(&format!("UPDATE {table} SET "));
                        builder.assignments(values, ", ")?;
                        builder.text(" WHERE ");
                        builder.assignments(key, " AND ")?;
                        builder.unchanged(structure, key, original)?;
                    }
                    RowChange::Delete { key, original } => {
                        check_key(structure, key)?;
                        let others = structure
                            .columns
                            .iter()
                            .map(|column| &column.name)
                            .filter(|name| !key.iter().any(|f| &f.column == *name));
                        check_original(structure, original, others)?;
                        builder.text(&format!("DELETE FROM {table} WHERE "));
                        builder.assignments(key, " AND ")?;
                        builder.unchanged(structure, key, original)?;
                    }
                }
                Ok(builder.finish(!matches!(change, RowChange::Insert { .. })))
            })
            .collect()
    }
}

fn insert(builder: &mut Builder, table: &str, values: &[Field]) -> Result<()> {
    if values.is_empty() {
        let defaults = match builder.dialect {
            SqlDialect::Postgres | SqlDialect::Sqlite | SqlDialect::Duckdb => "DEFAULT VALUES",
            SqlDialect::Mysql => "() VALUES ()",
        };
        builder.text(&format!("INSERT INTO {table} {defaults}"));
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

fn check_original<'a>(
    structure: &TableStructure,
    original: &[Field],
    mut required: impl Iterator<Item = &'a String>,
) -> Result<()> {
    check_columns(structure, original)?;
    if required.all(|name| original.iter().any(|f| &f.column == name)) {
        Ok(())
    } else {
        Err(invalid("the original values of the row are incomplete"))
    }
}

// Column sets that identify one row: the primary key and the unique indexes
// that cover every row and cannot hold NULL, which would repeat.
pub(crate) fn row_keys(structure: &TableStructure) -> Vec<Vec<&str>> {
    let primary: Vec<&str> = structure
        .columns
        .iter()
        .filter(|column| column.primary_key_position.is_some())
        .map(|column| column.name.as_str())
        .collect();
    let required = |name: &String| {
        structure
            .columns
            .iter()
            .any(|column| &column.name == name && !column.nullable)
    };
    let unique = structure
        .indexes
        .iter()
        .filter(|index| index.unique && !index.partial && index.columns.iter().all(required))
        .map(|index| index.columns.iter().map(String::as_str).collect());
    std::iter::once(primary)
        .chain(unique)
        .filter(|key: &Vec<&str>| !key.is_empty())
        .collect()
}

fn check_key(structure: &TableStructure, key: &[Field]) -> Result<()> {
    check_columns(structure, key)?;
    let keys = row_keys(structure);
    if keys.is_empty() {
        return Err(invalid(
            "the table has no primary key or unique index, so a row cannot be identified",
        ));
    }
    let complete = key.iter().all(|field| field.value != Value::Null)
        && keys.iter().any(|columns| {
            key.len() == columns.len() && key.iter().all(|f| columns.contains(&f.column.as_str()))
        });
    if complete {
        Ok(())
    } else {
        Err(invalid(
            "the key must be a whole primary key or unique index",
        ))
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
    use crate::{ColumnInfo, IndexInfo};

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
    fn rows_are_identified_only_by_a_key() {
        let keyed = structure(&[("a", Some(1)), ("b", None)]);
        assert_eq!(keyed.row_key(), Some(vec!["a".to_owned()]));
        assert_eq!(structure(&[("a", None)]).row_key(), None);
    }

    #[test]
    fn values_are_parameters_and_identifiers_are_quoted() {
        let table = structure(&[("a", Some(1)), ("b\"; --", None)]);
        let plan = set(RowChange::Update {
            key: vec![field("a", "1")],
            original: vec![field("b\"; --", "old")],
            values: vec![field("b\"; --", "x'); DROP TABLE t; --")],
        })
        .plan(&table, SqlDialect::Postgres)
        .unwrap();
        assert_eq!(
            plan[0].sql,
            r#"UPDATE "s"."odd""name" SET "b""; --" = $1 WHERE "a" = $2 AND "b""; --" IS NOT DISTINCT FROM $3"#
        );
        assert!(plan[0].preview.contains("'x''); DROP TABLE t; --'"));
        assert!(plan[0].targets_one_row);
    }

    #[test]
    fn mysql_changes_use_its_syntax() {
        let mut table = structure(&[("a", Some(1)), ("b", None)]);
        table.columns[0].type_name = "int".into();
        let plan = |change| {
            set(change)
                .plan(&table, SqlDialect::Mysql)
                .unwrap()
                .remove(0)
        };
        let update = plan(RowChange::Update {
            key: vec![field("a", "1")],
            original: vec![field("b", "old")],
            values: vec![field("b", "new")],
        });
        assert_eq!(
            update.sql,
            "UPDATE `s`.`odd\"name` SET `b` = ? WHERE `a` = ? AND CAST(CONVERT(`b` USING utf8mb4) AS BINARY) <=> ?"
        );
        assert_eq!(
            update.params,
            ["new", "1", "old"].map(|text| Value::Text(text.into()))
        );
        let insert = plan(RowChange::Insert { values: Vec::new() });
        assert_eq!(insert.sql, "INSERT INTO `s`.`odd\"name` () VALUES ()");
    }

    #[test]
    fn duckdb_changes_use_its_syntax() {
        let table = structure(&[("a", Some(1)), ("b", None)]);
        let plan = |change| {
            set(change)
                .plan(&table, SqlDialect::Duckdb)
                .unwrap()
                .remove(0)
        };
        let update = plan(RowChange::Update {
            key: vec![field("a", "1")],
            original: vec![field("b", "old")],
            values: vec![field("b", "new")],
        });
        assert_eq!(
            update.sql,
            r#"UPDATE "s"."odd""name" SET "b" = $1 WHERE "a" = $2 AND "b" IS NOT DISTINCT FROM $3"#
        );
        let delete = plan(RowChange::Delete {
            key: vec![field("a", "1")],
            original: vec![field("b", "old")],
        });
        assert_eq!(
            delete.sql,
            r#"DELETE FROM "s"."odd""name" WHERE "a" = $1 AND "b" IS NOT DISTINCT FROM $2"#
        );
        let insert = plan(RowChange::Insert { values: Vec::new() });
        assert_eq!(insert.sql, r#"INSERT INTO "s"."odd""name" DEFAULT VALUES"#);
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
            let original = Vec::new();
            let outcome = set(RowChange::Delete { key, original }).plan(table, SqlDialect::Sqlite);
            assert!(outcome.is_err());
        }
    }

    #[test]
    fn only_a_complete_unique_index_on_required_columns_is_a_key() {
        let mut table = structure(&[("a", None), ("b", None)]);
        table.columns[0].nullable = false;
        table.indexes = vec![IndexInfo {
            name: "u".into(),
            columns: vec!["a".into()],
            unique: true,
            primary: false,
            partial: false,
        }];
        let delete = set(RowChange::Delete {
            key: vec![field("a", "1")],
            original: vec![field("b", "2")],
        });
        assert!(delete.plan(&table, SqlDialect::Sqlite).is_ok());

        let spoil: [fn(&mut TableStructure); 3] = [
            |t| t.indexes[0].partial = true,
            |t| t.indexes[0].unique = false,
            |t| t.columns[0].nullable = true,
        ];
        for change in spoil {
            let mut spoiled = table.clone();
            change(&mut spoiled);
            assert!(delete.plan(&spoiled, SqlDialect::Sqlite).is_err());
        }

        let unchecked = set(RowChange::Delete {
            key: vec![field("a", "1")],
            original: Vec::new(),
        });
        assert!(unchecked.plan(&table, SqlDialect::Sqlite).is_err());
    }

    #[test]
    fn types_without_equality_are_compared_as_text() {
        let json = SqlDialect::Postgres.unchanged("\"c\"", "json");
        assert_eq!(json, "\"c\"::text IS NOT DISTINCT FROM ");
    }
}
