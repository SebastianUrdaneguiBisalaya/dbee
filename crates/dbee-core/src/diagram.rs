//! The tables and relations of one schema, for an entity-relationship diagram.
//!
//! Read in a few catalog queries rather than one description per table, so a
//! large schema needs no round trip per table.

use std::collections::HashSet;

use serde::Serialize;
use ts_rs::TS;

use crate::{TableKind, TableRef};

/// The tables of a schema and the foreign keys between them.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, TS)]
pub struct SchemaDiagram {
    /// The schema read, which a request without one resolves to.
    pub schema: String,
    /// Tables and views, by name.
    pub tables: Vec<DiagramTable>,
    /// Foreign keys whose two tables are both in [`Self::tables`].
    pub relations: Vec<DiagramRelation>,
    /// Whether a limit left tables, columns or relations out.
    pub truncated: bool,
}

/// A table or view of the diagram.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct DiagramTable {
    /// The table or view.
    pub table: TableRef,
    /// Whether it is a table or a view.
    pub kind: TableKind,
    /// Columns in table order.
    pub columns: Vec<DiagramColumn>,
}

/// A column of a diagram table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct DiagramColumn {
    /// Column name.
    pub name: String,
    /// Declared type.
    pub type_name: String,
    /// Whether it accepts `NULL`.
    pub nullable: bool,
    /// Whether it is part of the primary key.
    pub primary_key: bool,
}

/// A foreign key between two tables of the diagram.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct DiagramRelation {
    /// Constraint name, if the database names it.
    pub name: Option<String>,
    /// Referencing table.
    pub table: TableRef,
    /// Referencing columns.
    pub columns: Vec<String>,
    /// Referenced table.
    pub referenced_table: TableRef,
    /// Referenced columns, matching `columns` by position.
    pub referenced_columns: Vec<String>,
}

impl SchemaDiagram {
    /// Tables a diagram holds. More would not be readable, nor fast to draw.
    pub const MAX_TABLES: usize = 500;
    /// Columns a diagram holds, over all its tables.
    pub const MAX_COLUMNS: usize = 20_000;
    /// Relations a diagram holds.
    pub const MAX_RELATIONS: usize = 5_000;

    /// Drops the relations that point outside the diagram, such as into
    /// another schema or a table a limit left out, since they cannot be drawn.
    #[must_use]
    pub fn without_dangling_relations(mut self) -> Self {
        let drawn: HashSet<&TableRef> = self.tables.iter().map(|table| &table.table).collect();
        self.relations.retain(|relation| {
            drawn.contains(&relation.table) && drawn.contains(&relation.referenced_table)
        });
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table(name: &str) -> TableRef {
        TableRef {
            schema: Some("s".into()),
            name: name.into(),
        }
    }

    fn relation(from: &str, to: &str) -> DiagramRelation {
        DiagramRelation {
            name: None,
            table: table(from),
            columns: vec!["a".into()],
            referenced_table: table(to),
            referenced_columns: vec!["b".into()],
        }
    }

    #[test]
    fn keeps_only_relations_between_drawn_tables() {
        let diagram = SchemaDiagram {
            schema: "s".into(),
            tables: ["a", "b"]
                .map(|name| DiagramTable {
                    table: table(name),
                    kind: TableKind::Table,
                    columns: Vec::new(),
                })
                .into(),
            relations: vec![
                relation("a", "b"),
                relation("a", "elsewhere"),
                relation("b", "b"),
            ],
            truncated: false,
        }
        .without_dangling_relations();
        assert_eq!(diagram.relations, [relation("a", "b"), relation("b", "b")]);
        assert!(!diagram.truncated);
    }
}
