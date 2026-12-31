//! Reads the SQLite catalog.
//!
//! Table-valued pragma functions take names as parameters, so no identifier is
//! ever pasted into SQL.

use std::collections::HashMap;

use dbee_core::{
    ColumnInfo, DiagramColumn, DiagramRelation, DiagramTable, ForeignKey, IndexInfo, Metadata,
    MetadataColumn, MetadataTable, ReferencingKey, SchemaDiagram, TableKind, TableRef,
    TableStructure, TableSummary,
};
use rusqlite::{Connection, ErrorCode, params};

pub(crate) fn list_tables(connection: &Connection) -> rusqlite::Result<Vec<TableSummary>> {
    connection
        .prepare(
            r"SELECT schema, name, type FROM pragma_table_list
              WHERE type IN ('table', 'view', 'virtual') AND name NOT LIKE 'sqlite\_%' ESCAPE '\'
              ORDER BY schema, name",
        )?
        .query_map([], |row| {
            Ok(TableSummary {
                table: TableRef {
                    schema: Some(row.get(0)?),
                    name: row.get(1)?,
                },
                kind: if row.get::<_, String>(2)? == "view" {
                    TableKind::View
                } else {
                    TableKind::Table
                },
            })
        })?
        .collect()
}

pub(crate) fn metadata(connection: &Connection, limit: usize) -> rusqlite::Result<Metadata> {
    let mut metadata = Metadata {
        schemas: connection
            .prepare("SELECT name FROM pragma_database_list ORDER BY name")?
            .query_map([], |row| row.get(0))?
            .collect::<rusqlite::Result<_>>()?,
        ..Metadata::default()
    };
    let mut room = limit;
    for TableSummary { table, kind } in list_tables(connection)? {
        if room == 0 {
            metadata.truncated = true;
            break;
        }
        let schema = table.schema.as_deref().unwrap_or("main");
        let mut found = match columns(connection, schema, &table.name) {
            Ok(found) => found,
            Err(error) if error.sqlite_error_code() == Some(ErrorCode::OperationInterrupted) => {
                return Err(error);
            }
            // A view of a dropped table must not hide every other name.
            Err(_) => Vec::new(),
        };
        metadata.truncated |= found.len() > room;
        found.truncate(room);
        room -= found.len();
        metadata.tables.push(MetadataTable {
            table,
            kind,
            unqualified: true,
            columns: found
                .into_iter()
                .map(|column| MetadataColumn {
                    name: column.name,
                    type_name: column.type_name,
                })
                .collect(),
        });
    }
    Ok(metadata)
}

/// Returns `None` if the table does not exist.
pub(crate) fn describe_table(
    connection: &Connection,
    table: &TableRef,
) -> rusqlite::Result<Option<TableStructure>> {
    let schema = table.schema.as_deref().unwrap_or("main");
    let columns = columns(connection, schema, &table.name)?;
    if columns.is_empty() {
        return Ok(None);
    }
    // SQLite has no comments.
    Ok(Some(TableStructure {
        comment: None,
        columns,
        indexes: indexes(connection, schema, &table.name)?,
        foreign_keys: foreign_keys(connection, schema, &table.name)?,
    }))
}

fn columns(
    connection: &Connection,
    schema: &str,
    table: &str,
) -> rusqlite::Result<Vec<ColumnInfo>> {
    connection
        .prepare(
            r#"SELECT name, type, "notnull", dflt_value, pk
               FROM pragma_table_xinfo(?1, ?2) WHERE hidden <> 1 ORDER BY cid"#,
        )?
        .query_map(params![table, schema], |row| {
            let key: u32 = row.get(4)?;
            Ok(ColumnInfo {
                name: row.get(0)?,
                type_name: row.get(1)?,
                nullable: !row.get::<_, bool>(2)?,
                default: row.get(3)?,
                primary_key_position: (key > 0).then_some(key),
                comment: None,
                allowed: Vec::new(),
            })
        })?
        .collect()
}

