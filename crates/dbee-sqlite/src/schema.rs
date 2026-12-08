//! Reads the SQLite catalog.
//!
//! Table-valued pragma functions take names as parameters, so no identifier is
//! ever pasted into SQL.

use dbee_core::{
    ColumnInfo, ForeignKey, IndexInfo, TableKind, TableRef, TableStructure, TableSummary,
};
use rusqlite::{Connection, params};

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
    Ok(Some(TableStructure {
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
    // A key that names no columns points at the primary key of its target.
    for key in &mut keys {
        if key.referenced_columns.is_empty() {
            let mut target = self::columns(connection, schema, &key.referenced_table.name)?;
            target.retain(|column| column.primary_key_position.is_some());
            target.sort_by_key(|column| column.primary_key_position);
            key.referenced_columns = target.into_iter().map(|column| column.name).collect();
        }
    }
    Ok(keys)
}
