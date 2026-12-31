// These need the server from `compose.yaml`: `make db-up && make test-db`.

use std::{sync::Arc, time::Duration};

use async_trait::async_trait;
use dbee_core::{
    ChangeSet, ConnectionParams, CsvImport, DescriptionChange, Dialer, Driver, Error,
    ExecutionContext, ExportFormat, ExportSource, Field, PageRequest, Result, ResultPage,
    RowChange, SqlDriver, TableKind, TableRef, TlsMode, TransactionState, Transport, Value,
    run_script,
};
use secrecy::SecretString;
use tokio::net::TcpStream;

use super::{MysqlConnector, MysqlDriver};

// Written by the server container when it starts.
const AUTHORITY: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/dev-certs/ca.crt");

// Reaches the server as a tunnel would, without SSH.
struct Direct;

#[async_trait]
impl Dialer for Direct {
    async fn dial(self: Arc<Self>, _: String, port: u16) -> Result<Box<dyn Transport>> {
        let stream = TcpStream::connect(("127.0.0.1", port))
            .await
            .map_err(|error| Error::Connection {
                message: error.to_string(),
            })?;
        Ok(Box::new(stream))
    }
}

fn connector(
    host: &str,
    tls: TlsMode,
    root_certificate: Option<&str>,
    read_only: bool,
) -> MysqlConnector {
    let params = ConnectionParams::Mysql {
        host: host.into(),
        port: 53306,
        database: "dbee".into(),
        user: "root".into(),
        tls,
        root_certificate: root_certificate.map(Into::into),
    };
    let password = SecretString::from("dbee");
    MysqlConnector::new(&params, Some(&password), read_only).unwrap()
}

fn context() -> ExecutionContext {
    ExecutionContext::default()
}

async fn connect() -> MysqlDriver {
    connector("localhost", TlsMode::Prefer, None, false)
        .connect(&context())
        .await
        .unwrap()
}

async fn run(driver: &MysqlDriver, sql: &str) -> Result<ResultPage> {
    driver
        .execute(sql, &[], PageRequest::default(), &context())
        .await
}

// A fresh table, so tests can run at the same time.
async fn create(driver: &MysqlDriver, name: &str, definition: &str) -> TableRef {
    run(driver, &format!("DROP TABLE IF EXISTS `{name}`"))
        .await
        .unwrap();
    run(driver, &format!("CREATE TABLE `{name}` {definition}"))
        .await
        .unwrap();
    TableRef {
        schema: Some("dbee".into()),
        name: name.into(),
    }
}

async fn count(driver: &MysqlDriver, table: &str) -> Value {
    let page = run(driver, &format!("SELECT COUNT(*) FROM `{table}`"))
        .await
        .unwrap();
    page.rows[0][0].clone()
}

fn text(value: &str) -> Value {
    Value::Text(value.into())
}

#[tokio::test]
#[ignore = "needs make db-up"]
async fn tls_modes_and_the_tunnel_connect() {
    let cipher = "SHOW SESSION STATUS LIKE 'Ssl_cipher'";
    for (tls, certificate, encrypted) in [
        (TlsMode::Disable, None, false),
        (TlsMode::Prefer, None, true),
        (TlsMode::Require, None, true),
        (TlsMode::VerifyFull, Some(AUTHORITY), true),
    ] {
        let direct = connector("localhost", tls, certificate, false);
        for connector in [direct.clone(), direct.through(Arc::new(Direct))] {
            let driver = connector.connect(&context()).await.unwrap();
            let page = run(&driver, cipher).await.unwrap();
            assert_eq!(page.rows[0][1] != text(""), encrypted, "{tls:?}");
            driver.close().await.unwrap();
        }
    }
    // The system does not trust the private authority.
    let untrusted = connector("localhost", TlsMode::VerifyFull, None, false);
    assert!(untrusted.connect(&context()).await.is_err());
    // A refused address of `localhost` does not hide why the login failed.
    let params = ConnectionParams::Mysql {
        host: "localhost".into(),
        port: 53306,
        database: String::new(),
        user: "root".into(),
        tls: TlsMode::Prefer,
        root_certificate: None,
    };
    let wrong = SecretString::from("wrong");
    let refused = MysqlConnector::new(&params, Some(&wrong), false).unwrap();
    let Err(Error::Connection { message }) = refused.connect(&context()).await else {
        panic!("a wrong password must fail");
    };
    assert!(message.contains("Access denied"), "{message}");
    // Nor does the certificate name an address.
    let other = connector("127.0.0.1", TlsMode::VerifyFull, Some(AUTHORITY), false);
    assert!(other.connect(&context()).await.is_err());
}

