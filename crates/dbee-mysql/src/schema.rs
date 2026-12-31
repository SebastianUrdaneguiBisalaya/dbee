//! Reads `information_schema`. A MySQL database is what dbee calls a schema.

use dbee_core::{
    ColumnInfo, DiagramColumn, DiagramRelation, DiagramTable, Error, ForeignKey, IndexInfo,
    Metadata, MetadataColumn, MetadataFunction, MetadataTable, ReferencingKey, Result,
    SchemaDiagram, TableKind, TableRef, TableStructure, TableSummary,
};
use mysql_async::{Conn, prelude::Queryable};

use crate::error::query_error;

const USER: &str = "NOT IN ('mysql', 'information_schema', 'performance_schema', 'sys')";

fn table(schema: String, name: String) -> TableRef {
    TableRef {
        schema: Some(schema),
        name,
    }
}

fn kind(table_type: &str) -> TableKind {
    if table_type.ends_with("VIEW") {
        TableKind::View
    } else {
        TableKind::Table
    }
}

/// Whether writes to the table can be rolled back. `false` for an unknown one.
pub(crate) async fn is_transactional(conn: &mut Conn, table: &TableRef) -> Result<bool> {
    let found: Option<String> = conn
        .exec_first(
            "SELECT e.TRANSACTIONS FROM information_schema.TABLES t
             JOIN information_schema.ENGINES e ON e.ENGINE = t.ENGINE
             WHERE t.TABLE_SCHEMA = COALESCE(?, DATABASE()) AND t.TABLE_NAME = ?",
            (&table.schema, &table.name),
        )
        .await
        .map_err(query_error)?;
    Ok(found.as_deref() == Some("YES"))
}

/// How the server would create `table`, quoted as `name`. `None` if it is not a
/// base table.
///
/// # Errors
///
/// Fails if the session would read the statement in another way than dbee.
pub(crate) async fn create_statement(
    conn: &mut Conn,
    table: &TableRef,
    name: &str,
) -> Result<Option<String>> {
    let session: Option<(String, String, String)> = conn
        .query_first("SELECT @@sql_mode, @@character_set_client, @@character_set_results")
        .await
        .map_err(query_error)?;
    let usual = session.is_some_and(|(mode, client, results)| {
        !mode.contains("ANSI_QUOTES")
            && !mode.contains("NO_BACKSLASH_ESCAPES")
            && client == "utf8mb4"
            && results == "utf8mb4"
    });
    if !usual {
        return Err(Error::InvalidInput {
            message: "descriptions need utf8mb4 and a sql_mode without ANSI_QUOTES and \
                      NO_BACKSLASH_ESCAPES"
                .into(),
        });
    }
    let base: Option<u8> = conn
        .exec_first(
            "SELECT 1 FROM information_schema.TABLES
             WHERE TABLE_SCHEMA = COALESCE(?, DATABASE()) AND TABLE_NAME = ?
               AND TABLE_TYPE = 'BASE TABLE'",
            (&table.schema, &table.name),
        )
        .await
        .map_err(query_error)?;
    if base.is_none() {
        return Ok(None);
    }
    let created: Option<(String, String)> = conn
        .query_first(format!("SHOW CREATE TABLE {name}"))
        .await
        .map_err(query_error)?;
    Ok(created.map(|(_, statement)| statement))
}

/// Whether any table of the server cannot roll back its writes.
pub(crate) async fn has_non_transactional(conn: &mut Conn) -> Result<bool> {
    let found: Option<u8> = conn
        .query_first(format!(
            "SELECT 1 FROM information_schema.TABLES t
             JOIN information_schema.ENGINES e ON e.ENGINE = t.ENGINE
             WHERE t.TABLE_TYPE = 'BASE TABLE' AND e.TRANSACTIONS <> 'YES'
               AND t.TABLE_SCHEMA {USER}
             LIMIT 1"
        ))
        .await
        .map_err(query_error)?;
    Ok(found.is_some())
}

pub(crate) async fn list_tables(conn: &mut Conn) -> Result<Vec<TableSummary>> {
    let rows: Vec<(String, String, String)> = conn
        .query(format!(
            "SELECT TABLE_SCHEMA, TABLE_NAME, TABLE_TYPE FROM information_schema.TABLES
             WHERE TABLE_SCHEMA {USER} ORDER BY TABLE_SCHEMA, TABLE_NAME"
        ))
        .await
        .map_err(query_error)?;
    Ok(rows
        .into_iter()
        .map(|(schema, name, table_type)| TableSummary {
            table: table(schema, name),
            kind: kind(&table_type),
        })
        .collect())
}

