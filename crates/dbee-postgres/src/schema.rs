//! Reads the PostgreSQL catalogs.
//!
//! Queries use unnamed statements, which also work through a transaction
//! pooler such as PgBouncer.

use dbee_core::{
    ColumnInfo, DiagramColumn, DiagramRelation, DiagramTable, ForeignKey, IndexInfo, Metadata,
    MetadataColumn, MetadataFunction, MetadataTable, ReferencingKey, SchemaDiagram, TableKind,
    TableRef, TableStructure, TableSummary,
};
use tokio_postgres::{Client, Error, Row, types::Type};

// Tables, partitioned tables, views, materialized views and foreign tables.
const RELATIONS: &str = "c.relkind IN ('r', 'p', 'v', 'm', 'f')";

async fn names(client: &Client, sql: &str) -> Result<Vec<String>, Error> {
    let rows = client.query_typed(sql, &[]).await?;
    rows.iter().map(|row| row.try_get(0)).collect()
}

pub(crate) async fn list_databases(client: &Client) -> Result<Vec<String>, Error> {
    names(
        client,
        "SELECT datname FROM pg_catalog.pg_database
         WHERE datallowconn AND NOT datistemplate ORDER BY datname",
    )
    .await
}

pub(crate) async fn list_schemas(client: &Client) -> Result<Vec<String>, Error> {
    names(
        client,
        r"SELECT nspname FROM pg_catalog.pg_namespace
          WHERE nspname <> 'information_schema' AND nspname NOT LIKE 'pg\_%'
          ORDER BY nspname",
    )
    .await
}

pub(crate) async fn current_schema(client: &Client) -> Result<Option<String>, Error> {
    let rows = client.query_typed("SELECT current_schema()", &[]).await?;
    rows.first().map_or(Ok(None), |row| row.try_get(0))
}

// `false` keeps it for the session instead of the current transaction.
pub(crate) async fn set_search_path(client: &Client, path: &str) -> Result<(), Error> {
    let sql = "SELECT set_config('search_path', $1, false)";
    client.query_typed(sql, &[(&path, Type::TEXT)]).await?;
    Ok(())
}

// PostgreSQL's own schemas, without the temporary ones of each session.
const SYSTEM: &str = r"(n.nspname = 'information_schema' OR n.nspname LIKE 'pg\_%')
    AND n.nspname NOT LIKE 'pg\_temp\_%' AND n.nspname NOT LIKE 'pg\_toast\_temp\_%'";

pub(crate) async fn list_system_schemas(client: &Client) -> Result<Vec<String>, Error> {
    let sql = format!(
        "SELECT n.nspname FROM pg_catalog.pg_namespace n
         WHERE {SYSTEM} ORDER BY n.nspname"
    );
    names(client, &sql).await
}

pub(crate) async fn list_tables(client: &Client) -> Result<Vec<TableSummary>, Error> {
    let user = r"n.nspname <> 'information_schema' AND n.nspname NOT LIKE 'pg\_%'";
    tables(client, user).await
}

pub(crate) async fn list_system_tables(client: &Client) -> Result<Vec<TableSummary>, Error> {
    tables(client, SYSTEM).await
}

async fn tables(client: &Client, schemas: &str) -> Result<Vec<TableSummary>, Error> {
    let sql = format!(
        "SELECT n.nspname, c.relname, c.relkind IN ('v', 'm')
         FROM pg_catalog.pg_class c
         JOIN pg_catalog.pg_namespace n ON n.oid = c.relnamespace
         WHERE {RELATIONS} AND {schemas}
         ORDER BY n.nspname, c.relname"
    );
    let rows = client.query_typed(&sql, &[]).await?;
    rows.iter()
        .map(|row| {
            Ok(TableSummary {
                table: TableRef {
                    schema: Some(row.try_get(0)?),
                    name: row.try_get(1)?,
                },
                kind: if row.try_get(2)? {
                    TableKind::View
                } else {
                    TableKind::Table
                },
            })
        })
        .collect()
}

