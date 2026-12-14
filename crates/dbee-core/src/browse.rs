//! Browsing a table with filters and sorting chosen in the interface.
//!
//! Columns are checked against the table and values travel as parameters.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{
    Error, PageRequest, PlannedStatement, Result, SqlDialect, TableRef, TableStructure, Value,
    changes::{Builder, row_keys},
};

/// What a column must satisfy.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "operator", content = "operand", rename_all = "camelCase")]
pub enum Condition {
    /// Equal to the value.
    Equals(Value),
    /// Different from the value, `NULL` included.
    NotEquals(Value),
    /// Smaller than the value.
    LessThan(Value),
    /// Smaller than or equal to the value.
    LessOrEqual(Value),
    /// Greater than the value.
    GreaterThan(Value),
    /// Greater than or equal to the value.
    GreaterOrEqual(Value),
    /// Its text contains this, ignoring case.
    Contains(String),
    /// Its text starts with this, ignoring case.
    StartsWith(String),
    /// Its text ends with this, ignoring case.
    EndsWith(String),
    /// Equal to any of the values.
    In(Vec<Value>),
    /// Is `NULL`.
    IsNull,
    /// Is not `NULL`.
    IsNotNull,
}

/// A condition on one column.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct Filter {
    /// Column name.
    pub column: String,
    /// What it must satisfy.
    pub condition: Condition,
}

/// Ordering by one column.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct Sort {
    /// Column name.
    pub column: String,
    /// Largest first.
    pub descending: bool,
}

/// How several filters combine.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum MatchMode {
    /// Rows must satisfy every filter.
    #[default]
    All,
    /// Rows must satisfy at least one filter.
    Any,
}

/// The rows of a table to show.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct TableQuery {
    /// Table or view.
    pub table: TableRef,
    /// Conditions on the rows.
    pub filters: Vec<Filter>,
    /// Whether all filters or any of them must hold.
    #[serde(default)]
    pub mode: MatchMode,
    /// Ordering, most significant first.
    pub sort: Vec<Sort>,
}

impl TableQuery {
    /// Generates the query for one page, asking for one extra row to know
    /// whether another page exists.
    ///
    /// The primary key, or a unique index, is added to the ordering so rows do
    /// not move between pages.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidInput`] for unknown columns, an empty list of
    /// values or a comparison with `NULL`.
    pub fn plan(
        &self,
        structure: &TableStructure,
        dialect: SqlDialect,
        page: PageRequest,
    ) -> Result<PlannedStatement> {
        let mut builder = self.select(structure, dialect)?;
        // Both are numbers, so they cannot carry SQL.
        builder.text(&format!(
            " LIMIT {} OFFSET {}",
            u64::from(page.limit()) + 1,
            page.offset().min(i64::MAX as u64)
        ));
        Ok(builder.finish(false))
    }

    /// Generates the query for every matching row, to be read as a stream.
    ///
    /// # Errors
    ///
    /// Same as [`TableQuery::plan`].
    pub fn plan_all(
        &self,
        structure: &TableStructure,
        dialect: SqlDialect,
    ) -> Result<PlannedStatement> {
        Ok(self.select(structure, dialect)?.finish(false))
    }

    /// Generates a query that counts every matching row, ignoring the order.
    ///
    /// # Errors
    ///
    /// Same as [`TableQuery::plan`].
    pub fn plan_count(
        &self,
        structure: &TableStructure,
        dialect: SqlDialect,
    ) -> Result<PlannedStatement> {
        Ok(self
            .filtered("SELECT COUNT(*)", structure, dialect)?
            .finish(false))
    }

    /// `{head} FROM table WHERE filters`, shared by the page and the count.
    fn filtered(
        &self,
        head: &str,
        structure: &TableStructure,
        dialect: SqlDialect,
    ) -> Result<Builder> {
        let mut builder = Builder::new(dialect);
        builder.text(&format!(
            "{head} FROM {}",
            dialect.quote_table(&self.table)?
        ));
        let joiner = match self.mode {
            MatchMode::All => " AND ",
            MatchMode::Any => " OR ",
        };
        for (index, filter) in self.filters.iter().enumerate() {
            builder.text(if index == 0 { " WHERE " } else { joiner });
            let name = known_column(structure, dialect, &filter.column)?;
            condition(&mut builder, &name, &filter.condition)?;
        }
        Ok(builder)
    }

