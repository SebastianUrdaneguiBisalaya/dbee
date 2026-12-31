// Generated from Rust by `bindings.rs`. Do not edit.

export type TlsMode = "disable" | "prefer" | "require" | "verify-full";

export type SshParams = { 
/**
 * Host name or address.
 */
host: string, 
/**
 * TCP port.
 */
port: number, 
/**
 * User to log in as.
 */
user: string, 
/**
 * Private key file. Without one, a password is used.
 */
key: string | null, };

export type ConnectionParams = { "kind": "postgres", 
/**
 * Host name or address.
 */
host: string, 
/**
 * TCP port.
 */
port: number, 
/**
 * Database name.
 */
database: string, 
/**
 * Role to log in as.
 */
user: string, 
/**
 * TLS behavior.
 */
tls: TlsMode, 
/**
 * PEM file with the authorities to trust instead of the system's, for
 * [`TlsMode::VerifyFull`]. Needed for private ones, such as Amazon RDS.
 */
rootCertificate: string | null, } | { "kind": "mysql", 
/**
 * Host name or address.
 */
host: string, 
/**
 * TCP port.
 */
port: number, 
/**
 * Default database, or empty for none.
 */
database: string, 
/**
 * Account to log in as.
 */
user: string, 
/**
 * TLS behavior.
 */
tls: TlsMode, 
/**
 * PEM file with the authorities to trust instead of the system's, for
 * [`TlsMode::VerifyFull`].
 */
rootCertificate: string | null, } | { "kind": "sqlite", 
/**
 * Path of the file.
 */
path: string, } | { "kind": "redis", 
/**
 * Host name or address.
 */
host: string, 
/**
 * TCP port.
 */
port: number, 
/**
 * Logical database number.
 */
database: number, 
/**
 * ACL user, if the server needs one.
 */
user: string | null, 
/**
 * Whether to use TLS. The server is always verified.
 */
tls: boolean, 
/**
 * PEM file with the authorities to trust instead of the system's.
 */
rootCertificate: string | null, };

export type EnvironmentColor = "red" | "orange" | "yellow" | "green" | "blue" | "purple";

export type Environment = "production" | "staging" | "development";

export type ConnectionId = string;

export type ConnectionDraft = { 
/**
 * Name shown to the user.
 */
name: string, 
/**
 * Environment mark.
 */
color: EnvironmentColor | null, 
/**
 * Which environment it is, if the user said.
 */
environment: Environment | null, 
/**
 * Whether writes must be rejected.
 */
readOnly: boolean, 
/**
 * Where and how to connect.
 */
params: ConnectionParams, 
/**
 * SSH server to go through to reach it.
 */
ssh: SshParams | null, 
/**
 * Longest a query may run, in seconds. `None` means no limit.
 */
queryTimeoutSeconds: number | null, };

export type Connection = { 
/**
 * Stable identifier.
 */
id: ConnectionId, 
/**
 * The provider whose models can read rows once the user allows it, or
 * `None` in private mode. Any other provider is in private mode too,
 * because the user was told which one it is.
 */
analysis: AiProvider | null, 
/**
 * Name shown to the user.
 */
name: string, 
/**
 * Environment mark.
 */
color: EnvironmentColor | null, 
/**
 * Which environment it is, if the user said.
 */
environment: Environment | null, 
/**
 * Whether writes must be rejected.
 */
readOnly: boolean, 
/**
 * Where and how to connect.
 */
params: ConnectionParams, 
/**
 * SSH server to go through to reach it.
 */
ssh: SshParams | null, 
/**
 * Longest a query may run, in seconds. `None` means no limit.
 */
queryTimeoutSeconds: number | null, };

export type SecretInput = { "action": "keep" } | { "action": "set", "value": string } | { "action": "remove" };

export type SavedSecrets = { password: boolean, ssh: boolean, };

export type PageRequest = { offset: number, limit: number, };

export type HistoryEntry = { 
/**
 * Identifier, increasing with time.
 */
id: number, 
/**
 * Statement, redacted if it carried credentials.
 */
statement: string, 
/**
 * When it ran, in milliseconds since the Unix epoch.
 */
executedAt: number, 
/**
 * How long it took, in milliseconds.
 */
durationMs: number, 
/**
 * Whether the database accepted it.
 */
succeeded: boolean, };