#[tokio::test]
#[ignore = "needs make db-up"]
async fn decodes_types_in_both_formats() {
    let driver = connect().await;
    create(
        &driver,
        "types",
        "(i INT, u BIGINT UNSIGNED, d DECIMAL(30,10), f FLOAT, at DATETIME(3), day DATE,
          t TIME, j JSON, b VARBINARY(4), bits BIT(9), e ENUM('a','b'), s SET('x','y'),
          n VARCHAR(5))",
    )
    .await;
    run(
        &driver,
        "INSERT INTO types VALUES (-1, 18446744073709551615, 12345678901234567890.0000000001,
         0.1, '2026-01-02 03:04:05.12', '2026-01-02', '-26:03:04', '{\"a\": 1}', X'00ff',
         b'100000001', 'b', 'x,y', NULL)",
    )
    .await
    .unwrap();
    let expected = vec![
        Value::Int(-1),
        Value::Decimal(u64::MAX.to_string()),
        Value::Decimal("12345678901234567890.0000000001".into()),
        Value::Float(0.1),
        Value::Temporal("2026-01-02 03:04:05.120".into()),
        Value::Temporal("2026-01-02".into()),
        Value::Temporal("-26:03:04".into()),
        Value::Json("{\"a\": 1}".into()),
        Value::Bytes(vec![0, 255]),
        Value::Int(257),
        text("b"),
        text("x,y"),
        Value::Null,
    ];
    // Prepared statements answer in binary.
    let page = run(&driver, "SELECT * FROM types").await.unwrap();
    assert_eq!(page.rows[0], expected);
    assert_eq!(page.columns[1].type_name, "bigint unsigned");
    assert_eq!(page.columns[8].type_name, "varbinary");
    assert_eq!(page.columns[10].type_name, "enum");
}

#[tokio::test]
#[ignore = "needs make db-up"]
async fn reads_the_comments_of_the_user() {
    let driver = connect().await;
    let table = create(
        &driver,
        "commented",
        r#"(id INT PRIMARY KEY, active BOOLEAN COMMENT 'It''s "false"\nonce closed')
           COMMENT = 'Who ''buys'''"#,
    )
    .await;
    let bare = create(&driver, "uncommented", "(id INT)").await;
    run(
        &driver,
        "CREATE OR REPLACE VIEW commented_view AS SELECT * FROM commented",
    )
    .await
    .unwrap();
    let view = TableRef {
        name: "commented_view".into(),
        ..table.clone()
    };
    let read = async |table: &TableRef| {
        let found = driver.describe_table(table, &context()).await.unwrap();
        let columns: Vec<_> = found.columns.into_iter().map(|c| c.comment).collect();
        (found.comment, columns)
    };
    let active = Some("It's \"false\"\nonce closed".to_owned());
    assert_eq!(
        read(&table).await,
        (Some("Who 'buys'".into()), vec![None, active])
    );
    assert_eq!(read(&bare).await, (None, vec![None]));
    // What MySQL itself says about a view is not a comment of the user.
    assert_eq!(read(&view).await.0, None);
    assert_eq!(driver.database_comment(&context()).await, Ok(None));
    run(&driver, "DROP VIEW commented_view").await.unwrap();
}

