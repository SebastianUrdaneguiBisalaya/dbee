//! The tools of the model and what it is told in return.
//!
//! This is what keeps private mode private: everything the model learns about
//! a database is written here, and nothing here writes a row.

use dbee_core::{
    ColumnInfo, Description, DescriptionChange, Error, ExecutionContext, PageRequest, Result,
    ResultPage, SqlDialect, SqlDriver, TableKind, TableRef, TableStructure, TableSummary, run_read,
};
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::{Value, json};

use crate::wire::{Call, Outcome};

pub(crate) const RUN_QUERY: &str = "run_query";

// Enough to choose from. The model can search among the rest.
const MAX_LISTED: usize = 500;
const MAX_DESCRIBED: usize = 20;
const MAX_COLUMNS: usize = 300;
const MAX_COMMENT_CHARS: usize = DescriptionChange::MAX_CHARS;

/// A tool as it is offered to the model.
pub(crate) struct Tool {
    pub(crate) name: &'static str,
    pub(crate) description: &'static str,
    /// JSON schema of its arguments.
    pub(crate) parameters: Value,
}

pub(crate) fn all() -> [Tool; 3] {
    let object = |properties: Value, required: &[&str]| {
        json!({
            "type": "object",
            "properties": properties,
            "required": required,
            "additionalProperties": false,
        })
    };
    let table = object(
        json!({
            "schema": {
                "type": ["string", "null"],
                "description": "Schema of the table as list_tables returned it",
            },
            "name": { "type": "string", "description": "Name of the table, without its schema" },
        }),
        &["schema", "name"],
    );
    [
        Tool {
            name: "list_tables",
            description: "Lists the tables and views of the database.",
            parameters: object(
                json!({
                    "search": {
                        "type": ["string", "null"],
                        "description": "Only names that contain this text. Null for all of them.",
                    },
                }),
                &["search"],
            ),
        },
        Tool {
            name: "describe_tables",
            description: "Returns the columns, keys and comments of up to 20 tables. Use it \
                          before writing a query about a table.",
            parameters: object(
                json!({ "tables": { "type": "array", "items": table } }),
                &["tables"],
            ),
        },
        Tool {
            name: RUN_QUERY,
            description: "Runs one SQL statement that only reads and shows its rows to the user. \
                          Returns whether it worked and the columns of the result, never its rows.",
            parameters: object(
                json!({ "sql": { "type": "string", "description": "A single SQL statement" } }),
                &["sql"],
            ),
        },
    ]
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ListTables {
    search: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DescribeTables {
    tables: Vec<TableRef>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RunQuery {
    sql: String,
}

/// A valid use of a tool.
pub(crate) enum Action {
    List { search: Option<String> },
    Describe { tables: Vec<TableRef> },
    Query { sql: String },
}

impl Action {
    /// Reads the arguments of `call`, or tells the model what is wrong.
    pub(crate) fn parse(call: &Call) -> std::result::Result<Self, String> {
        match call.name.as_str() {
            "list_tables" => read(call).map(|ListTables { search }| Self::List { search }),
            "describe_tables" => {
                let DescribeTables { tables } = read(call)?;
                if tables.is_empty() || tables.len() > MAX_DESCRIBED {
                    return Err(format!("Ask for 1 to {MAX_DESCRIBED} tables."));
                }
                Ok(Self::Describe { tables })
            }
            RUN_QUERY => {
                let RunQuery { sql } = read(call)?;
                if sql.trim().is_empty() {
                    return Err("The statement is empty.".into());
                }
                Ok(Self::Query { sql })
            }
            _ => Err("There is no such tool.".into()),
        }
    }
}

fn read<T: DeserializeOwned>(call: &Call) -> std::result::Result<T, String> {
    // The model wrote them, so the reason holds nothing it does not know.
    serde_json::from_str(&call.arguments).map_err(|error| format!("Invalid arguments: {error}."))
}

/// What the model is told about a call.
pub(crate) fn outcome(call: &Call, told: std::result::Result<Value, String>) -> Outcome {
    let failed = told.is_err();
    Outcome {
        call: call.id.clone(),
        content: match told {
            Ok(value) => value.to_string(),
            Err(message) => message,
        },
        failed,
    }
}

pub(crate) async fn list(
    driver: &dyn SqlDriver,
    search: Option<&str>,
    context: &ExecutionContext,
) -> Result<Value> {
    let search = search.unwrap_or_default().trim().to_lowercase();
    let mut tables = driver.list_tables(context).await?;
    tables.retain(|summary| qualified(&summary.table).to_lowercase().contains(&search));
    let omitted = tables.len().saturating_sub(MAX_LISTED);
    let tables: Vec<_> = tables
        .iter()
        .take(MAX_LISTED)
        .map(|TableSummary { table, kind }| {
            let mut listed = json!({ "schema": table.schema, "name": table.name });
            if *kind == TableKind::View {
                listed["view"] = true.into();
            }
            listed
        })
        .collect();
    let mut told = json!({ "tables": tables });
    if omitted > 0 {
        told["omitted"] = omitted.into();
        told["note"] = "Search by name to find the ones left out.".into();
    }
    Ok(told)
}

/// Describes every one of `tables`, telling which could not be read.
///
/// # Errors
///
/// Fails only if the rest could not be read either.
pub(crate) async fn describe(
    driver: &dyn SqlDriver,
    tables: &[TableRef],
    descriptions: &[Description],
    context: &ExecutionContext,
) -> Result<Value> {
    let mut described = Vec::new();
    for table in tables {
        described.push(match driver.describe_table(table, context).await {
            Ok(mut structure) => {
                structure.add_descriptions(table, descriptions);
                description(table, &structure)
            }
            Err(Error::Query { .. } | Error::InvalidInput { .. }) => json!({
                "schema": table.schema,
                "name": table.name,
                "error": "The table does not exist or cannot be read.",
            }),
            Err(error) => return Err(error),
        });
    }
    Ok(json!({ "tables": described }))
}

// Defaults and indexes are left out, because both can hold values.
fn description(table: &TableRef, structure: &TableStructure) -> Value {
    let columns: Vec<_> = structure
        .columns
        .iter()
        .take(MAX_COLUMNS)
        .map(column)
        .collect();
    let mut told = json!({
        "schema": table.schema,
        "name": table.name,
        "columns": columns,
    });
    if let Some(comment) = &structure.comment {
        told["comment"] = shortened(comment).into();
    }
    let omitted = structure.columns.len().saturating_sub(MAX_COLUMNS);
    if omitted > 0 {
        told["omitted_columns"] = omitted.into();
    }
    if !structure.foreign_keys.is_empty() {
        let keys = structure.foreign_keys.iter().map(|key| {
            json!({
                "columns": key.columns,
                "references": qualified(&key.referenced_table),
                "referenced_columns": key.referenced_columns,
            })
        });
        told["foreign_keys"] = keys.collect();
    }
    told
}

fn column(column: &ColumnInfo) -> Value {
    let mut told = json!({ "name": column.name, "type": type_name(&column.type_name) });
    if column.nullable {
        told["nullable"] = true.into();
    }
    if column.primary_key_position.is_some() {
        told["primary_key"] = true.into();
    }
    if let Some(comment) = &column.comment {
        told["comment"] = shortened(comment).into();
    }
    told
}

// The type of MySQL enumerations lists their values.
fn type_name(name: &str) -> &str {
    let quoted = |name: &str| name.contains(['\'', '"']);
    if !quoted(name) {
        return name;
    }
    let kind = name.split('(').next().unwrap_or_default().trim();
    if quoted(kind) { "unknown" } else { kind }
}

fn qualified(table: &TableRef) -> String {
    match &table.schema {
        Some(schema) => format!("{schema}.{}", table.name),
        None => table.name.clone(),
    }
}

pub(crate) fn shortened(comment: &str) -> String {
    comment.chars().take(MAX_COMMENT_CHARS).collect()
}

/// Runs a query of the model, which has to only read.
pub(crate) async fn query(
    driver: &dyn SqlDriver,
    sql: &str,
    context: &ExecutionContext,
) -> Result<ResultPage> {
    run_read(driver, sql, PageRequest::default(), context).await
}

/// What the model learns of a result: its columns and nothing else.
pub(crate) fn result(page: &ResultPage) -> Value {
    let columns: Vec<_> = page
        .columns
        .iter()
        .map(|column| json!({ "name": column.name, "type": type_name(&column.type_name) }))
        .collect();
    json!({ "worked": true, "columns": columns })
}

/// What the model learns of a failed query, or `None` for a failure that is not
/// about the query, which ends the answer.
pub(crate) fn query_failure(dialect: SqlDialect, sql: &str, error: &Error) -> Option<String> {
    let told = match error {
        Error::Query { message, code } => return Some(explain(dialect, sql, message, code)),
        Error::ReadOnly => {
            "Nothing ran: only statements that read can run. Show the statement to the user \
             instead."
        }
        Error::MultipleStatements => "Nothing ran: send one statement at a time.",
        Error::Timeout => "The query took too long and was stopped.",
        // Its message can quote the statement, but also a value.
        Error::InvalidInput { .. } => "The query is not valid.",
        _ => return None,
    };
    Some(told.into())
}

// The message of a database can quote a value, as in "invalid input syntax for
// type integer: "secret"", so it is never sent. It is replaced by the meaning
// of its code and, if it is about a name, by the words that the model wrote.
fn explain(dialect: SqlDialect, sql: &str, message: &str, code: &Option<String>) -> String {
    let code = code.as_deref().unwrap_or_default();
    let known = match dialect {
        SqlDialect::Sqlite => sqlite_failure(message),
        SqlDialect::Postgres | SqlDialect::Mysql => state_failure(code),
    };
    let Some((meaning, names)) = known else {
        return if code.is_empty() {
            "The query failed.".into()
        } else {
            format!("The query failed with code {code}.")
        };
    };
    let mut told = format!("The query failed: {meaning}");
    if !code.is_empty() {
        told.push_str(&format!(" (code {code})"));
    }
    if names {
        // SQLite repeats the whole statement after what it says.
        let message = message.split(sql.trim()).next().unwrap_or_default();
        let written: Vec<_> = words(sql).collect();
        let mut quoted: Vec<_> = words(message)
            .filter(|word| written.contains(word))
            .collect();
        quoted.dedup();
        if !quoted.is_empty() {
            told.push_str(&format!(", about: {}", quoted.join(" ")));
        }
    }
    told.push('.');
    told
}

fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !(c.is_alphanumeric() || matches!(c, '_' | '.' | '$')))
        .map(|word| word.trim_matches('.'))
        .filter(|word| !word.is_empty())
}

// The meaning of a SQLSTATE, and whether its message is about names.
fn state_failure(state: &str) -> Option<(&'static str, bool)> {
    Some(match state {
        "42P01" | "42S02" => ("a table does not exist", true),
        "42703" | "42S22" => ("a column does not exist", true),
        "42883" => (
            "a function or operator does not exist for those types",
            true,
        ),
        "3F000" => ("a schema does not exist", true),
        "42702" | "23000" | "42P09" => ("a name is ambiguous", true),
        "42803" => ("a column has to be grouped or aggregated", true),
        "42601" => ("syntax error", true),
        // MySQL has a single state for most mistakes of a statement.
        "42000" => ("syntax error, wrong use of a function or no access", true),
        "42804" => ("the types do not match", false),
        "42501" => ("the user has no access", false),
        "22P02" | "22007" | "22008" | "22018" => ("a value cannot be read as its type", false),
        "22012" => ("division by zero", false),
        "21000" => ("a subquery returned more than one row", false),
        _ => return None,
    })
}

// SQLite has one code for every mistake, so they are told apart by how the
// message starts, which is always text of SQLite itself.
fn sqlite_failure(message: &str) -> Option<(&'static str, bool)> {
    const KNOWN: &[(&str, &str)] = &[
        ("no such table", "a table does not exist"),
        ("no such column", "a column does not exist"),
        ("no such function", "a function does not exist"),
        ("ambiguous column name", "a name is ambiguous"),
        ("misuse of", "wrong use of an aggregate or window function"),
        ("wrong number of arguments", "wrong number of arguments"),
        ("near ", "syntax error"),
        ("incomplete input", "the statement is incomplete"),
    ];
    KNOWN
        .iter()
        .find(|(start, _)| message.starts_with(start))
        .map(|(_, meaning)| (*meaning, true))
}

#[cfg(test)]
mod tests {
    use dbee_core::{Error, SqlDialect};

    use super::{Action, query_failure, type_name};
    use crate::wire::Call;

    fn parse(name: &str, arguments: &str) -> std::result::Result<Action, String> {
        Action::parse(&Call {
            id: "1".into(),
            name: name.into(),
            arguments: arguments.into(),
        })
    }

    #[test]
    fn arguments_have_to_follow_the_schema() {
        assert!(parse("run_query", r#"{"sql":"SELECT 1"}"#).is_ok());
        assert!(parse("list_tables", "{}").is_ok());
        let many = format!(
            r#"{{"tables":[{}]}}"#,
            vec![r#"{"schema":null,"name":"t"}"#; 21].join(",")
        );
        for (name, arguments) in [
            ("run_query", "{}"),
            ("run_query", r#"{"sql":" "}"#),
            ("run_query", r#"{"sql":1}"#),
            ("run_query", r#"{"sql":"SELECT 1","confirmed":true}"#),
            ("run_query", r#"{"sql":"SEL"#),
            ("describe_tables", r#"{"tables":["t"]}"#),
            ("describe_tables", r#"{"tables":[]}"#),
            ("describe_tables", &many),
            ("drop_table", "{}"),
        ] {
            assert!(parse(name, arguments).is_err(), "{name} {arguments}");
        }
    }

    #[test]
    fn enumerations_lose_their_values() {
        assert_eq!(type_name("enum('gold','silver')"), "enum");
        assert_eq!(type_name("set('a')"), "set");
        assert_eq!(type_name("numeric(10,2)"), "numeric(10,2)");
        assert_eq!(type_name("'odd'"), "unknown");
    }

    #[test]
    fn errors_say_what_is_wrong_without_values() {
        let explain = |dialect, sql, message: &str, code: &str| {
            let error = Error::Query {
                message: message.into(),
                code: Some(code.into()),
            };
            query_failure(dialect, sql, &error).unwrap()
        };
        let postgres = SqlDialect::Postgres;
        assert_eq!(
            explain(
                postgres,
                "SELECT u.nam FROM users u",
                "column u.nam does not exist",
                "42703"
            ),
            "The query failed: a column does not exist (code 42703), about: u.nam."
        );
        for (dialect, sql, message, code) in [
            (
                postgres,
                "SELECT name::int FROM users",
                "invalid input syntax for type integer: \"secret\"",
                "22P02",
            ),
            // A function can raise any code with any text.
            (postgres, "SELECT f()", "table secret is missing", "42P01"),
            (postgres, "SELECT f()", "secret", "P0001"),
            (
                SqlDialect::Mysql,
                "SELECT f()",
                "Truncated incorrect value: 'secret'",
                "22007",
            ),
            (SqlDialect::Sqlite, "SELECT f()", "malformed: secret", "1"),
            (SqlDialect::Sqlite, "SELEC", "near \"secret\": syntax", "1"),
        ] {
            let told = explain(dialect, sql, message, code);
            assert!(!told.contains("secret"), "{told}");
            assert!(told.contains(code), "{told}");
        }
    }

    #[test]
    fn only_failures_of_the_query_are_told() {
        let told = |error| query_failure(SqlDialect::Sqlite, "", &error);
        assert!(told(Error::ReadOnly).is_some());
        assert!(told(Error::Timeout).is_some());
        assert_eq!(told(Error::Cancelled), None);
        let lost = Error::Connection {
            message: String::new(),
        };
        assert_eq!(told(lost), None);
    }
}