export type SavedQuery = { 
/**
 * Identifier.
 */
id: number, 
/**
 * Name, unique within its connection.
 */
name: string, 
/**
 * Statement as typed. One that seems to carry credentials is refused.
 */
statement: string, 
/**
 * When it was last saved, in milliseconds since the Unix epoch.
 */
savedAt: number, };

export type Error = { "kind": "connection", 
/**
 * Description safe to show to the user.
 */
message: string, } | { "kind": "unknownHostKey", 
/**
 * SSH server.
 */
host: string, 
/**
 * Its port.
 */
port: number, 
/**
 * SHA-256 fingerprint of the key it presented.
 */
fingerprint: string, } | { "kind": "hostKeyChanged", 
/**
 * SSH server.
 */
host: string, 
/**
 * Its port.
 */
port: number, 
/**
 * SHA-256 fingerprint of the new key.
 */
fingerprint: string, } | { "kind": "query", 
/**
 * Message reported by the database.
 */
message: string, 
/**
 * Database error code, such as a PostgreSQL SQLSTATE.
 */
code: string | null, } | { "kind": "invalidInput", 
/**
 * What is wrong with the input.
 */
message: string, } | { "kind": "storage", 
/**
 * What went wrong.
 */
message: string, } | { "kind": "fileExists" } | { "kind": "dockerNotInstalled" } | { "kind": "dockerNotRunning" } | { "kind": "docker", 
/**
 * What Docker or the system reported.
 */
message: string, } | { "kind": "aiKeyRejected" } | { "kind": "aiLimited" } | { "kind": "aiUnreachable" } | { "kind": "aiFailed", 
/**
 * Its HTTP status, or `None` if the answer made no sense.
 */
status: number | null, } | { "kind": "multipleStatements" } | { "kind": "importRow", 
/**
 * Line of the file where the row starts.
 */
line: number, 
/**
 * What is wrong with it.
 */
message: string, } | { "kind": "rowMismatch" } | { "kind": "readOnly" } | { "kind": "unconfirmed", 
/**
 * What it would destroy.
 */
reason: Destructive, 
/**
 * Rows it would update or delete, or `None` if that is not known.
 */
rows: number | null, } | { "kind": "unconfirmedScript", 
/**
 * Every one of them, in order.
 */
statements: Array<DestructiveStatement>, } | { "kind": "cancelled" } | { "kind": "timeout" };

export type Value = { "type": "null" } | { "type": "bool", "value": boolean } | { "type": "int", "value": string } | { "type": "float", "value": number | string } | { "type": "decimal", "value": string } | { "type": "text", "value": string } | { "type": "bytes", "value": Array<number> } | { "type": "json", "value": string } | { "type": "temporal", "value": string } | { "type": "other", "value": string };

export type Column = { 
/**
 * Column name or alias.
 */
name: string, 
/**
 * Type name as the database calls it.
 */
typeName: string, };

export type TableRef = { 
/**
 * Schema that owns the object, if the database has schemas.
 */
schema: string | null, 
/**
 * Object name, unquoted.
 */
name: string, };

export type TableKind = "table" | "view";

export type TableSummary = { 
/**
 * The table or view.
 */
table: TableRef, 
/**
 * Whether it is a table or a view.
 */
kind: TableKind, };

export type ColumnInfo = { 
/**
 * Column name.
 */
name: string, 
/**
 * Declared type.
 */
typeName: string, 
/**
 * Whether it accepts `NULL`.
 */
nullable: boolean, 
/**
 * Default expression.
 */
default: string | null, 
/**
 * Position within the primary key, starting at 1.
 */
primaryKeyPosition: number | null, 
/**
 * What the user wrote about it in the database, never empty.
 */
comment: string | null, 
/**
 * The values its type allows, if it is an enumeration or a set.
 */
allowed: Array<string>, };

export type IndexInfo = { 
/**
 * Index name.
 */
name: string, 
/**
 * Indexed columns or expressions, in order.
 */
columns: Array<string>, 
/**
 * Whether it enforces uniqueness.
 */
unique: boolean, 
/**
 * Whether it backs the primary key.
 */
primary: boolean, 
/**
 * Whether it only covers the rows matching a condition.
 */
partial: boolean, };

export type ForeignKey = { 
/**
 * Constraint name, if the database names it.
 */
name: string | null, 
/**
 * Referencing columns.
 */
columns: Array<string>, 
/**
 * Referenced table.
 */
referencedTable: TableRef, 
/**
 * Referenced columns, matching `columns` by position.
 */
referencedColumns: Array<string>, };