#[tokio::test]
#[ignore = "needs make db-up"]
async fn rows_are_edited_by_key_even_with_floats_and_collations() {
    let driver = connect().await;
    let table = create(
        &driver,
        "edits",
        "(id BIGINT UNSIGNED PRIMARY KEY, name VARCHAR(20), ratio FLOAT, doc JSON)",
    )
    .await;
    run(
        &driver,
        "INSERT INTO edits VALUES (18446744073709551615, 'Ana', 0.1, '[1]'),
         (18446744073709551614, 'Bo', 1, NULL)",
    )
    .await
    .unwrap();
    let structure = driver.describe_table(&table, &context()).await.unwrap();
    assert_eq!(structure.row_key(), Some(vec!["id".to_owned()]));
    let rows = run(&driver, "SELECT * FROM edits ORDER BY id DESC")
        .await
        .unwrap()
        .rows;
    let field = |column: &str, value: &Value| Field {
        column: column.into(),
        value: value.clone(),
    };
    let update = |name: &str| ChangeSet {
        table: table.clone(),
        changes: vec![RowChange::Update {
            key: vec![field("id", &rows[0][0])],
            original: vec![
                field("name", &rows[0][1]),
                field("ratio", &rows[0][2]),
                field("doc", &rows[0][3]),
            ],
            values: vec![field("name", &text(name))],
        }],
    };
    // Setting what is already there still matches the row.
    assert_eq!(
        driver.apply_changes(&update("Ana"), &context()).await,
        Ok(1)
    );
    // Someone else changed only the case, which the collation ignores.
    run(&driver, "UPDATE edits SET name = 'ANA' WHERE name = 'Ana'")
        .await
        .unwrap();
    assert_eq!(
        driver.apply_changes(&update("Eve"), &context()).await,
        Err(Error::RowMismatch)
    );
    let insert = ChangeSet {
        table: table.clone(),
        changes: vec![
            RowChange::Insert {
                values: vec![field("id", &Value::Int(1))],
            },
            RowChange::Insert {
                values: vec![field("id", &Value::Int(1))],
            },
        ],
    };
    assert!(driver.apply_changes(&insert, &context()).await.is_err());
    assert_eq!(count(&driver, "edits").await, Value::Int(2));
}