/// One query for every column, so large catalogs need no round trip per table.
pub(crate) async fn metadata(client: &Client, limit: usize) -> Result<Metadata, Error> {
    // A table without columns still gets a row. One extra tells of more.
    let sql = format!(
        r"SELECT n.nspname, c.relname, c.relkind IN ('v', 'm'),
                 pg_catalog.pg_table_is_visible(c.oid),
                 a.attname, pg_catalog.format_type(a.atttypid, a.atttypmod)
          FROM pg_catalog.pg_class c
          JOIN pg_catalog.pg_namespace n ON n.oid = c.relnamespace
          LEFT JOIN pg_catalog.pg_attribute a
                 ON a.attrelid = c.oid AND a.attnum > 0 AND NOT a.attisdropped
          WHERE {RELATIONS}
            AND n.nspname <> 'information_schema' AND n.nspname NOT LIKE 'pg\_%'
          ORDER BY n.nspname, c.relname, a.attnum
          LIMIT {}",
        limit.saturating_add(1)
    );
    let rows = client.query_typed(&sql, &[]).await?;
    let mut metadata = Metadata {
        schemas: list_schemas(client).await?,
        truncated: rows.len() > limit,
        ..Metadata::default()
    };
    for row in rows.iter().take(limit) {
        let table = TableRef {
            schema: Some(row.try_get(0)?),
            name: row.try_get(1)?,
        };
        if metadata
            .tables
            .last()
            .is_none_or(|last| last.table != table)
        {
            metadata.tables.push(MetadataTable {
                table,
                kind: if row.try_get(2)? {
                    TableKind::View
                } else {
                    TableKind::Table
                },
                unqualified: row.try_get(3)?,
                columns: Vec::new(),
            });
        }
        let name: Option<String> = row.try_get(4)?;
        if let (Some(name), Some(last)) = (name, metadata.tables.last_mut()) {
            last.columns.push(MetadataColumn {
                name,
                type_name: row.try_get(5)?,
            });
        }
    }
    let (functions, more) = functions(client, Metadata::MAX_FUNCTIONS).await?;
    metadata.functions = functions;
    metadata.truncated |= more;
    Ok(metadata)
}

// Also reports whether there are more than `limit`.
async fn functions(client: &Client, limit: usize) -> Result<(Vec<MetadataFunction>, bool), Error> {
    // Trigger functions cannot be called from a statement.
    let sql = format!(
        r"SELECT n.nspname, p.proname, bool_or(pg_catalog.pg_function_is_visible(p.oid))
          FROM pg_catalog.pg_proc p
          JOIN pg_catalog.pg_namespace n ON n.oid = p.pronamespace
          WHERE n.nspname <> 'information_schema' AND n.nspname NOT LIKE 'pg\_%'
            AND p.prorettype NOT IN ('pg_catalog.trigger'::pg_catalog.regtype,
                                     'pg_catalog.event_trigger'::pg_catalog.regtype)
          GROUP BY n.nspname, p.proname
          ORDER BY n.nspname, p.proname
          LIMIT {}",
        limit.saturating_add(1)
    );
    let rows = client.query_typed(&sql, &[]).await?;
    let functions = rows
        .iter()
        .take(limit)
        .map(|row| {
            Ok(MetadataFunction {
                schema: row.try_get(0)?,
                name: row.try_get(1)?,
                unqualified: row.try_get(2)?,
            })
        })
        .collect::<Result<_, Error>>()?;
    Ok((functions, rows.len() > limit))
}

/// Returns `None` if the table does not exist. Without a schema, the name is
/// resolved through the search path, as in an unqualified statement.
pub(crate) async fn describe_table(
    client: &Client,
    table: &TableRef,
) -> Result<Option<TableStructure>, Error> {
    let Some((oid, comment)) = relation(client, table).await? else {
        return Ok(None);
    };
    Ok(Some(TableStructure {
        comment,
        columns: columns(client, oid).await?,
        indexes: indexes(client, oid).await?,
        foreign_keys: foreign_keys(client, oid).await?,
    }))
}

/// Returns `None` if the database has no comment.
pub(crate) async fn database_comment(client: &Client) -> Result<Option<String>, Error> {
    let rows = client
        .query_typed(
            "SELECT pg_catalog.shobj_description(oid, 'pg_database')
             FROM pg_catalog.pg_database WHERE datname = pg_catalog.current_database()",
            &[],
        )
        .await?;
    rows.first().map_or(Ok(None), |row| row.try_get(0))
}