export type ReferencingKey = { 
/**
 * Constraint name, if the database names it.
 */
name: string | null, 
/**
 * Referencing table.
 */
table: TableRef, 
/**
 * Referencing columns.
 */
columns: Array<string>, 
/**
 * Referenced columns, matching `columns` by position.
 */
referencedColumns: Array<string>, };

export type TableStructure = { 
/**
 * What the user wrote about the table in the database, never empty.
 */
comment: string | null, 
/**
 * Columns in table order.
 */
columns: Array<ColumnInfo>, 
/**
 * Indexes.
 */
indexes: Array<IndexInfo>, 
/**
 * Outgoing foreign keys.
 */
foreignKeys: Array<ForeignKey>, };

export type DiagramColumn = { 
/**
 * Column name.
 */
name: string, 
/**
 * Declared type.
 */
typeName: string, 
/**
 * Whether it accepts `NULL`.
 */
nullable: boolean, 
/**
 * Whether it is part of the primary key.
 */
primaryKey: boolean, };

export type DiagramTable = { 
/**
 * The table or view.
 */
table: TableRef, 
/**
 * Whether it is a table or a view.
 */
kind: TableKind, 
/**
 * Columns in table order.
 */
columns: Array<DiagramColumn>, };

export type DiagramRelation = { 
/**
 * Constraint name, if the database names it.
 */
name: string | null, 
/**
 * Referencing table.
 */
table: TableRef, 
/**
 * Referencing columns.
 */
columns: Array<string>, 
/**
 * Referenced table.
 */
referencedTable: TableRef, 
/**
 * Referenced columns, matching `columns` by position.
 */
referencedColumns: Array<string>, };

export type SchemaDiagram = { 
/**
 * The schema read, which a request without one resolves to.
 */
schema: string, 
/**
 * Tables and views, by name.
 */
tables: Array<DiagramTable>, 
/**
 * Foreign keys whose two tables are both in [`Self::tables`].
 */
relations: Array<DiagramRelation>, 
/**
 * Whether a limit left tables, columns or relations out.
 */
truncated: boolean, };

export type NodePosition = { 
/**
 * Table name, within the schema of the diagram.
 */
table: string, 
/**
 * Horizontal position of its top left corner.
 */
x: number, 
/**
 * Vertical position of its top left corner.
 */
y: number, };

export type Condition = { "operator": "equals", "operand": Value } | { "operator": "notEquals", "operand": Value } | { "operator": "lessThan", "operand": Value } | { "operator": "lessOrEqual", "operand": Value } | { "operator": "greaterThan", "operand": Value } | { "operator": "greaterOrEqual", "operand": Value } | { "operator": "contains", "operand": string } | { "operator": "startsWith", "operand": string } | { "operator": "endsWith", "operand": string } | { "operator": "in", "operand": Array<Value> } | { "operator": "isNull" } | { "operator": "isNotNull" };

export type Filter = { 
/**
 * Column name.
 */
column: string, 
/**
 * What it must satisfy.
 */
condition: Condition, };

export type Sort = { 
/**
 * Column name.
 */
column: string, 
/**
 * Largest first.
 */
descending: boolean, };

export type MatchMode = "all" | "any";

export type TableQuery = { 
/**
 * Table or view.
 */
table: TableRef, 
/**
 * Conditions on the rows.
 */
filters: Array<Filter>, 
/**
 * Whether all filters or any of them must hold.
 */
mode: MatchMode, 
/**
 * Ordering, most significant first.
 */
sort: Array<Sort>, };

export type Field = { 
/**
 * Column name.
 */
column: string, 
/**
 * Its value.
 */
value: Value, };

export type RowChange = { "type": "insert", 
/**
 * Columns to set.
 */
values: Array<Field>, } | { "type": "update", 
/**
 * Primary key or unique index of the row, as it was loaded.
 */
key: Array<Field>, 
/**
 * Loaded values of at least every column in `values`.
 */
original: Array<Field>, 
/**
 * New values.
 */
values: Array<Field>, } | { "type": "delete", 
/**
 * Primary key or unique index of the row.
 */
key: Array<Field>, 
/**
 * Loaded values of every column outside the key.
 */
original: Array<Field>, };