#[tokio::test]
#[ignore = "needs make db-up"]
async fn transactions_and_counted_writes_can_be_undone() {
    let driver = connect().await;
    create(&driver, "reverted", "(id INT PRIMARY KEY)").await;
    run(&driver, "INSERT INTO reverted VALUES (1), (2)")
        .await
        .unwrap();
    let delete = "DELETE FROM reverted";
    let page = PageRequest::default();
    for expected in [None, Some(1)] {
        let result = driver
            .execute_expecting(delete, &[], page, expected, &context())
            .await
            .unwrap();
        assert_eq!(result.rows_affected, Some(2));
        assert_eq!(count(&driver, "reverted").await, Value::Int(2));
    }
    assert!(
        driver
            .execute_expecting("DROP TABLE reverted", &[], page, None, &context())
            .await
            .is_err()
    );
    driver.begin(&context()).await.unwrap();
    assert_eq!(
        driver.transaction_state(&context()).await,
        Ok(TransactionState::Active)
    );
    driver
        .execute_expecting(delete, &[], page, Some(2), &context())
        .await
        .unwrap();
    assert_eq!(count(&driver, "reverted").await, Value::Int(0));
    driver.rollback(&context()).await.unwrap();
    assert_eq!(count(&driver, "reverted").await, Value::Int(2));
    assert_eq!(
        driver.transaction_state(&context()).await,
        Ok(TransactionState::Idle)
    );
    // Several statements are never run at once, even those typed as one.
    for sql in [
        "SELECT 1; DELETE FROM reverted",
        "BEGIN; DELETE FROM reverted",
    ] {
        assert!(run(&driver, sql).await.is_err(), "{sql}");
    }
    assert_eq!(count(&driver, "reverted").await, Value::Int(2));

    // One table without transactions, anywhere, stops counting by undoing.
    // Checked here because it affects every session of the server.
    run(&driver, "DROP DATABASE IF EXISTS legacy")
        .await
        .unwrap();
    run(&driver, "CREATE DATABASE IF NOT EXISTS legacy")
        .await
        .unwrap();
    run(&driver, "CREATE TABLE legacy.old (id INT) ENGINE = MyISAM")
        .await
        .unwrap();
    run(&driver, "INSERT INTO legacy.old VALUES (1)")
        .await
        .unwrap();
    let delete = "DELETE FROM legacy.old";
    let counted = driver
        .execute_expecting(delete, &[], page, None, &context())
        .await
        .unwrap();
    assert_eq!(counted.rows_affected, None);
    let edit = ChangeSet {
        table: TableRef {
            schema: Some("legacy".into()),
            name: "old".into(),
        },
        changes: vec![RowChange::Insert { values: Vec::new() }],
    };
    assert!(driver.apply_changes(&edit, &context()).await.is_err());
    let rows = run(&driver, "SELECT * FROM legacy.old").await.unwrap().rows;
    assert_eq!(rows, [[Value::Int(1)]]);
    // A table without transactions is not written while probing either.
    run(&driver, "SET GLOBAL log_bin_trust_function_creators = 1")
        .await
        .unwrap();
    run(
        &driver,
        "CREATE FUNCTION legacy.add_row() RETURNS INT DETERMINISTIC MODIFIES SQL DATA
         BEGIN INSERT INTO legacy.old VALUES (2); RETURN 1; END",
    )
    .await
    .unwrap();
    run(&driver, "SELECT legacy.add_row()").await.unwrap();
    let rows = run(&driver, "SELECT * FROM legacy.old").await.unwrap().rows;
    assert_eq!(rows.len(), 2);
    run(&driver, "DROP DATABASE legacy").await.unwrap();
}

#[tokio::test]
#[ignore = "needs make db-up"]
async fn read_only_sessions_reject_every_write() {
    let setup = connect().await;
    create(&setup, "locked", "(id INT)").await;
    run(&setup, "DROP FUNCTION IF EXISTS dbee.sneaky")
        .await
        .unwrap();
    run(&setup, "SET GLOBAL log_bin_trust_function_creators = 1")
        .await
        .unwrap();
    run(
        &setup,
        "CREATE FUNCTION dbee.sneaky() RETURNS INT DETERMINISTIC MODIFIES SQL DATA
         BEGIN INSERT INTO dbee.locked VALUES (1); RETURN 1; END",
    )
    .await
    .unwrap();
    let driver = connector("localhost", TlsMode::Prefer, None, true)
        .connect(&context())
        .await
        .unwrap();
    for sql in [
        "INSERT INTO locked VALUES (1)",
        "SELECT sneaky()",
        "SET SESSION TRANSACTION READ WRITE",
        "SET GLOBAL max_connections = 10",
        "DROP TABLE locked",
        "SELECT * FROM locked INTO OUTFILE '/tmp/x'",
    ] {
        assert!(run(&driver, sql).await.is_err(), "{sql}");
    }
    let page = PageRequest::default();
    let context = context();
    let read = async |driver, sql| dbee_core::run_read(driver, sql, page, &context).await;
    for sql in [
        "SELECT count(*) FROM locked",
        "SHOW CREATE TABLE locked",
        "DESC locked",
    ] {
        assert!(!read(&driver, sql).await.unwrap().rows.is_empty(), "{sql}");
    }
    for sql in ["INSERT INTO locked VALUES (1)", "SELECT 1 INTO @a"] {
        assert_eq!(read(&driver, sql).await, Err(Error::ReadOnly), "{sql}");
    }
    // It reads like a query, so only the database can refuse it.
    assert!(read(&driver, "SELECT sneaky()").await.is_err());
    assert!(read(&setup, "SELECT 1").await.is_err());
    run(&driver, "SET NAMES utf8mb4 COLLATE utf8mb4_bin")
        .await
        .unwrap();
    run(&driver, "START TRANSACTION READ WRITE").await.unwrap();
    assert!(run(&driver, "SELECT sneaky()").await.is_err());
    run(&driver, "ROLLBACK").await.unwrap();
    assert_eq!(count(&driver, "locked").await, Value::Int(0));
}