/// What `COMMENT ON` calls the relation. `None` if it does not exist.
pub(crate) async fn relation_kind(
    client: &Client,
    table: &TableRef,
) -> Result<Option<String>, Error> {
    let sql = format!(
        "SELECT CASE c.relkind WHEN 'v' THEN 'VIEW' WHEN 'm' THEN 'MATERIALIZED VIEW'
                               WHEN 'f' THEN 'FOREIGN TABLE' ELSE 'TABLE' END
         FROM pg_catalog.pg_class c JOIN pg_catalog.pg_namespace n ON n.oid = c.relnamespace
         WHERE {RELATIONS} AND c.relname = $2
           AND CASE WHEN $1 IS NULL THEN pg_catalog.pg_table_is_visible(c.oid)
                    ELSE n.nspname = $1 END"
    );
    let params = [
        (&table.schema as _, Type::TEXT),
        (&table.name as _, Type::TEXT),
    ];
    let found = client.query_typed(&sql, &params).await?;
    found.first().map(|row| row.try_get(0)).transpose()
}

// The identifier of a relation and its comment.
async fn relation(
    client: &Client,
    table: &TableRef,
) -> Result<Option<(u32, Option<String>)>, Error> {
    let sql = format!(
        "SELECT c.oid, pg_catalog.obj_description(c.oid, 'pg_class') FROM pg_catalog.pg_class c
         JOIN pg_catalog.pg_namespace n ON n.oid = c.relnamespace
         WHERE {RELATIONS} AND c.relname = $2
           AND CASE WHEN $1 IS NULL THEN pg_catalog.pg_table_is_visible(c.oid)
                    ELSE n.nspname = $1 END"
    );
    let found = client
        .query_typed(
            &sql,
            &[(&table.schema, Type::TEXT), (&table.name, Type::TEXT)],
        )
        .await?;
    found
        .first()
        .map(|row| Ok((row.try_get(0)?, row.try_get(1)?)))
        .transpose()
}

/// Returns no keys if the table does not exist.
pub(crate) async fn referencing_keys(
    client: &Client,
    table: &TableRef,
) -> Result<Vec<ReferencingKey>, Error> {
    let Some((oid, _)) = relation(client, table).await? else {
        return Ok(Vec::new());
    };
    // `conparentid = 0` skips the copies made for each partition.
    let rows = rows_of(
        client,
        "SELECT con.conname, n.nspname, c.relname,
                ARRAY(SELECT a.attname::text
                      FROM unnest(con.conkey) WITH ORDINALITY AS k(attnum, position)
                      JOIN pg_catalog.pg_attribute a
                        ON a.attrelid = con.conrelid AND a.attnum = k.attnum
                      ORDER BY k.position),
                ARRAY(SELECT a.attname::text
                      FROM unnest(con.confkey) WITH ORDINALITY AS k(attnum, position)
                      JOIN pg_catalog.pg_attribute a
                        ON a.attrelid = con.confrelid AND a.attnum = k.attnum
                      ORDER BY k.position)
         FROM pg_catalog.pg_constraint con
         JOIN pg_catalog.pg_class c ON c.oid = con.conrelid
         JOIN pg_catalog.pg_namespace n ON n.oid = c.relnamespace
         WHERE con.confrelid = $1 AND con.contype = 'f' AND con.conparentid = 0
         ORDER BY n.nspname, c.relname, con.conname",
        oid,
    )
    .await?;
    rows.iter()
        .map(|row| {
            Ok(ReferencingKey {
                name: Some(row.try_get(0)?),
                table: TableRef {
                    schema: Some(row.try_get(1)?),
                    name: row.try_get(2)?,
                },
                columns: row.try_get(3)?,
                referenced_columns: row.try_get(4)?,
            })
        })
        .collect()
}