type MetadataRow = (String, String, String, bool, Option<String>, Option<String>);
// Name, type, nullability, default, position in the primary key and comment, and
// the comment of the table.
type ColumnRow = (
    String,
    String,
    String,
    Option<String>,
    Option<u32>,
    String,
    String,
);

/// One query for every column, so large catalogs need no round trip per table.
pub(crate) async fn metadata(conn: &mut Conn, limit: usize) -> Result<Metadata> {
    // A table without columns still gets a row. One extra tells of more.
    let rows: Vec<MetadataRow> = conn
        .query(format!(
            "SELECT t.TABLE_SCHEMA, t.TABLE_NAME, t.TABLE_TYPE,
                    COALESCE(t.TABLE_SCHEMA = DATABASE(), FALSE), c.COLUMN_NAME, c.COLUMN_TYPE
             FROM information_schema.TABLES t
             LEFT JOIN information_schema.COLUMNS c
               ON c.TABLE_SCHEMA = t.TABLE_SCHEMA AND c.TABLE_NAME = t.TABLE_NAME
             WHERE t.TABLE_SCHEMA {USER}
             ORDER BY t.TABLE_SCHEMA, t.TABLE_NAME, c.ORDINAL_POSITION
             LIMIT {}",
            limit.saturating_add(1)
        ))
        .await
        .map_err(query_error)?;
    let schemas = conn
        .query(format!(
            "SELECT SCHEMA_NAME FROM information_schema.SCHEMATA
             WHERE SCHEMA_NAME {USER} ORDER BY SCHEMA_NAME"
        ))
        .await
        .map_err(query_error)?;
    let mut metadata = Metadata {
        schemas,
        truncated: rows.len() > limit,
        ..Metadata::default()
    };
    for (schema, name, table_type, unqualified, column, type_name) in rows.into_iter().take(limit) {
        let reference = table(schema, name);
        if metadata
            .tables
            .last()
            .is_none_or(|last| last.table != reference)
        {
            metadata.tables.push(MetadataTable {
                table: reference,
                kind: kind(&table_type),
                unqualified,
                columns: Vec::new(),
            });
        }
        if let (Some(name), Some(type_name), Some(last)) =
            (column, type_name, metadata.tables.last_mut())
        {
            last.columns.push(MetadataColumn { name, type_name });
        }
    }
    let functions: Vec<(String, String, bool)> = conn
        .query(format!(
            "SELECT ROUTINE_SCHEMA, ROUTINE_NAME, COALESCE(ROUTINE_SCHEMA = DATABASE(), FALSE)
             FROM information_schema.ROUTINES WHERE ROUTINE_SCHEMA {USER}
             ORDER BY ROUTINE_SCHEMA, ROUTINE_NAME LIMIT {}",
            Metadata::MAX_FUNCTIONS + 1
        ))
        .await
        .map_err(query_error)?;
    metadata.truncated |= functions.len() > Metadata::MAX_FUNCTIONS;
    metadata.functions = functions
        .into_iter()
        .take(Metadata::MAX_FUNCTIONS)
        .map(|(schema, name, unqualified)| MetadataFunction {
            schema,
            name,
            unqualified,
        })
        .collect();
    Ok(metadata)
}