#[tokio::test]
#[ignore = "needs make db-up"]
async fn only_statements_that_cannot_write_are_paged() {
    let driver = connect().await;
    create(&driver, "paged", "(id INT)").await;
    create(&driver, "paged_log", "(id INT)").await;
    run(&driver, "INSERT INTO paged VALUES (1), (2), (3)")
        .await
        .unwrap();
    run(&driver, "SET GLOBAL log_bin_trust_function_creators = 1")
        .await
        .unwrap();
    run(&driver, "DROP FUNCTION IF EXISTS dbee.paged_write")
        .await
        .unwrap();
    run(
        &driver,
        "CREATE FUNCTION dbee.paged_write(v INT) RETURNS INT DETERMINISTIC MODIFIES SQL DATA
         BEGIN INSERT INTO dbee.paged_log VALUES (v); RETURN v; END",
    )
    .await
    .unwrap();
    let two = PageRequest::new(0, 2);
    let read = "SELECT id FROM paged";
    let page = driver.execute(read, &[], two, &context()).await.unwrap();
    assert!(page.has_more);
    let write = "SELECT paged_write(id) FROM paged";
    let page = driver.execute(write, &[], two, &context()).await.unwrap();
    assert_eq!(page.rows.len(), 2);
    assert!(!page.has_more);
    // It ran once, over every row.
    assert_eq!(count(&driver, "paged_log").await, Value::Int(3));

    // Nor is a function that ignores its own errors left without writing.
    run(&driver, "DROP FUNCTION IF EXISTS dbee.quiet_write")
        .await
        .unwrap();
    run(
        &driver,
        "CREATE FUNCTION dbee.quiet_write(v INT) RETURNS INT DETERMINISTIC MODIFIES SQL DATA
         BEGIN DECLARE CONTINUE HANDLER FOR SQLEXCEPTION BEGIN END;
         INSERT INTO dbee.paged_log VALUES (v); RETURN v; END",
    )
    .await
    .unwrap();
    let quiet = "SELECT quiet_write(id) FROM paged";
    let page = driver.execute(quiet, &[], two, &context()).await.unwrap();
    assert_eq!(count(&driver, "paged_log").await, Value::Int(6));
    assert!(!page.has_more);

    // A transaction of the user cannot be probed, and stays open.
    driver.begin(&context()).await.unwrap();
    let page = driver.execute(read, &[], two, &context()).await.unwrap();
    assert!(!page.has_more);
    assert_eq!(
        driver.transaction_state(&context()).await,
        Ok(TransactionState::Active)
    );
    driver.rollback(&context()).await.unwrap();

    // Reading does not release the locks of the user.
    run(&driver, "LOCK TABLES paged READ").await.unwrap();
    run(&driver, read).await.unwrap();
    assert!(run(&driver, "SELECT * FROM paged_log").await.is_err());
    run(&driver, "UNLOCK TABLES").await.unwrap();
    run(&driver, "SELECT * FROM paged_log").await.unwrap();
}

#[tokio::test]
#[ignore = "needs make db-up"]
async fn cancellation_stops_the_statement_and_keeps_the_session() {
    let driver = connect().await;
    let brief = ExecutionContext {
        timeout: Duration::from_millis(300),
        ..context()
    };
    let slow = "SELECT SLEEP(20) /* dbee_slow */";
    let outcome = driver
        .execute(slow, &[], PageRequest::default(), &brief)
        .await;
    assert_eq!(outcome, Err(Error::Timeout));
    let running = run(
        &driver,
        "SELECT COUNT(*) FROM information_schema.PROCESSLIST
         WHERE INFO LIKE 'SELECT SLEEP(20)%'",
    )
    .await
    .unwrap();
    assert_eq!(running.rows[0][0], Value::Int(0));
}