export type ChangeSet = { 
/**
 * Table being edited.
 */
table: TableRef, 
/**
 * Edits in the order to apply them.
 */
changes: Array<RowChange>, };

export type PlannedStatement = { 
/**
 * SQL with placeholders. This is what runs, with `params`.
 */
sql: string, 
/**
 * Values of the placeholders, in order.
 */
params: Array<Value>, 
/**
 * The statement with its values written in, only to show the user.
 */
preview: string, 
/**
 * Whether it must affect exactly one row.
 */
targetsOneRow: boolean, };

export type DescriptionChange = { 
/**
 * The table or view.
 */
table: TableRef, 
/**
 * The column, or `None` for the table itself.
 */
column: string | null, 
/**
 * The new text. `None` or a blank one removes the description.
 */
description: string | null, };

export type ExportFormat = "csv" | "json";

export type ExportSource = { "kind": "query", 
/**
 * A single statement.
 */
sql: string, } | { "kind": "table", 
/**
 * What to read.
 */
query: TableQuery, };

export type CsvImport = { 
/**
 * Table receiving the rows.
 */
table: TableRef, 
/**
 * For each field of the file, in order, its column or `None` to skip it.
 */
columns: Array<string | null>, 
/**
 * Whether the first record holds names and is not imported.
 */
header: boolean, };

export type MetadataColumn = { 
/**
 * Column name.
 */
name: string, 
/**
 * Declared type.
 */
typeName: string, };

export type MetadataTable = { 
/**
 * The table or view.
 */
table: TableRef, 
/**
 * Whether it is a table or a view.
 */
kind: TableKind, 
/**
 * Whether it can be named without its schema.
 */
unqualified: boolean, 
/**
 * Columns in table order. Empty for a view that no longer resolves.
 */
columns: Array<MetadataColumn>, };

export type MetadataFunction = { 
/**
 * Schema that owns it.
 */
schema: string, 
/**
 * Function name, unquoted.
 */
name: string, 
/**
 * Whether it can be called without its schema.
 */
unqualified: boolean, };

export type Metadata = { 
/**
 * Schema names, including empty ones.
 */
schemas: Array<string>, 
/**
 * Tables and views, ordered by schema and name.
 */
tables: Array<MetadataTable>, 
/**
 * Stored functions, ordered by schema and name. Built-in ones are left to
 * the editor, and SQLite stores none.
 */
functions: Array<MetadataFunction>, 
/**
 * Whether the catalog was too large and some names are missing.
 */
truncated: boolean, };

export type Destructive = "delete" | "drop" | "truncate" | "update" | "updateAll" | "alterDrop" | "replace" | "script" | "server";

export type DestructiveStatement = { 
/**
 * Position in the script, from 0.
 */
index: number, 
/**
 * The statement as it was written.
 */
sql: string, 
/**
 * What it would destroy.
 */
reason: Destructive, };

export type TransactionState = "idle" | "active" | "failed";

export type ResultEvent = { "type": "columns", columns: Array<Column>, } | { "type": "rows", rows: Array<Array<Value>>, } | { "type": "done", hasMore: boolean, rowsAffected: number | null, 
/**
 * From the call to the last row, in milliseconds.
 */
durationMs: number, };

export type ScriptEvent = { "type": "started", statements: Array<string>, } | { "type": "finished", index: number, rowsAffected: number | null, durationMs: number, } | { "type": "failed", index: number, error: Error, } | { "type": "result", index: number, columns: Array<Column>, hasMore: boolean, } | { "type": "rows", rows: Array<Array<Value>>, } | { "type": "done" };

export type KeyKind = "string" | "list" | "set" | "sortedSet" | "hash" | "stream" | "other";

export type KeyEntry = { 
/**
 * [`Value::Text`], or [`Value::Bytes`] for a name that is not UTF-8.
 */
name: Value, 
/**
 * Its data type.
 */
kind: KeyKind, };

export type KeyPage = { 
/**
 * Keys in no particular order. A page can be empty before the last one,
 * and a key can appear again on a later page if the database changes.
 */
keys: Array<KeyEntry>, 
/**
 * Pass it to get the next page. `None` when there are no more keys. It is
 * text so the interface keeps all its digits.
 */
cursor: string | null, };

export type HashEntry = { 
/**
 * Field name.
 */
field: Value, 
/**
 * Its value.
 */
value: Value, };