/// Returns `None` if the table does not exist. Without a schema, the current
/// database is used, as in an unqualified statement.
pub(crate) async fn describe_table(
    conn: &mut Conn,
    reference: &TableRef,
) -> Result<Option<TableStructure>> {
    let key = (&reference.schema, &reference.name);
    // MySQL fills the comment of a view with a text of its own.
    let columns: Vec<ColumnRow> = conn
        .exec(
            "SELECT c.COLUMN_NAME, c.COLUMN_TYPE, c.IS_NULLABLE, c.COLUMN_DEFAULT, s.SEQ_IN_INDEX,
                    c.COLUMN_COMMENT, IF(t.TABLE_TYPE LIKE '%VIEW', '', t.TABLE_COMMENT)
             FROM information_schema.COLUMNS c
             JOIN information_schema.TABLES t
               ON t.TABLE_SCHEMA = c.TABLE_SCHEMA AND t.TABLE_NAME = c.TABLE_NAME
             LEFT JOIN information_schema.STATISTICS s
               ON s.TABLE_SCHEMA = c.TABLE_SCHEMA AND s.TABLE_NAME = c.TABLE_NAME
              AND s.COLUMN_NAME = c.COLUMN_NAME AND s.INDEX_NAME = 'PRIMARY'
             WHERE c.TABLE_SCHEMA = COALESCE(?, DATABASE()) AND c.TABLE_NAME = ?
             ORDER BY c.ORDINAL_POSITION",
            key,
        )
        .await
        .map_err(query_error)?;
    let Some(comment) = columns.first().map(|column| column.6.clone()) else {
        return Ok(None);
    };
    // An expression has no column name.
    let parts: Vec<(String, bool, String)> = conn
        .exec(
            "SELECT INDEX_NAME, NON_UNIQUE = 0, COALESCE(COLUMN_NAME, EXPRESSION)
             FROM information_schema.STATISTICS
             WHERE TABLE_SCHEMA = COALESCE(?, DATABASE()) AND TABLE_NAME = ?
             ORDER BY INDEX_NAME, SEQ_IN_INDEX",
            key,
        )
        .await
        .map_err(query_error)?;
    let mut indexes: Vec<IndexInfo> = Vec::new();
    for (name, unique, column) in parts {
        match indexes.last_mut().filter(|index| index.name == name) {
            Some(index) => index.columns.push(column),
            None => indexes.push(IndexInfo {
                primary: name == "PRIMARY",
                name,
                columns: vec![column],
                unique,
                partial: false,
            }),
        }
    }
    let parts: Vec<(String, String, String, String, String)> = conn
        .exec(
            "SELECT CONSTRAINT_NAME, COLUMN_NAME, REFERENCED_TABLE_SCHEMA,
                    REFERENCED_TABLE_NAME, REFERENCED_COLUMN_NAME
             FROM information_schema.KEY_COLUMN_USAGE
             WHERE TABLE_SCHEMA = COALESCE(?, DATABASE()) AND TABLE_NAME = ?
               AND REFERENCED_TABLE_NAME IS NOT NULL
             ORDER BY CONSTRAINT_NAME, ORDINAL_POSITION",
            key,
        )
        .await
        .map_err(query_error)?;
    let mut foreign_keys: Vec<ForeignKey> = Vec::new();
    for (name, column, schema, referenced, target) in parts {
        match foreign_keys
            .last_mut()
            .filter(|key| key.name.as_ref() == Some(&name))
        {
            Some(key) => {
                key.columns.push(column);
                key.referenced_columns.push(target);
            }
            None => foreign_keys.push(ForeignKey {
                name: Some(name),
                columns: vec![column],
                referenced_table: table(schema, referenced),
                referenced_columns: vec![target],
            }),
        }
    }
    // MySQL has no difference between an empty comment and none.
    let written = |comment: String| (!comment.is_empty()).then_some(comment);
    Ok(Some(TableStructure {
        comment: written(comment),
        columns: columns
            .into_iter()
            .map(
                |(name, type_name, nullable, default, primary_key_position, comment, _)| {
                    ColumnInfo {
                        name,
                        allowed: allowed(&type_name),
                        type_name,
                        nullable: nullable == "YES",
                        default,
                        primary_key_position,
                        comment: written(comment),
                    }
                },
            )
            .collect(),
        indexes,
        foreign_keys,
    }))
}

// The values in a type such as `enum('a','it''s')`.
fn allowed(type_name: &str) -> Vec<String> {
    let list = ["enum(", "set("]
        .iter()
        .find_map(|start| type_name.strip_prefix(start))
        .and_then(|rest| rest.strip_suffix(')'));
    let mut values = Vec::new();
    let mut rest = list.unwrap_or_default().chars().peekable();
    while rest.next_if_eq(&'\'').is_some() {
        let mut value = String::new();
        while let Some(next) = rest.next() {
            // A quote inside of a value is written twice.
            if next == '\'' && rest.next_if_eq(&'\'').is_none() {
                break;
            }
            value.push(next);
        }
        values.push(value);
        rest.next_if_eq(&',');
    }
    values
}

pub(crate) async fn referencing_keys(
    conn: &mut Conn,
    reference: &TableRef,
) -> Result<Vec<ReferencingKey>> {
    let parts: Vec<(String, String, String, String, String)> = conn
        .exec(
            "SELECT CONSTRAINT_NAME, TABLE_SCHEMA, TABLE_NAME, COLUMN_NAME, REFERENCED_COLUMN_NAME
             FROM information_schema.KEY_COLUMN_USAGE
             WHERE REFERENCED_TABLE_SCHEMA = COALESCE(?, DATABASE()) AND REFERENCED_TABLE_NAME = ?
             ORDER BY TABLE_SCHEMA, TABLE_NAME, CONSTRAINT_NAME, ORDINAL_POSITION",
            (&reference.schema, &reference.name),
        )
        .await
        .map_err(query_error)?;
    let mut keys: Vec<ReferencingKey> = Vec::new();
    for (name, schema, referencing, column, target) in parts {
        let owner = table(schema, referencing);
        match keys
            .last_mut()
            .filter(|key| key.name.as_ref() == Some(&name) && key.table == owner)
        {
            Some(key) => {
                key.columns.push(column);
                key.referenced_columns.push(target);
            }
            None => keys.push(ReferencingKey {
                name: Some(name),
                table: owner,
                columns: vec![column],
                referenced_columns: vec![target],
            }),
        }
    }
    Ok(keys)
}