    fn select(&self, structure: &TableStructure, dialect: SqlDialect) -> Result<Builder> {
        let mut builder = self.filtered("SELECT *", structure, dialect)?;
        let mut order = Vec::new();
        for sort in &self.sort {
            let name = known_column(structure, dialect, &sort.column)?;
            order.push(if sort.descending {
                format!("{name} DESC")
            } else {
                name
            });
        }
        if let Some(key) = row_keys(structure).first() {
            for name in key {
                if !self.sort.iter().any(|sort| sort.column == *name) {
                    order.push(dialect.quote_identifier(name)?);
                }
            }
        }
        if !order.is_empty() {
            builder.text(&format!(" ORDER BY {}", order.join(", ")));
        }
        Ok(builder)
    }
}

/// The quoted name of a column of the table, refusing names it does not have.
fn known_column(structure: &TableStructure, dialect: SqlDialect, name: &str) -> Result<String> {
    if !structure.columns.iter().any(|column| column.name == name) {
        return Err(invalid("unknown column"));
    }
    dialect.quote_identifier(name)
}

fn condition(builder: &mut Builder, column: &str, condition: &Condition) -> Result<()> {
    let dialect = builder.dialect();
    let compare = |builder: &mut Builder, operator: &str, value: &Value| {
        if *value == Value::Null {
            return Err(invalid("use the is-null condition to match NULL"));
        }
        builder.text(&format!("{column} {operator} "));
        builder.value(value);
        Ok(())
    };
    match condition {
        Condition::Equals(value) => compare(builder, "=", value)?,
        Condition::NotEquals(value) => {
            if *value == Value::Null {
                return Err(invalid("use the is-not-null condition to exclude NULL"));
            }
            // Rows holding NULL are different from the value too.
            builder.text("NOT coalesce(");
            compare(builder, "=", value)?;
            builder.text(&format!(", {})", dialect.false_literal()));
        }
        Condition::LessThan(value) => compare(builder, "<", value)?,
        Condition::LessOrEqual(value) => compare(builder, "<=", value)?,
        Condition::GreaterThan(value) => compare(builder, ">", value)?,
        Condition::GreaterOrEqual(value) => compare(builder, ">=", value)?,
        Condition::Contains(text) => like(builder, column, "%", text, "%"),
        Condition::StartsWith(text) => like(builder, column, "", text, "%"),
        Condition::EndsWith(text) => like(builder, column, "%", text, ""),
        Condition::In(values) => {
            if values.is_empty() || values.contains(&Value::Null) {
                return Err(invalid("choose at least one value, none of them NULL"));
            }
            builder.text(&format!("{column} IN ("));
            for (index, value) in values.iter().enumerate() {
                if index > 0 {
                    builder.text(", ");
                }
                builder.value(value);
            }
            builder.text(")");
        }
        Condition::IsNull => builder.text(&format!("{column} IS NULL")),
        Condition::IsNotNull => builder.text(&format!("{column} IS NOT NULL")),
    }
    Ok(())
}