export type ScoredMember = { 
/**
 * The member.
 */
member: Value, 
/**
 * Its score, a [`Value::Float`].
 */
score: Value, };

export type StreamEntry = { 
/**
 * ID given by the server, such as `1700000000000-0`.
 */
id: string, 
/**
 * Its fields, in order.
 */
fields: Array<HashEntry>, };

export type Content = { "type": "string", 
/**
 * This piece.
 */
value: Value, } | { "type": "hash", 
/**
 * This page.
 */
entries: Array<HashEntry>, } | { "type": "list", 
/**
 * This page.
 */
items: Array<Value>, } | { "type": "set", 
/**
 * This page.
 */
members: Array<Value>, } | { "type": "sortedSet", 
/**
 * This page.
 */
members: Array<ScoredMember>, } | { "type": "stream", 
/**
 * This page.
 */
entries: Array<StreamEntry>, };

export type ValuePage = { 
/**
 * The data of this page.
 */
content: Content, 
/**
 * Length of the whole value: bytes of a string, otherwise elements.
 */
length: number, 
/**
 * Pass it to get the next page. `None` on the last one. As with `SCAN`,
 * hashes and sets may repeat elements or return empty pages.
 */
cursor: string | null, };

export type NewValue = { "type": "string", 
/**
 * Its content.
 */
value: Value, } | { "type": "hash", 
/**
 * Field name.
 */
field: Value, 
/**
 * Its value.
 */
value: Value, } | { "type": "list", 
/**
 * The element.
 */
value: Value, } | { "type": "set", 
/**
 * The member.
 */
member: Value, } | { "type": "sortedSet", 
/**
 * The member.
 */
member: Value, 
/**
 * Its score, a [`Value::Float`].
 */
score: Value, } | { "type": "stream", 
/**
 * Fields of the entry, at least one.
 */
fields: Array<HashEntry>, };

export type ValueEdit = { "type": "setString", 
/**
 * The whole string as loaded.
 */
expected: Value | null, 
/**
 * The new string.
 */
value: Value, } | { "type": "setField", 
/**
 * Field name.
 */
field: Value, 
/**
 * Its value as loaded.
 */
expected: Value | null, 
/**
 * The new value.
 */
value: Value, } | { "type": "removeField", 
/**
 * Field name.
 */
field: Value, 
/**
 * Its value as loaded.
 */
expected: Value, } | { "type": "pushItem", 
/**
 * The element.
 */
value: Value, 
/**
 * At the start instead of the end.
 */
front: boolean, } | { "type": "setItem", 
/**
 * Position, starting at 0.
 */
index: number, 
/**
 * The element as loaded.
 */
expected: Value, 
/**
 * The new element.
 */
value: Value, } | { "type": "removeItem", 
/**
 * Position, starting at 0.
 */
index: number, 
/**
 * The element as loaded.
 */
expected: Value, } | { "type": "addMember", 
/**
 * The member.
 */
member: Value, } | { "type": "removeMember", 
/**
 * The member.
 */
member: Value, } | { "type": "setScore", 
/**
 * The member.
 */
member: Value, 
/**
 * Its score as loaded.
 */
expected: Value | null, 
/**
 * The new score, a [`Value::Float`].
 */
score: Value, } | { "type": "removeScored", 
/**
 * The member.
 */
member: Value, } | { "type": "addEntry", 
/**
 * At least one.
 */
fields: Array<HashEntry>, } | { "type": "removeEntry", 
/**
 * Its ID.
 */
id: string, };

export type Ttl = { "type": "persistent" } | { "type": "expiresIn", "milliseconds": number };

export type Reply = { "type": "value", "value": Value } | { "type": "status", "value": string } | { "type": "list", "value": Array<Reply> } | { "type": "map", "value": Array<[Reply, Reply]> } | { "type": "error", "value": string };

export type CommandReply = { 
/**
 * The reply.
 */
reply: Reply, 
/**
 * Whether elements were left out for being too many.
 */
truncated: boolean, };

export type Detection = { "status": "notFound" } | { "status": "notRunning" } | { "status": "ready", 
/**
 * Version of the engine.
 */
version: string, };

export type Engine = "postgres" | "mysql" | "redis";

export type ImageStatus = { name: string, present: boolean, };

export type PasswordInput = { "action": "generate" } | { "action": "own", "value": string };

export type CreationStage = "pulling" | "starting" | "waiting";

export type ContainerStatus = "running" | "stopped" | "missing" | "unknown";