fn indexes(connection: &Connection, schema: &str, table: &str) -> rusqlite::Result<Vec<IndexInfo>> {
    let mut parts =
        connection.prepare("SELECT name FROM pragma_index_info(?1, ?2) ORDER BY seqno")?;
    connection
        .prepare(r#"SELECT name, "unique", origin, partial FROM pragma_index_list(?1, ?2) ORDER BY name"#)?
        .query_map(params![table, schema], |row| {
            let name: String = row.get(0)?;
            let columns = parts
                .query_map(params![name, schema], |part| {
                    // Expressions have no column name.
                    Ok(part
                        .get::<_, Option<String>>(0)?
                        .unwrap_or_else(|| "<expression>".into()))
                })?
                .collect::<rusqlite::Result<_>>()?;
            Ok(IndexInfo {
                name,
                columns,
                unique: row.get(1)?,
                primary: row.get::<_, String>(2)? == "pk",
                partial: row.get(3)?,
            })
        })?
        .collect()
}

fn foreign_keys(
    connection: &Connection,
    schema: &str,
    table: &str,
) -> rusqlite::Result<Vec<ForeignKey>> {
    let mut statement = connection.prepare(
        r#"SELECT id, "table", "from", "to" FROM pragma_foreign_key_list(?1, ?2)
           ORDER BY id, seq"#,
    )?;
    let mut rows = statement.query(params![table, schema])?;
    let mut keys: Vec<ForeignKey> = Vec::new();
    let mut current = None;
    while let Some(row) = rows.next()? {
        let id: i64 = row.get(0)?;
        if current != Some(id) {
            current = Some(id);
            keys.push(ForeignKey {
                name: None,
                columns: Vec::new(),
                referenced_table: TableRef {
                    schema: Some(schema.to_owned()),
                    name: row.get(1)?,
                },
                referenced_columns: Vec::new(),
            });
        }
        if let Some(key) = keys.last_mut() {
            key.columns.push(row.get(2)?);
            key.referenced_columns
                .extend(row.get::<_, Option<String>>(3)?);
        }
    }
    for key in &mut keys {
        if key.referenced_columns.is_empty() {
            key.referenced_columns = primary_key(connection, schema, &key.referenced_table.name)?;
        }
    }
    Ok(keys)
}

// A key that names no columns points at the primary key of its target.
fn primary_key(
    connection: &Connection,
    schema: &str,
    table: &str,
) -> rusqlite::Result<Vec<String>> {
    let mut found = columns(connection, schema, table)?;
    found.retain(|column| column.primary_key_position.is_some());
    found.sort_by_key(|column| column.primary_key_position);
    Ok(found.into_iter().map(|column| column.name).collect())
}

// A key can only point inside its own schema.
pub(crate) fn referencing_keys(
    connection: &Connection,
    table: &TableRef,
) -> rusqlite::Result<Vec<ReferencingKey>> {
    let schema = table.schema.as_deref().unwrap_or("main");
    let mut statement = connection.prepare(
        r#"SELECT t.name, f.id, f."from", f."to"
           FROM pragma_table_list AS t, pragma_foreign_key_list(t.name, t.schema) AS f
           WHERE t.schema = ?2 AND t.type = 'table' AND f."table" = ?1 COLLATE NOCASE
           ORDER BY t.name, f.id, f.seq"#,
    )?;
    let mut rows = statement.query(params![table.name, schema])?;
    let mut keys: Vec<ReferencingKey> = Vec::new();
    let mut current = None;
    while let Some(row) = rows.next()? {
        let source: (String, i64) = (row.get(0)?, row.get(1)?);
        if current.as_ref() != Some(&source) {
            keys.push(ReferencingKey {
                name: None,
                table: TableRef {
                    schema: Some(schema.to_owned()),
                    name: source.0.clone(),
                },
                columns: Vec::new(),
                referenced_columns: Vec::new(),
            });
            current = Some(source);
        }
        if let Some(key) = keys.last_mut() {
            key.columns.push(row.get(2)?);
            key.referenced_columns
                .extend(row.get::<_, Option<String>>(3)?);
        }
    }
    for key in &mut keys {
        if key.referenced_columns.is_empty() {
            key.referenced_columns = primary_key(connection, schema, &table.name)?;
        }
    }
    Ok(keys)
}

/// The tables of `schema`, `main` by default, and the foreign keys between
/// them. A key can only point inside its own schema.
pub(crate) fn diagram(
    connection: &Connection,
    schema: Option<&str>,
) -> rusqlite::Result<SchemaDiagram> {
    let schema = schema.unwrap_or("main");
    let mut diagram = SchemaDiagram {
        schema: schema.to_owned(),
        ..SchemaDiagram::default()
    };
    let mut room = SchemaDiagram::MAX_COLUMNS;
    let found = connection
        .prepare(
            r"SELECT name, type FROM pragma_table_list
              WHERE schema = ?1 AND type IN ('table', 'view', 'virtual')
                AND name NOT LIKE 'sqlite\_%' ESCAPE '\'
              ORDER BY name LIMIT ?2",
        )?
        .query_map(
            params![schema, (SchemaDiagram::MAX_TABLES + 1) as i64],
            |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)? == "view")),
        )?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    diagram.truncated = found.len() > SchemaDiagram::MAX_TABLES;
    for (name, view) in found.into_iter().take(SchemaDiagram::MAX_TABLES) {
        if room == 0 {
            diagram.truncated = true;
            break;
        }
        let mut found = match columns(connection, schema, &name) {
            Ok(found) => found,
            Err(error) if error.sqlite_error_code() == Some(ErrorCode::OperationInterrupted) => {
                return Err(error);
            }
            // A view of a dropped table must not hide the rest of the diagram.
            Err(_) => Vec::new(),
        };
        diagram.truncated |= found.len() > room;
        found.truncate(room);
        room -= found.len();
        diagram.tables.push(DiagramTable {
            table: TableRef {
                schema: Some(schema.to_owned()),
                name,
            },
            kind: if view {
                TableKind::View
            } else {
                TableKind::Table
            },
            columns: found
                .into_iter()
                .map(|column| DiagramColumn {
                    name: column.name,
                    type_name: column.type_name,
                    nullable: column.nullable,
                    primary_key: column.primary_key_position.is_some(),
                })
                .collect(),
        });
    }
    diagram.relations = relations(connection, schema, &diagram.tables, &mut diagram.truncated)?;
    Ok(diagram.without_dangling_relations())
}