// Wildcards typed by the user are matched literally.
fn like(builder: &mut Builder, column: &str, before: &str, text: &str, after: &str) {
    let escape = builder.dialect().pattern_escape();
    let mut escaped = String::with_capacity(text.len());
    for c in text.chars() {
        if c == escape || c == '%' || c == '_' {
            escaped.push(escape);
        }
        escaped.push(c);
    }
    builder.text(&builder.dialect().text_match(column));
    let pattern = format!("{before}{escaped}{after}");
    builder.value(&Value::Text(builder.dialect().pattern(pattern)));
    builder.text(&format!(" ESCAPE '{escape}'"));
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

    fn structure() -> TableStructure {
        TableStructure {
            columns: ["id", "name"]
                .map(|name| ColumnInfo {
                    name: name.into(),
                    type_name: "text".into(),
                    nullable: false,
                    default: None,
                    primary_key_position: (name == "id").then_some(1),
                })
                .into(),
            indexes: Vec::new(),
            foreign_keys: Vec::new(),
        }
    }

    fn query(column: &str, condition: Condition) -> TableQuery {
        TableQuery {
            table: TableRef {
                schema: None,
                name: "t".into(),
            },
            filters: vec![Filter {
                column: column.into(),
                condition,
            }],
            mode: MatchMode::All,
            sort: vec![Sort {
                column: "name".into(),
                descending: true,
            }],
        }
    }

    #[test]
    fn filters_are_parameters_and_paging_is_stable() {
        let plan = query("name", Condition::Contains("5%_'".into()))
            .plan(&structure(), SqlDialect::Postgres, PageRequest::new(10, 5))
            .unwrap();
        assert_eq!(
            plan.sql,
            r#"SELECT * FROM "t" WHERE "name"::text ILIKE $1 ESCAPE '\' ORDER BY "name" DESC, "id" LIMIT 6 OFFSET 10"#
        );
        assert_eq!(plan.params, [Value::Text("%5\\%\\_'%".into())]);
    }

    #[test]
    fn mysql_searches_do_not_depend_on_backslashes() {
        let plan = query("name", Condition::Contains("A|5%_\\".into()))
            .plan(&structure(), SqlDialect::Mysql, PageRequest::new(10, 5))
            .unwrap();
        assert_eq!(
            plan.sql,
            "SELECT * FROM `t` WHERE LOWER(CAST(`name` AS CHAR)) LIKE ? ESCAPE '|' ORDER BY `name` DESC, `id` LIMIT 6 OFFSET 10"
        );
        assert_eq!(plan.params, [Value::Text("%a||5|%|_\\%".into())]);
    }

    #[test]
    fn duckdb_filters_use_its_syntax() {
        let plan = |condition| {
            query("name", condition)
                .plan(&structure(), SqlDialect::Duckdb, PageRequest::new(10, 5))
                .unwrap()
        };
        let search = plan(Condition::Contains("5%".into()));
        assert_eq!(
            search.sql,
            r#"SELECT * FROM "t" WHERE "name"::text ILIKE $1 ESCAPE '\' ORDER BY "name" DESC, "id" LIMIT 6 OFFSET 10"#
        );
        assert_eq!(search.params, [Value::Text("%5\\%%".into())]);
        let different = plan(Condition::NotEquals(Value::Int(1)));
        assert!(
            different
                .sql
                .contains(r#"WHERE NOT coalesce("name" = $1, FALSE) ORDER"#)
        );
    }

    #[test]
    fn count_keeps_the_filters_and_drops_the_order() {
        let plan = query("name", Condition::StartsWith("a".into()))
            .plan_count(&structure(), SqlDialect::Postgres)
            .unwrap();
        assert_eq!(
            plan.sql,
            r#"SELECT COUNT(*) FROM "t" WHERE "name"::text ILIKE $1 ESCAPE '\'"#
        );
        assert_eq!(plan.params, [Value::Text("a%".into())]);
        assert!(
            query("nope", Condition::IsNull)
                .plan_count(&structure(), SqlDialect::Sqlite)
                .is_err()
        );
    }

    #[test]
    fn any_mode_joins_filters_with_or() {
        let mut query = query("name", Condition::IsNull);
        query.filters.push(Filter {
            column: "id".into(),
            condition: Condition::IsNotNull,
        });
        query.mode = MatchMode::Any;
        let plan = query
            .plan(&structure(), SqlDialect::Sqlite, PageRequest::default())
            .unwrap();
        assert!(
            plan.sql
                .contains(r#""name" IS NULL OR "id" IS NOT NULL ORDER BY"#)
        );
    }

    #[test]
    fn unknown_columns_and_null_comparisons_are_refused() {
        for query in [
            query("nope", Condition::IsNull),
            query("name", Condition::Equals(Value::Null)),
            query("name", Condition::In(Vec::new())),
        ] {
            let outcome = query.plan(&structure(), SqlDialect::Sqlite, PageRequest::default());
            assert!(outcome.is_err());
        }
    }
}