/// A few queries whatever the size of the schema.
pub(crate) async fn diagram(conn: &mut Conn, schema: Option<&str>) -> Result<SchemaDiagram> {
    let schema = match schema {
        Some(schema) => schema.to_owned(),
        None => conn
            .query_first::<Option<String>, _>("SELECT DATABASE()")
            .await
            .map_err(query_error)?
            .flatten()
            .unwrap_or_default(),
    };
    // One column more than the limit tells of more.
    let rows: Vec<(String, String, String, String, String, String)> = conn
        .exec(
            format!(
                "SELECT t.TABLE_NAME, t.TABLE_TYPE, c.COLUMN_NAME, c.COLUMN_TYPE,
                        c.IS_NULLABLE, c.COLUMN_KEY
                 FROM information_schema.TABLES t
                 JOIN information_schema.COLUMNS c
                   ON c.TABLE_SCHEMA = t.TABLE_SCHEMA AND c.TABLE_NAME = t.TABLE_NAME
                 WHERE t.TABLE_SCHEMA = ?
                 ORDER BY t.TABLE_NAME, c.ORDINAL_POSITION
                 LIMIT {}",
                SchemaDiagram::MAX_COLUMNS + 1
            ),
            (&schema,),
        )
        .await
        .map_err(query_error)?;
    let mut diagram = SchemaDiagram {
        schema: schema.clone(),
        truncated: rows.len() > SchemaDiagram::MAX_COLUMNS,
        ..SchemaDiagram::default()
    };
    for (name, table_type, column, type_name, nullable, column_key) in
        rows.into_iter().take(SchemaDiagram::MAX_COLUMNS)
    {
        let reference = table(schema.clone(), name);
        if diagram
            .tables
            .last()
            .is_none_or(|last| last.table != reference)
        {
            if diagram.tables.len() == SchemaDiagram::MAX_TABLES {
                diagram.truncated = true;
                break;
            }
            diagram.tables.push(DiagramTable {
                table: reference,
                kind: kind(&table_type),
                columns: Vec::new(),
            });
        }
        if let Some(last) = diagram.tables.last_mut() {
            last.columns.push(DiagramColumn {
                name: column,
                type_name,
                nullable: nullable == "YES",
                primary_key: column_key == "PRI",
            });
        }
    }
    let parts: Vec<(String, String, String, String, String)> = conn
        .exec(
            format!(
                "SELECT CONSTRAINT_NAME, TABLE_NAME, COLUMN_NAME,
                        REFERENCED_TABLE_NAME, REFERENCED_COLUMN_NAME
                 FROM information_schema.KEY_COLUMN_USAGE
                 WHERE TABLE_SCHEMA = ? AND REFERENCED_TABLE_SCHEMA = ?
                 ORDER BY TABLE_NAME, CONSTRAINT_NAME, ORDINAL_POSITION
                 LIMIT {}",
                SchemaDiagram::MAX_RELATIONS + 1
            ),
            (&schema, &schema),
        )
        .await
        .map_err(query_error)?;
    diagram.truncated |= parts.len() > SchemaDiagram::MAX_RELATIONS;
    for (name, owner, column, referenced, target) in
        parts.into_iter().take(SchemaDiagram::MAX_RELATIONS)
    {
        let owner = table(schema.clone(), owner);
        match diagram
            .relations
            .last_mut()
            .filter(|key| key.name.as_ref() == Some(&name) && key.table == owner)
        {
            Some(key) => {
                key.columns.push(column);
                key.referenced_columns.push(target);
            }
            None => diagram.relations.push(DiagramRelation {
                name: Some(name),
                table: owner,
                columns: vec![column],
                referenced_table: table(schema.clone(), referenced),
                referenced_columns: vec![target],
            }),
        }
    }
    Ok(diagram.without_dangling_relations())
}

#[cfg(test)]
mod tests {
    use super::allowed;

    #[test]
    fn the_values_of_a_type_are_told_apart() {
        assert_eq!(
            allowed("enum('a','it''s','x,y','')"),
            ["a", "it's", "x,y", ""]
        );
        assert_eq!(allowed("set('''')"), ["'"]);
        assert!(allowed("varchar(20)").is_empty());
    }
}