export type DockerEntry = { connection: ConnectionId, 
/**
 * Of its connection, or of its container once that was deleted.
 */
name: string, 
/**
 * Unknown if neither the connection nor the container is left.
 */
engine: Engine | null, container: string, status: ContainerStatus, };

export type FileEntry = { connection: ConnectionId, 
/**
 * Of its connection, or of the file once that was deleted.
 */
name: string, path: string, missing: boolean, };

export type LocalDatabases = { docker: Array<DockerEntry>, files: Array<FileEntry>, 
/**
 * Why the containers could not be asked about.
 */
dockerError: Error | null, };

export type RemovalKind = "connection" | "container" | "volume" | "image" | "file";

export type RemovalItem = { kind: RemovalKind, name: string, };

export type RemovalPlan = { items: Array<RemovalItem>, 
/**
 * The connections that have it open. The user has to close them before it
 * can be removed.
 */
open: Array<ConnectionId>, 
/**
 * Names of other connections to the file, which stay without it.
 */
orphaned: Array<string>, };

export type RemovalReport = { removed: Array<RemovalItem>, remaining: Array<RemovalItem>, 
/**
 * What stopped it, if it did not finish.
 */
error: Error | null, };

export type UpdateStatus = { 
/**
 * Version that is running.
 */
current: string, 
/**
 * Newer version, or `None` if there is none.
 */
available: string | null, 
/**
 * Release notes of the newer version.
 */
notes: string | null, };

export type DownloadProgress = { 
/**
 * Bytes received so far.
 */
downloaded: number, 
/**
 * Size of the update, if the server says.
 */
total: number | null, };

export type AiProvider = "openai" | "anthropic" | "gemini" | "groq";

export type AiModel = { 
/**
 * How the provider identifies it.
 */
id: string, 
/**
 * Name to show.
 */
name: string, 
/**
 * Whether it is a good choice to start with.
 */
recommended: boolean, };

export type AiChoice = { 
/**
 * Its provider.
 */
provider: AiProvider, 
/**
 * How the provider identifies it.
 */
model: string, };

export type AiSettings = { 
/**
 * Providers with a saved key.
 */
configured: Array<AiProvider>, 
/**
 * The model in use.
 */
choice: AiChoice | null, };

export type Usage = { 
/**
 * Tokens the model read, also the ones from the cache.
 */
input: number, 
/**
 * How many of `input` came from the cache of the provider. `None` if it
 * does not tell.
 */
cached: number | null, 
/**
 * Tokens the model wrote, also when reasoning.
 */
output: number, 
/**
 * Whether these are all of them. A request that was cut can have spent
 * tokens that were never reported.
 */
complete: boolean, };

export type ViewColumn = { 
/**
 * Its name in the result.
 */
name: string, 
/**
 * What to show instead of the name.
 */
header: string | null, };

export type ChartKind = "bar" | "groupedBar" | "stackedBar" | "line" | "area" | "rangeArea" | "pie" | "donut" | "scatter" | "heatmap" | "calendar" | "histogram" | "boxPlot" | "waterfall" | "radar" | "pyramid" | "candlestick";

export type ChartTheme = "dbee" | "economist" | "nyt" | "bbc" | "nature" | "mckinsey" | "datawrapper" | "powerbi" | "powerbiLight" | "apple" | "material" | "swiss" | "deStijl" | "pop" | "cartoon";

export type ResultView = { "type": "table", 
/**
 * What the table is about.
 */
title: string | null, 
/**
 * The columns to show.
 */
columns: Array<ViewColumn>, } | { "type": "chart", 
/**
 * What the chart is about.
 */
title: string | null, 
/**
 * Its type.
 */
kind: ChartKind, 
/**
 * The categories, moments or names of the slices. The numbers in a
 * histogram.
 */
x: ViewColumn, 
/**
 * The columns with the numbers, one series each. Low and high in a range
 * area; open, high, low and close in a candlestick.
 */
series: Array<ViewColumn>, 
/**
 * Splits the only series into one for each value of this column.
 */
split: ViewColumn | null, 
/**
 * Its look, or `None` for the one of dbee.
 */
theme: ChartTheme | null, };

export type ChangeState = "pending" | "started" | "applied" | "rejected" | "failed";

export type ChangeWarning = "allRows" | "structure";

