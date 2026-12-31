//! Description of database objects.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Identifies a table or view.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
pub struct TableRef {
    /// Schema that owns the object, if the database has schemas.
    pub schema: Option<String>,
    /// Object name, unquoted.
    pub name: String,
}

/// Kind of a relation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum TableKind {
    /// Base table.
    Table,
    /// View, including materialized views.
    View,
}

/// An entry in the schema explorer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct TableSummary {
    /// The table or view.
    pub table: TableRef,
    /// Whether it is a table or a view.
    pub kind: TableKind,
}

/// A table column.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ColumnInfo {
    /// Column name.
    pub name: String,
    /// Declared type.
    pub type_name: String,
    /// Whether it accepts `NULL`.
    pub nullable: bool,
    /// Default expression.
    pub default: Option<String>,
    /// Position within the primary key, starting at 1.
    pub primary_key_position: Option<u32>,
    /// What the user wrote about it in the database, never empty.
    pub comment: Option<String>,
    /// The values its type allows, if it is an enumeration or a set.
    pub allowed: Vec<String>,
}

/// A table index.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct IndexInfo {
    /// Index name.
    pub name: String,
    /// Indexed columns or expressions, in order.
    pub columns: Vec<String>,
    /// Whether it enforces uniqueness.
    pub unique: bool,
    /// Whether it backs the primary key.
    pub primary: bool,
    /// Whether it only covers the rows matching a condition.
    pub partial: bool,
}

/// A foreign key relation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ForeignKey {
    /// Constraint name, if the database names it.
    pub name: Option<String>,
    /// Referencing columns.
    pub columns: Vec<String>,
    /// Referenced table.
    pub referenced_table: TableRef,
    /// Referenced columns, matching `columns` by position.
    pub referenced_columns: Vec<String>,
}

/// A foreign key of another table, or of the table itself, that points at it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ReferencingKey {
    /// Constraint name, if the database names it.
    pub name: Option<String>,
    /// Referencing table.
    pub table: TableRef,
    /// Referencing columns.
    pub columns: Vec<String>,
    /// Referenced columns, matching `columns` by position.
    pub referenced_columns: Vec<String>,
}

/// Full structure of a table or view.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct TableStructure {
    /// What the user wrote about the table in the database, never empty.
    pub comment: Option<String>,
    /// Columns in table order.
    pub columns: Vec<ColumnInfo>,
    /// Indexes.
    pub indexes: Vec<IndexInfo>,
    /// Outgoing foreign keys.
    pub foreign_keys: Vec<ForeignKey>,
}