/// Three queries whatever the size of the schema: the schema, its tables with
/// their columns, and its foreign keys. Partitions are left out, as their
/// parent table stands for them.
pub(crate) async fn diagram(client: &Client, schema: Option<&str>) -> Result<SchemaDiagram, Error> {
    let schema = match schema {
        Some(schema) => schema.to_owned(),
        None => current_schema(client)
            .await?
            .unwrap_or_else(|| "public".into()),
    };
    // One table and one column more than the limits tell of more.
    let sql = format!(
        "WITH t AS (
             SELECT c.oid, c.relname, c.relkind IN ('v', 'm') AS is_view
             FROM pg_catalog.pg_class c
             JOIN pg_catalog.pg_namespace n ON n.oid = c.relnamespace
             WHERE {RELATIONS} AND n.nspname = $1 AND NOT c.relispartition
             ORDER BY c.relname
             LIMIT {tables}
         )
         SELECT t.relname, t.is_view, a.attname,
                pg_catalog.format_type(a.atttypid, a.atttypmod), NOT a.attnotnull,
                EXISTS (SELECT 1
                        FROM pg_catalog.pg_index i,
                             unnest(i.indkey) WITH ORDINALITY AS k(attnum, position)
                        WHERE i.indrelid = t.oid AND i.indisprimary
                          AND k.attnum = a.attnum AND k.position <= i.indnkeyatts)
         FROM t
         LEFT JOIN pg_catalog.pg_attribute a
                ON a.attrelid = t.oid AND a.attnum > 0 AND NOT a.attisdropped
         ORDER BY t.relname, a.attnum
         LIMIT {columns}",
        tables = SchemaDiagram::MAX_TABLES + 1,
        columns = SchemaDiagram::MAX_COLUMNS + 1,
    );
    let rows = client.query_typed(&sql, &[(&schema, Type::TEXT)]).await?;
    let mut diagram = SchemaDiagram {
        schema: schema.clone(),
        truncated: rows.len() > SchemaDiagram::MAX_COLUMNS,
        ..SchemaDiagram::default()
    };
    for row in rows.iter().take(SchemaDiagram::MAX_COLUMNS) {
        let table = TableRef {
            schema: Some(schema.clone()),
            name: row.try_get(0)?,
        };
        if diagram.tables.last().is_none_or(|last| last.table != table) {
            if diagram.tables.len() == SchemaDiagram::MAX_TABLES {
                diagram.truncated = true;
                break;
            }
            diagram.tables.push(DiagramTable {
                table,
                kind: if row.try_get(1)? {
                    TableKind::View
                } else {
                    TableKind::Table
                },
                columns: Vec::new(),
            });
        }
        let name: Option<String> = row.try_get(2)?;
        if let (Some(name), Some(last)) = (name, diagram.tables.last_mut()) {
            last.columns.push(DiagramColumn {
                name,
                type_name: row.try_get(3)?,
                nullable: row.try_get(4)?,
                primary_key: row.try_get(5)?,
            });
        }
    }
    // `conparentid = 0` skips the copies made for each partition.
    let sql = format!(
        "SELECT con.conname, c.relname,
                ARRAY(SELECT a.attname::text
                      FROM unnest(con.conkey) WITH ORDINALITY AS k(attnum, position)
                      JOIN pg_catalog.pg_attribute a
                        ON a.attrelid = con.conrelid AND a.attnum = k.attnum
                      ORDER BY k.position),
                f.relname,
                ARRAY(SELECT a.attname::text
                      FROM unnest(con.confkey) WITH ORDINALITY AS k(attnum, position)
                      JOIN pg_catalog.pg_attribute a
                        ON a.attrelid = con.confrelid AND a.attnum = k.attnum
                      ORDER BY k.position)
         FROM pg_catalog.pg_constraint con
         JOIN pg_catalog.pg_class c ON c.oid = con.conrelid
         JOIN pg_catalog.pg_class f ON f.oid = con.confrelid
         JOIN pg_catalog.pg_namespace n ON n.oid = c.relnamespace
         JOIN pg_catalog.pg_namespace fn ON fn.oid = f.relnamespace
         WHERE con.contype = 'f' AND con.conparentid = 0
           AND n.nspname = $1 AND fn.nspname = $1
         ORDER BY c.relname, con.conname
         LIMIT {}",
        SchemaDiagram::MAX_RELATIONS + 1
    );
    let rows = client.query_typed(&sql, &[(&schema, Type::TEXT)]).await?;
    diagram.truncated |= rows.len() > SchemaDiagram::MAX_RELATIONS;
    let in_schema = |name: String| TableRef {
        schema: Some(schema.clone()),
        name,
    };
    for row in rows.iter().take(SchemaDiagram::MAX_RELATIONS) {
        diagram.relations.push(DiagramRelation {
            name: Some(row.try_get(0)?),
            table: in_schema(row.try_get(1)?),
            columns: row.try_get(2)?,
            referenced_table: in_schema(row.try_get(3)?),
            referenced_columns: row.try_get(4)?,
        });
    }
    Ok(diagram.without_dangling_relations())
}

async fn rows_of(client: &Client, sql: &str, oid: u32) -> Result<Vec<Row>, Error> {
    client.query_typed(sql, &[(&oid, Type::OID)]).await
}

