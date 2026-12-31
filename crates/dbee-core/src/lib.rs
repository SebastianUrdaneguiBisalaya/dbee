//! Shared types, errors and driver traits of dbee.
//!
//! # Crate boundaries
//!
//! - `dbee-core` (this crate): contracts shared by every other crate. It does no
//!   database or network I/O, only reads and writes CSV and JSON files, and depends on no database driver and not on Tauri.
//! - `dbee-postgres`, `dbee-mysql`, `dbee-sqlite`, `dbee-redis`: one driver each. They depend
//!   on this crate and never on each other.
//! - `dbee-ssh`: tunnels that drivers reach through [`Dialer`].
//! - `dbee-storage`: saved connections, history and credentials.
//! - `dbee-ai`: the AI providers.
//! - `dbee-desktop`: wires the crates together and exposes Tauri commands.
//!
//! Redis implements [`Driver`] only; its key-value API lives in its own crate.

mod ai;
mod browse;
mod changes;
mod connection;
mod context;
mod descriptions;
mod diagram;
mod driver;
mod error;
mod export;
mod import;
mod metadata;
mod page;
mod parameters;
mod proposal;
mod read;
mod result;
mod schema;
mod script;
mod secrets;
mod sql;
mod statement;
mod transport;
mod value;
mod view;

pub use ai::{AiProvider, Usage};
pub use browse::{Condition, Filter, MatchMode, Sort, TableQuery};
pub use changes::{ChangeSet, Field, PlannedStatement, RowChange};
pub use connection::{ConnectionParams, SshParams, TlsMode};
pub use context::ExecutionContext;
pub use descriptions::{Description, DescriptionChange};
pub use diagram::{DiagramColumn, DiagramRelation, DiagramTable, SchemaDiagram};
pub use driver::{Driver, SqlDriver, TransactionState, test_connection};
pub use error::{Error, Result};
pub use export::{ExportFile, ExportFormat, ExportSource};
pub use import::{CsvImport, ImportRows, read_csv_sample};
pub use metadata::{Metadata, MetadataCache, MetadataColumn, MetadataFunction, MetadataTable};
pub use page::PageRequest;
pub use proposal::{ChangeState, ChangeWarning, NotProposable, Proposal};
pub use read::{export_read, run_read};
pub use result::{Column, ResultPage};
pub use schema::{
    ColumnInfo, ForeignKey, IndexInfo, ReferencingKey, TableKind, TableRef, TableStructure,
    TableSummary,
};
pub use script::{ScriptOutcome, ScriptStatement, StatementRun, run_script};
pub use secrets::carries_credentials;
pub use sql::SqlDialect;
pub use statement::{Destructive, DestructiveStatement};
pub use tokio_util::sync::CancellationToken;
pub use transport::{Dialer, Transport};
pub use value::Value;
pub use view::{ChartKind, ChartTheme, ResultView, ViewColumn};