export type Proposal = { 
/**
 * The statement, whose named parameters the user fills.
 */
sql: string, 
/**
 * The names of its parameters, in order.
 */
parameters: Array<string>, 
/**
 * What it would destroy, if anything.
 */
destroys: Destructive | null, 
/**
 * Why it needs more care, if it does.
 */
warning: ChangeWarning | null, 
/**
 * Whether the rows it affects can be known before keeping them.
 */
counted: boolean, };

export type Change = { 
/**
 * Its position among the changes of the answer.
 */
number: number, 
/**
 * The statement and what to warn about.
 */
proposal: Proposal, 
/**
 * Where it stands.
 */
state: ChangeState, 
/**
 * Rows it affected once applied, if the database tells.
 */
rows: number | null, };

export type Approval = { 
/**
 * The answer that proposed it.
 */
answer: number, 
/**
 * Its position among the changes of the answer.
 */
number: number, 
/**
 * The statement that the user saw.
 */
sql: string, 
/**
 * The value of each named parameter.
 */
parameters: { [key in string]: string }, };

export type Applied = { 
/**
 * Where the change stands now.
 */
state: ChangeState, 
/**
 * Rows it affected, if the database tells.
 */
rows: number | null, 
/**
 * Why it was not applied, or why that is not known.
 */
error: Error | null, };

export type AnswerPart = { "type": "text", 
/**
 * The text.
 */
text: string, } | { "type": "query", 
/**
 * The statement, redacted if it carried credentials.
 */
sql: string, 
/**
 * Whether the database accepted it.
 */
worked: boolean, 
/**
 * How its rows are shown, or `None` for a plain table.
 */
view: ResultView | null, 
/**
 * Whether the model received its rows, which are not saved.
 */
sent: boolean, } | { "type": "change", 
/**
 * The change and where it stands.
 */
change: Change, };

export type AnswerEnd = "finished" | "length" | "refused" | "steps" | "cancelled" | "failed";

export type MessageContent = { "role": "user", 
/**
 * The message.
 */
text: string, } | { "role": "assistant", 
/**
 * The answer.
 */
parts: Array<AnswerPart>, 
/**
 * How it ended. `None` while it is written, or if dbee closed then.
 */
end: AnswerEnd | null, };

export type Message = { 
/**
 * Identifier, increasing with time.
 */
id: number, 
/**
 * Who wrote it, and what.
 */
content: MessageContent, 
/**
 * When it was written, in milliseconds since the Unix epoch.
 */
createdAt: number, 
/**
 * Whether it was written in analysis mode, so that it can repeat values
 * of the database.
 */
analysis: boolean, 
/**
 * The tokens of an answer. `None` if it asked for nothing, or was written
 * before dbee counted them.
 */
usage: Usage | null, };

export type Conversation = { 
/**
 * Identifier.
 */
id: number, 
/**
 * The connection it is about.
 */
connection: ConnectionId, 
/**
 * Its name: the start of the first message until the user changes it.
 */
title: string, 
/**
 * The model that answered last.
 */
choice: AiChoice, 
/**
 * When it started, in milliseconds since the Unix epoch.
 */
createdAt: number, 
/**
 * When its last message was written, in milliseconds since the Unix epoch.
 */
updatedAt: number, 
/**
 * The tokens of all its answers, also of the ones that were replaced.
 */
usage: Usage, };

export type ChatEnd = "finished" | "length" | "refused" | "steps";

export type SharedRows = { 
/**
 * Names of the columns.
 */
columns: Array<string>, 
/**
 * Their values as text, or `None` for `NULL`.
 */
rows: Array<Array<string | null>>, 
/**
 * Whether the result has more rows or columns than these.
 */
partial: boolean, };

export type RowsDecision = "refuse" | "once" | "conversation";

export type AiEvent = { "type": "started", conversation: Conversation, answer: number, } | { "type": "text", text: string, } | { "type": "schema", tables: Array<TableRef>, } | { "type": "waiting", seconds: number, } | { "type": "query", query: number, sql: string, } | { "type": "result", query: number, result: ResultEvent, } | { "type": "review", query: number, rows: SharedRows, } | { "type": "reviewed", query: number, sent: boolean, } | { "type": "view", query: number, view: ResultView, } | { "type": "change", change: Change, } | { "type": "failed", query: number, error: Error, } | { "type": "usage", usage: Usage, total: Usage, } | { "type": "done", end: ChatEnd, };
