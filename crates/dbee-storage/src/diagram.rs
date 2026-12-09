//! Where the user placed the tables of an entity-relationship diagram, per
//! connection and schema, so a diagram opens as it was left.

use dbee_core::{Error, Result, SchemaDiagram};
use rusqlite::params;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{ConnectionId, Store, store::storage_error};

/// Where one table of a diagram is drawn.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct NodePosition {
    /// Table name, within the schema of the diagram.
    pub table: String,
    /// Horizontal position of its top left corner.
    pub x: f64,
    /// Vertical position of its top left corner.
    pub y: f64,
}

impl Store {
    /// Reads the positions saved for `schema` of a connection.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Storage`] if they cannot be read.
    pub fn diagram_positions(
        &self,
        connection: &ConnectionId,
        schema: &str,
    ) -> Result<Vec<NodePosition>> {
        let database = self.database();
        let mut statement = database
            .prepare(
                "SELECT table_name, x, y FROM diagram_positions
                 WHERE connection_id = ?1 AND schema_name = ?2 ORDER BY table_name LIMIT ?3",
            )
            .map_err(storage_error)?;
        let rows = statement
            .query_map(
                params![connection.0, schema, SchemaDiagram::MAX_TABLES as i64],
                |row| {
                    Ok(NodePosition {
                        table: row.get(0)?,
                        x: row.get(1)?,
                        y: row.get(2)?,
                    })
                },
            )
            .map_err(storage_error)?;
        rows.map(|row| row.map_err(storage_error)).collect()
    }

    /// Replaces the positions saved for `schema` of a connection, so tables
    /// left out lose theirs. An empty list forgets the layout.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidInput`] if there are more positions than a
    /// diagram has tables or one is not a finite number, and
    /// [`Error::Storage`] if they cannot be written.
    pub fn save_diagram_positions(
        &self,
        connection: &ConnectionId,
        schema: &str,
        positions: &[NodePosition],
    ) -> Result<()> {
        if positions.len() > SchemaDiagram::MAX_TABLES {
            return Err(Error::InvalidInput {
                message: "a diagram has too many tables to save".into(),
            });
        }
        // SQLite would store NaN as NULL and refuse it on read.
        if positions
            .iter()
            .any(|position| !position.x.is_finite() || !position.y.is_finite())
        {
            return Err(Error::InvalidInput {
                message: "a table position is not a number".into(),
            });
        }
        let mut database = self.database();
        let transaction = database.transaction().map_err(storage_error)?;
        transaction
            .execute(
                "DELETE FROM diagram_positions WHERE connection_id = ?1 AND schema_name = ?2",
                params![connection.0, schema],
            )
            .map_err(storage_error)?;
        {
            let mut insert = transaction
                .prepare(
                    "INSERT OR REPLACE INTO diagram_positions
                     (connection_id, schema_name, table_name, x, y) VALUES (?1, ?2, ?3, ?4, ?5)",
                )
                .map_err(storage_error)?;
            for position in positions {
                insert
                    .execute(params![
                        connection.0,
                        schema,
                        position.table,
                        position.x,
                        position.y
                    ])
                    .map_err(storage_error)?;
            }
        }
        transaction.commit().map_err(storage_error)
    }

    /// Forgets every diagram of a connection.
    pub(crate) fn clear_diagram_positions(&self, connection: &ConnectionId) -> Result<()> {
        self.database()
            .execute(
                "DELETE FROM diagram_positions WHERE connection_id = ?1",
                [&connection.0],
            )
            .map_err(storage_error)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(table: &str, x: f64, y: f64) -> NodePosition {
        NodePosition {
            table: table.into(),
            x,
            y,
        }
    }

    #[test]
    fn saves_and_replaces_per_connection_and_schema() {
        let store = Store::open_in_memory().unwrap();
        let (a, b) = (ConnectionId("a".into()), ConnectionId("b".into()));
        store
            .save_diagram_positions(
                &a,
                "public",
                &[at("users", 1.5, -2.0), at("orders", 3.0, 4.0)],
            )
            .unwrap();
        store
            .save_diagram_positions(&a, "other", &[at("users", 9.0, 9.0)])
            .unwrap();
        store
            .save_diagram_positions(&b, "public", &[at("users", 7.0, 7.0)])
            .unwrap();
        assert_eq!(
            store.diagram_positions(&a, "public").unwrap(),
            [at("orders", 3.0, 4.0), at("users", 1.5, -2.0)]
        );

        // Saving again drops the tables left out.
        store
            .save_diagram_positions(&a, "public", &[at("users", 5.0, 6.0)])
            .unwrap();
        assert_eq!(
            store.diagram_positions(&a, "public").unwrap(),
            [at("users", 5.0, 6.0)]
        );
        assert_eq!(
            store.diagram_positions(&a, "other").unwrap(),
            [at("users", 9.0, 9.0)]
        );

        store.save_diagram_positions(&a, "public", &[]).unwrap();
        assert!(store.diagram_positions(&a, "public").unwrap().is_empty());

        store.clear_diagram_positions(&a).unwrap();
        assert!(store.diagram_positions(&a, "other").unwrap().is_empty());
        assert_eq!(store.diagram_positions(&b, "public").unwrap().len(), 1);
    }

    #[test]
    fn refuses_invalid_positions_and_keeps_the_saved_ones() {
        let store = Store::open_in_memory().unwrap();
        let a = ConnectionId("a".into());
        store
            .save_diagram_positions(&a, "main", &[at("t", 1.0, 1.0)])
            .unwrap();
        for bad in [f64::NAN, f64::INFINITY] {
            assert!(matches!(
                store.save_diagram_positions(&a, "main", &[at("t", bad, 0.0)]),
                Err(Error::InvalidInput { .. })
            ));
        }
        let too_many: Vec<_> = (0..=SchemaDiagram::MAX_TABLES)
            .map(|n| at(&format!("t{n}"), 0.0, 0.0))
            .collect();
        assert!(store.save_diagram_positions(&a, "main", &too_many).is_err());
        assert_eq!(
            store.diagram_positions(&a, "main").unwrap(),
            [at("t", 1.0, 1.0)]
        );
    }
}