async fn columns(client: &Client, oid: u32) -> Result<Vec<ColumnInfo>, Error> {
    let rows = rows_of(
        client,
        "SELECT a.attname,
                pg_catalog.format_type(a.atttypid, a.atttypmod),
                NOT a.attnotnull,
                pg_catalog.pg_get_expr(d.adbin, d.adrelid),
                (SELECT k.position::int4
                 FROM pg_catalog.pg_index i,
                      unnest(i.indkey) WITH ORDINALITY AS k(attnum, position)
                 WHERE i.indrelid = a.attrelid AND i.indisprimary
                   AND k.attnum = a.attnum AND k.position <= i.indnkeyatts),
                pg_catalog.col_description(a.attrelid, a.attnum),
                -- Also of a list of them, or of a domain over them.
                ARRAY(SELECT e.enumlabel::text
                      FROM pg_catalog.pg_type t
                      JOIN pg_catalog.pg_enum e
                        ON e.enumtypid IN (t.oid, t.typelem, t.typbasetype)
                      WHERE t.oid = a.atttypid
                      ORDER BY e.enumsortorder)
         FROM pg_catalog.pg_attribute a
         LEFT JOIN pg_catalog.pg_attrdef d
                ON d.adrelid = a.attrelid AND d.adnum = a.attnum
         WHERE a.attrelid = $1 AND a.attnum > 0 AND NOT a.attisdropped
         ORDER BY a.attnum",
        oid,
    )
    .await?;
    rows.iter()
        .map(|row| {
            Ok(ColumnInfo {
                name: row.try_get(0)?,
                type_name: row.try_get(1)?,
                nullable: row.try_get(2)?,
                default: row.try_get(3)?,
                primary_key_position: row.try_get::<_, Option<i32>>(4)?.map(i32::unsigned_abs),
                comment: row.try_get(5)?,
                allowed: row.try_get(6)?,
            })
        })
        .collect()
}

async fn indexes(client: &Client, oid: u32) -> Result<Vec<IndexInfo>, Error> {
    // Key position 0 is an expression, which only the definition can describe.
    let rows = rows_of(
        client,
        "SELECT c.relname, i.indisunique AND i.indisvalid, i.indisprimary,
                ARRAY(SELECT COALESCE(a.attname::text,
                                      pg_catalog.pg_get_indexdef(i.indexrelid, k, true))
                      FROM generate_series(1, i.indnkeyatts) AS k
                      LEFT JOIN pg_catalog.pg_attribute a
                             ON a.attrelid = i.indrelid AND a.attnum = i.indkey[k - 1]
                      ORDER BY k),
                i.indpred IS NOT NULL
         FROM pg_catalog.pg_index i
         JOIN pg_catalog.pg_class c ON c.oid = i.indexrelid
         WHERE i.indrelid = $1
         ORDER BY c.relname",
        oid,
    )
    .await?;
    rows.iter()
        .map(|row| {
            Ok(IndexInfo {
                name: row.try_get(0)?,
                unique: row.try_get(1)?,
                primary: row.try_get(2)?,
                columns: row.try_get(3)?,
                partial: row.try_get(4)?,
            })
        })
        .collect()
}

async fn foreign_keys(client: &Client, oid: u32) -> Result<Vec<ForeignKey>, Error> {
    // `conparentid = 0` skips the copies made for each partition.
    let rows = rows_of(
        client,
        "SELECT con.conname,
                ARRAY(SELECT a.attname::text
                      FROM unnest(con.conkey) WITH ORDINALITY AS k(attnum, position)
                      JOIN pg_catalog.pg_attribute a
                        ON a.attrelid = con.conrelid AND a.attnum = k.attnum
                      ORDER BY k.position),
                n.nspname, c.relname,
                ARRAY(SELECT a.attname::text
                      FROM unnest(con.confkey) WITH ORDINALITY AS k(attnum, position)
                      JOIN pg_catalog.pg_attribute a
                        ON a.attrelid = con.confrelid AND a.attnum = k.attnum
                      ORDER BY k.position)
         FROM pg_catalog.pg_constraint con
         JOIN pg_catalog.pg_class c ON c.oid = con.confrelid
         JOIN pg_catalog.pg_namespace n ON n.oid = c.relnamespace
         WHERE con.conrelid = $1 AND con.contype = 'f' AND con.conparentid = 0
         ORDER BY con.conname",
        oid,
    )
    .await?;
    rows.iter()
        .map(|row| {
            Ok(ForeignKey {
                name: Some(row.try_get(0)?),
                columns: row.try_get(1)?,
                referenced_table: TableRef {
                    schema: Some(row.try_get(2)?),
                    name: row.try_get(3)?,
                },
                referenced_columns: row.try_get(4)?,
            })
        })
        .collect()
}