// SQLite matches table names without regard to case, so a key may spell its
// target differently from the table itself.
fn relations(
    connection: &Connection,
    schema: &str,
    tables: &[DiagramTable],
    truncated: &mut bool,
) -> rusqlite::Result<Vec<DiagramRelation>> {
    let by_name: HashMap<String, &DiagramTable> = tables
        .iter()
        .map(|table| (table.table.name.to_lowercase(), table))
        .collect();
    let mut statement = connection.prepare(
        r#"SELECT t.name, f.id, f."table", f."from", f."to"
           FROM pragma_table_list AS t, pragma_foreign_key_list(t.name, t.schema) AS f
           WHERE t.schema = ?1 AND t.type = 'table'
           ORDER BY t.name, f.id, f.seq"#,
    )?;
    let mut rows = statement.query(params![schema])?;
    let mut relations: Vec<DiagramRelation> = Vec::new();
    let mut current = None;
    while let Some(row) = rows.next()? {
        let source: (String, i64) = (row.get(0)?, row.get(1)?);
        if current.as_ref() != Some(&source) {
            if relations.len() == SchemaDiagram::MAX_RELATIONS {
                *truncated = true;
                break;
            }
            let target: String = row.get(2)?;
            let name = by_name
                .get(&target.to_lowercase())
                .map_or(target, |table| table.table.name.clone());
            relations.push(DiagramRelation {
                name: None,
                table: TableRef {
                    schema: Some(schema.to_owned()),
                    name: source.0.clone(),
                },
                columns: Vec::new(),
                referenced_table: TableRef {
                    schema: Some(schema.to_owned()),
                    name,
                },
                referenced_columns: Vec::new(),
            });
            current = Some(source);
        }
        if let Some(relation) = relations.last_mut() {
            relation.columns.push(row.get(3)?);
            relation
                .referenced_columns
                .extend(row.get::<_, Option<String>>(4)?);
        }
    }
    // A key that names no columns points at the primary key of its target.
    for relation in &mut relations {
        if relation.referenced_columns.is_empty()
            && let Some(target) = by_name.get(&relation.referenced_table.name.to_lowercase())
        {
            relation.referenced_columns = target
                .columns
                .iter()
                .filter(|column| column.primary_key)
                .map(|column| column.name.clone())
                .collect();
        }
    }
    Ok(relations)
}