#[tokio::test]
#[ignore = "needs make db-up"]
async fn browses_exports_and_imports_a_table() {
    let driver = connect().await;
    let table = create(
        &driver,
        "items",
        "(id INT AUTO_INCREMENT PRIMARY KEY, name VARCHAR(20), owner INT,
          CONSTRAINT items_owner FOREIGN KEY (owner) REFERENCES items (id))",
    )
    .await;
    let file = std::env::temp_dir().join(format!("dbee-mysql-{}.csv", std::process::id()));
    std::fs::write(&file, "name\nAna\nBo\nCy\n").unwrap();
    let import = CsvImport {
        table: table.clone(),
        columns: vec![Some("name".into())],
        header: true,
    };
    assert_eq!(driver.import_csv(&import, &file, &context()).await, Ok(3));

    let query = dbee_core::TableQuery {
        table: table.clone(),
        filters: Vec::new(),
        mode: dbee_core::MatchMode::All,
        sort: Vec::new(),
    };
    let first = driver
        .query_table(&query, PageRequest::new(0, 2), &context())
        .await
        .unwrap();
    assert!(first.has_more);
    assert_eq!(first.rows.len(), 2);
    let second = driver
        .execute(
            "SELECT name FROM items ORDER BY id",
            &[],
            PageRequest::new(2, 2),
            &context(),
        )
        .await
        .unwrap();
    assert_eq!(second.rows, [[text("Cy")]]);
    assert!(!second.has_more);
    assert_eq!(driver.count_table(&query, &context()).await, Ok(3));

    let source = ExportSource::Table { query };
    let exported = driver
        .export(&source, ExportFormat::Csv, &file, &context())
        .await;
    assert_eq!(exported, Ok(3));
    let written = std::fs::read_to_string(&file).unwrap();
    assert!(written.starts_with("id,name,owner\r\n1,Ana,\r\n"));
    std::fs::remove_file(file).unwrap();

    let tables = driver.list_tables(&context()).await.unwrap();
    assert!(
        tables
            .iter()
            .any(|t| t.table == table && t.kind == TableKind::Table)
    );
    let structure = driver.describe_table(&table, &context()).await.unwrap();
    assert_eq!(structure.columns[0].primary_key_position, Some(1));
    assert_eq!(structure.foreign_keys[0].referenced_table, table);
    let referencing = driver.referencing_keys(&table, &context()).await.unwrap();
    assert_eq!(referencing[0].columns, ["owner"]);
    let metadata = driver.metadata(&context()).await.unwrap();
    assert!(
        metadata
            .tables
            .iter()
            .any(|t| t.table == table && t.unqualified)
    );
    let diagram = driver.diagram(None, &context()).await.unwrap();
    assert_eq!(diagram.schema, "dbee");
    assert!(diagram.relations.iter().any(|r| r.table == table));
}

#[tokio::test]
#[ignore = "needs make db-up"]
async fn a_script_renumbers_ids_in_a_transaction() {
    let driver = connect().await;
    create(&driver, "renumbered", "(id INT PRIMARY KEY AUTO_INCREMENT)").await;
    run(&driver, "INSERT INTO renumbered VALUES (3), (7), (12)")
        .await
        .unwrap();
    let none = std::collections::BTreeMap::new();
    // From issue #230.
    let script = "START TRANSACTION;
        -- 1. Push all ids out of the way
        UPDATE renumbered SET id = id + 10000 ORDER BY id; -- above max(id); check the column's range
        -- 2. Assign contiguous numbers
        UPDATE renumbered t
        JOIN (
          SELECT id, ROW_NUMBER() OVER (ORDER BY id) AS rn FROM renumbered
        ) r ON r.id = t.id
        SET t.id = r.rn;
        COMMIT;
        ALTER TABLE renumbered AUTO_INCREMENT = 1;
        SELECT id FROM renumbered ORDER BY id";
    let bound = driver.dialect().bind_script(script, &none).unwrap();
    let outcome = run_script(&driver, &bound, 10, &context(), |_| {}).await;
    assert_eq!(outcome.failure, None);
    let (index, result) = outcome.result.unwrap();
    assert_eq!(index, 5);
    assert_eq!(result.rows, [1, 2, 3].map(|id| [Value::Int(id)]));

    // The transaction stays open instead of reaching its `COMMIT`.
    let script = "START TRANSACTION; DELETE FROM renumbered; SELECT nothing; COMMIT";
    let bound = driver.dialect().bind_script(script, &none).unwrap();
    let outcome = run_script(&driver, &bound, 10, &context(), |_| {}).await;
    assert!(matches!(outcome.failure, Some((2, Error::Query { .. }))));
    assert_eq!(
        driver.transaction_state(&context()).await,
        Ok(TransactionState::Active)
    );
    driver.rollback(&context()).await.unwrap();
    assert_eq!(count(&driver, "renumbered").await, Value::Int(3));

    // The bodies of procedures reach the server whole, without `DELIMITER`.
    let script = "DROP PROCEDURE IF EXISTS scripted;
        CREATE PROCEDURE scripted(n INT) BEGIN
          IF n > 1 THEN SELECT IF(n > 2, 'c', 'b') AS a; ELSE SELECT 'a'; END IF;
        END;
        CALL scripted(2); DROP PROCEDURE scripted";
    let bound = driver.dialect().bind_script(script, &none).unwrap();
    let outcome = run_script(&driver, &bound, 10, &context(), |_| {}).await;
    assert_eq!(outcome.failure, None);
    assert_eq!(outcome.result.unwrap().1.rows, [[text("b")]]);

    let reader = connector("localhost", TlsMode::Prefer, None, true)
        .connect(&context())
        .await
        .unwrap();
    let script = "SELECT 1; DELETE FROM renumbered; SELECT 2";
    let bound = reader.dialect().bind_script(script, &none).unwrap();
    let outcome = run_script(&reader, &bound, 10, &context(), |_| {}).await;
    assert_eq!(outcome.failure, Some((1, Error::ReadOnly)));
    assert_eq!(count(&driver, "renumbered").await, Value::Int(3));
}

#[tokio::test]
#[ignore = "needs make db-up"]
async fn a_new_description_keeps_the_rest_of_the_column() {
    let driver = connect().await;
    run(&driver, "DROP TABLE IF EXISTS described")
        .await
        .unwrap();
    let table = create(
        &driver,
        "described",
        r"(
            id INT UNSIGNED NOT NULL AUTO_INCREMENT,
            `odd``,'name` VARCHAR(20) CHARACTER SET latin1 COLLATE latin1_bin NOT NULL
                DEFAULT 'a''b\\c, COMMENT ''x''',
            total DECIMAL(10,2) GENERATED ALWAYS AS (n * 2) STORED,
            size INT GENERATED ALWAYS AS (LENGTH('COMMENT ''é''')) VIRTUAL NOT NULL,
            changed TIMESTAMP(3) NULL DEFAULT CURRENT_TIMESTAMP(3)
                ON UPDATE CURRENT_TIMESTAMP(3),
            kind ENUM('a', 'b,c', 'é)') DEFAULT 'é)',
            hidden INT DEFAULT NULL INVISIBLE,
            raw VARBINARY(4) DEFAULT 0x00FFAA,
            doc JSON DEFAULT (JSON_OBJECT('a', 1)),
            place GEOMETRY NOT NULL SRID 4326,
            n INT NOT NULL CHECK (n > 0),
            parent INT UNSIGNED,
            PRIMARY KEY (id), KEY by_n (n) COMMENT 'index', SPATIAL KEY (place),
            FOREIGN KEY (parent) REFERENCES described (id)
        )",
    )
    .await;
    run(
        &driver,
        "INSERT INTO described (n, place) VALUES (3, ST_SRID(POINT(1, 2), 4326))",
    )
    .await
    .unwrap();
    let shown = async || {
        let page = run(&driver, "SHOW CREATE TABLE described").await.unwrap();
        page.rows[0][1].clone()
    };
    let change = |column: Option<&str>, text: Option<&str>| DescriptionChange {
        table: table.clone(),
        column: column.map(Into::into),
        description: text.map(Into::into),
    };
    let write = async |change: &DescriptionChange| {
        let sql = driver.plan_description(change, &context()).await.unwrap();
        let applied = driver.apply_description(change, &sql, &context()).await;
        assert_eq!(applied, Ok(()), "{sql}");
    };
    let before = shown().await;
    let columns = driver.describe_table(&table, &context()).await.unwrap();
    let mut targets = vec![None];
    targets.extend(columns.columns.iter().map(|column| Some(&*column.name)));
    assert_eq!(targets.len(), 13);
    // Twice, so that a comment is also replaced.
    for text in [
        "first COMMENT 'x', y",
        "It's\n\\'; DROP TABLE described; -- ? é",
    ] {
        for target in &targets {
            write(&change(*target, Some(text))).await;
        }
        let found = driver.describe_table(&table, &context()).await.unwrap();
        assert_eq!(found.comment.as_deref(), Some(text));
        for column in found.columns {
            assert_eq!(column.comment.as_deref(), Some(text), "{}", column.name);
        }
    }
    for target in &targets {
        write(&change(*target, None)).await;
    }
    assert_eq!(shown().await, before);
    assert_eq!(count(&driver, "described").await, Value::Int(1));

    // What was approved for another definition does not run.
    let stale = change(Some("hidden"), Some("x"));
    let sql = driver.plan_description(&stale, &context()).await.unwrap();
    run(&driver, "ALTER TABLE described MODIFY hidden BIGINT")
        .await
        .unwrap();
    let refused = driver.apply_description(&stale, &sql, &context()).await;
    assert!(matches!(refused, Err(Error::InvalidInput { .. })));

    let refused = async |change: DescriptionChange| {
        let planned = driver.plan_description(&change, &context()).await;
        assert!(
            matches!(planned, Err(Error::InvalidInput { .. })),
            "{planned:?}"
        );
    };
    refused(change(Some("missing"), None)).await;
    let view = "CREATE OR REPLACE VIEW described_view AS SELECT 1 AS n";
    run(&driver, view).await.unwrap();
    let mut view = change(None, None);
    view.table.name = "described_view".into();
    refused(view).await;
    run(&driver, "DROP VIEW described_view").await.unwrap();
    // It would be committed.
    driver.begin(&context()).await.unwrap();
    refused(change(None, Some("x"))).await;
    driver.rollback(&context()).await.unwrap();
    for setting in [
        "sql_mode = 'NO_BACKSLASH_ESCAPES'",
        "character_set_client = latin1",
    ] {
        let other = connect().await;
        run(&other, &format!("SET SESSION {setting}"))
            .await
            .unwrap();
        let change = change(None, None);
        let planned = other.plan_description(&change, &context()).await;
        assert!(matches!(planned, Err(Error::InvalidInput { .. })));
        other.close().await.unwrap();
    }
    let reader = connector("localhost", TlsMode::Prefer, None, true)
        .connect(&context())
        .await
        .unwrap();
    let planned = reader
        .plan_description(&change(None, None), &context())
        .await;
    assert_eq!(planned, Err(Error::ReadOnly));
    reader.close().await.unwrap();
    driver.close().await.unwrap();
}
