// The only place that calls `invoke`. Commands reject with `Error`.

import { Channel, invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { open, save } from "@tauri-apps/plugin-dialog";

import type {
  RowsDecision,
  Applied,
  Approval,
  AiChoice,
  AiEvent,
  AiModel,
  AiProvider,
  AiSettings,
  ChangeSet,
  ChartTheme,
  CommandReply,
  Connection,
  ConnectionDraft,
  ConnectionId,
  Conversation,
  CreationStage,
  CsvImport,
  DescriptionChange,
  Detection,
  DownloadProgress,
  Engine,
  ExportFormat,
  ExportSource,
  HistoryEntry,
  ImageStatus,
  KeyPage,
  LocalDatabases,
  Message,
  Metadata,
  NodePosition,
  PageRequest,
  NewValue,
  PasswordInput,
  PlannedStatement,
  ReferencingKey,
  RemovalPlan,
  RemovalReport,
  ResultEvent,
  SavedQuery,
  SavedSecrets,
  SchemaDiagram,
  ScriptEvent,
  SecretInput,
  TableQuery,
  TableRef,
  TableStructure,
  TableSummary,
  TransactionState,
  Ttl,
  UpdateStatus,
  Value,
  ValueEdit,
  ValuePage,
} from "./bindings";

export type * from "./bindings";

export const listConnections = () => invoke<Connection[]>("list_connections");

/** Creates a connection when `id` is null. */
export const saveConnection = (args: {
  id: ConnectionId | null;
  settings: ConnectionDraft;
  password: SecretInput;
  sshSecret: SecretInput;
}) => invoke<Connection>("save_connection", args);

export const deleteConnection = (id: ConnectionId) => invoke<void>("delete_connection", { id });

/** Saves a `postgres://`, `mysql://` or `redis://` URL as a new connection. */
export const importConnection = (url: string) => invoke<Connection>("import_connection", { url });

export const savedSecrets = (id: ConnectionId) => invoke<SavedSecrets>("saved_secrets", { id });

export const testConnection = (args: {
  /** Chosen by the caller, to cancel the test. */
  operation: string;
  id: ConnectionId | null;
  settings: ConnectionDraft;
  password: SecretInput;
  sshSecret: SecretInput;
  approvedFingerprint: string | null;
}) => invoke<void>("test_connection", args);

export const cancelOperation = (operation: string) =>
  invoke<void>("cancel_operation", { operation });

export const listHistory = (id: ConnectionId, page: PageRequest) =>
  invoke<HistoryEntry[]>("list_history", { id, page });

/** Clears all the history when `id` is null. */
export const clearHistory = (id: ConnectionId | null) => invoke<void>("clear_history", { id });

export const listSavedQueries = (id: ConnectionId) =>
  invoke<SavedQuery[]>("list_saved_queries", { id });

/** Replaces the query of the same name, if the connection has one. */
export const saveQuery = (id: ConnectionId, name: string, statement: string) =>
  invoke<SavedQuery>("save_query", { id, name, statement });

export const deleteSavedQuery = (id: ConnectionId, query: number) =>
  invoke<void>("delete_saved_query", { id, query });

/** A running call, which `cancelOperation` stops by its `operation`. */
type Call = { operation: string; session: string };

/** Opens a session under an ID chosen by the caller, one per tab. */
export const openSession = (
  args: Call & {
    id: ConnectionId;
    /** Another logical database of Redis, or null for the connection's own. */
    database: number | null;
    approvedFingerprint: string | null;
  },
) => invoke<void>("open_session", args);

export const closeSession = (session: string) => invoke<void>("close_session", { session });

// Resolves once the last event arrived, which may be after the command returns.
const stream = async <Event extends { type: string } = ResultEvent>(
  command: string,
  args: Record<string, unknown>,
  onEvent: (event: Event) => void,
  parameter = "onResult",
) => {
  const channel = new Channel<Event>();
  const done = new Promise<void>((resolve) => {
    channel.onmessage = (event) => {
      onEvent(event);
      if (event.type === "done") resolve();
    };
  });
  await invoke<void>(command, { ...args, [parameter]: channel });
  await done;
};

/**
 * Rejects with `unconfirmed` until a destructive statement is sent as
 * `confirmed`, and again if it no longer affects `expectedRows`. Rejects with
 * `multipleStatements` if there are several, which `executeScript` runs.
 */
export const execute = (
  args: Call & {
    sql: string;
    /** Values of the named parameters of `sql`, such as `email` for `:email`. */
    parameters: Record<string, string>;
    page: PageRequest;
    confirmed: boolean;
    /** The number the user confirmed; null if it was not known. */
    expectedRows: number | null;
    /** Null keeps the timeout of the connection; 0 removes the limit. */
    timeoutSeconds: number | null;
  },
  onEvent: (event: ResultEvent) => void,
) => stream("execute", args, onEvent);

/**
 * Runs several statements in order until one fails, which is an event. Rejects
 * with `unconfirmedScript` until those that destroy something are sent as
 * `confirmed`; nothing has run if it rejects before `started`.
 */
export const executeScript = (
  args: Call & {
    sql: string;
    parameters: Record<string, string>;
    /** Rows to read of the last result. */
    pageSize: number;
    confirmed: boolean;
    /** For each statement. Null keeps the connection's; 0 removes the limit. */
    timeoutSeconds: number | null;
  },
  onEvent: (event: ScriptEvent) => void,
) => stream("execute_script", args, onEvent, "onEvent");

/** The named parameters of `sql`, such as `email` for `:email`, in order. */
/** The SQL variant a statement is read in. */
export type Dialect = "postgres" | "sqlite" | "mysql";

export const statementParameters = (dialect: Dialect, sql: string) =>
  invoke<string[]>("statement_parameters", { dialect, sql });

export const queryTable = (
  args: Call & { query: TableQuery; page: PageRequest },
  onEvent: (event: ResultEvent) => void,
) => stream("query_table", args, onEvent);

/** Rows of the table that match the filters of `query`. Can be slow on large tables. */
export const countTable = (args: Call & { query: TableQuery }) =>
  invoke<number>("count_table", args);

export const exportRows = (
  args: Call & { source: ExportSource; format: ExportFormat; path: string },
) => invoke<number>("export_rows", args);

/** Exports a query that the user did not write, which only runs if it just reads. */
export const exportQuery = (args: Call & { sql: string; format: ExportFormat; path: string }) =>
  invoke<number>("export_query", args);

export const importCsv = (args: Call & { import: CsvImport; path: string }) =>
  invoke<number>("import_csv", args);

export const csvSample = (path: string, limit: number) =>
  invoke<(string | null)[][]>("csv_sample", { path, limit });

export const planChanges = (args: Call & { changes: ChangeSet }) =>
  invoke<PlannedStatement[]>("plan_changes", args);

export const applyChanges = (args: Call & { changes: ChangeSet }) =>
  invoke<number>("apply_changes", args);

/** The SQL that saves a description, to review it. Null if dbee keeps it itself, as in SQLite. */
export const planDescription = (args: Call & { change: DescriptionChange }) =>
  invoke<string | null>("plan_description", args);

/** `approved` is the SQL that was reviewed: no other one runs. */
export const saveDescription = (
  args: Call & { change: DescriptionChange; approved: string | null },
) => invoke<void>("save_description", args);

export const listDatabases = (args: Call) => invoke<string[]>("list_databases", args);

/** `system` adds PostgreSQL's own schemas. */
/** The schema unqualified names resolve to; null in SQLite, which has none. */
export const currentSchema = (args: Call) => invoke<string | null>("current_schema", args);

/** Makes unqualified names of the session resolve to `schema`. PostgreSQL only. */
export const setSchema = (args: Call & { schema: string }) => invoke<void>("set_schema", args);

export const listSchemas = (args: Call & { system: boolean }) =>
  invoke<string[]>("list_schemas", args);

/** `system` adds PostgreSQL's own schemas. */
export const listTables = (args: Call & { system: boolean }) =>
  invoke<TableSummary[]>("list_tables", args);

export const describeTable = (args: Call & { table: TableRef }) =>
  invoke<TableStructure>("describe_table", args);

/** Foreign keys that point at the table. */
export const referencingKeys = (args: Call & { table: TableRef }) =>
  invoke<ReferencingKey[]>("referencing_keys", args);

/** Tables and relations of a schema; null asks for the default one. */
export const diagram = (args: Call & { schema: string | null }) =>
  invoke<SchemaDiagram>("diagram", args);

/** Where the user left the tables of a diagram. */
export const diagramPositions = (id: ConnectionId, schema: string) =>
  invoke<NodePosition[]>("diagram_positions", { id, schema });

/** Replaces them; an empty list forgets the layout. */
export const saveDiagramPositions = (id: ConnectionId, schema: string, positions: NodePosition[]) =>
  invoke<void>("save_diagram_positions", { id, schema, positions });

/** Asks where to save an image. `name` has only plain letters, digits and hyphens. False if dismissed. */
export const saveImage = (name: string, format: "svg" | "png", bytes: Uint8Array) =>
  invoke<boolean>("save_image", bytes, { headers: { "x-format": format, "x-name": name } });

/** Columns that identify a row, or null if rows can only be inserted. */
export const rowKey = (args: Call & { table: TableRef }) =>
  invoke<string[] | null>("row_key", args);

/** Names to autocomplete, cached by the session unless `refresh`. */
export const metadata = (args: Call & { refresh: boolean }) => invoke<Metadata>("metadata", args);

export const transactionState = (args: Call) => invoke<TransactionState>("transaction_state", args);

export const beginTransaction = (args: Call) => invoke<void>("begin_transaction", args);

export const commitTransaction = (args: Call) => invoke<void>("commit_transaction", args);

export const rollbackTransaction = (args: Call) => invoke<void>("rollback_transaction", args);

export const scanKeys = (
  args: Call & { pattern: string | null; cursor: string | null; limit: number },
) => invoke<KeyPage>("scan_keys", args);

/** Null if the key does not exist. */
export const readValue = (args: Call & { key: Value; cursor: string | null; limit: number }) =>
  invoke<ValuePage | null>("read_value", args);

export const editValue = (args: Call & { key: Value; edit: ValueEdit }) =>
  invoke<void>("edit_value", args);

/** Rejects with `rowMismatch` if the key already exists. */
export const createKey = (args: Call & { key: Value; value: NewValue }) =>
  invoke<void>("create_key", args);

/** Rejects with `rowMismatch` if the key does not exist. */
export const deleteKey = (args: Call & { key: Value }) => invoke<void>("delete_key", args);

/** Null if the server does not say. */
export const countDatabases = (args: Call) => invoke<number | null>("count_databases", args);

/** Null if the key does not exist. */
export const keyTtl = (args: Call & { key: Value }) => invoke<Ttl | null>("key_ttl", args);

/** A null `seconds` makes the key never expire. */
export const setTtl = (args: Call & { key: Value; seconds: number | null }) =>
  invoke<void>("set_ttl", args);

/** Rejects with `unconfirmed` until a destructive command is sent as `confirmed`. */
export const runCommand = (args: Call & { line: string; confirmed: boolean }) =>
  invoke<CommandReply>("run_command", args);

/** Theme of the native window; null follows the system. */
export const setWindowTheme = (theme: "light" | "dark" | null) =>
  getCurrentWindow().setTheme(theme);

/**
 * Calls `ask` instead of closing the window while `blocked`. `close` closes it
 * anyway. Returns how to stop listening.
 */
export const guardWindowClose = (blocked: () => boolean, ask: (close: () => void) => void) =>
  getCurrentWindow().onCloseRequested((event) => {
    if (!blocked()) return;
    event.preventDefault();
    ask(() => void getCurrentWindow().destroy());
  });

/** Bytes of a file the user picks, up to 5 MB. Null if dismissed. */
export const pickCellFile = () => invoke<number[] | null>("pick_cell_file");

/** Native file picker. Null if dismissed. */
export const pickFile = (title: string, extensions?: string[]) =>
  open({
    title,
    multiple: false,
    directory: false,
    ...(extensions && { filters: [{ name: extensions.join(", "), extensions }] }),
  });

/** Native dialog to name a new file. Null if dismissed. */
export const saveFile = (defaultPath: string, extension: string) =>
  save({ defaultPath, filters: [{ name: extension, extensions: [extension] }] });

export const checkUpdate = (operation: string) =>
  invoke<UpdateStatus>("check_update", { operation });

/** Restarts the app when it succeeds. */
export const installUpdate = (
  operation: string,
  onProgress: (progress: DownloadProgress) => void,
) => {
  const channel = new Channel<DownloadProgress>();
  channel.onmessage = onProgress;
  return invoke<void>("install_update", { operation, onProgress: channel });
};

export const detectDocker = (operation: string) =>
  invoke<Detection>("detect_docker", { operation });

/** Asks for the Docker CLI with a native dialog and saves it. Null if dismissed. */
export const pickDockerPath = (operation: string) =>
  invoke<Detection | null>("pick_docker_path", { operation });

/** Forgets the saved path, so Docker is searched for again. */
export const clearDockerPath = () => invoke<void>("clear_docker_path");

export const dockerImage = (operation: string, engine: Engine) =>
  invoke<ImageStatus>("docker_image", { operation, engine });

export type NewDatabase = {
  engine: Engine;
  name: string;
  password: PasswordInput;
  keepData: boolean;
};

/** `pull` is the user's confirmation to download a missing image. */
export const createDockerDatabase = (
  args: NewDatabase & { operation: string; pull: boolean },
  onStage: (stage: CreationStage) => void,
) => {
  const channel = new Channel<CreationStage>();
  channel.onmessage = onStage;
  return invoke<Connection>("create_docker_database", { ...args, onStage: channel });
};

/** Asks where to save a new database and creates it. Null if dismissed. */
export const createSqliteDatabase = (name: string) =>
  invoke<Connection | null>("create_sqlite_database", { name });

/** The databases dbee created, in Docker and as files. */
export const listLocalDatabases = (operation: string) =>
  invoke<LocalDatabases>("list_local_databases", { operation });

export const startDockerDatabase = (operation: string, container: string) =>
  invoke<void>("start_docker_database", { operation, container });

export const stopDockerDatabase = (operation: string, container: string) =>
  invoke<void>("stop_docker_database", { operation, container });

/** What removing a database would delete. */
export const planDatabaseRemoval = (operation: string, id: ConnectionId) =>
  invoke<RemovalPlan>("plan_database_removal", { operation, id });

/** Resolves with what was left if a step fails. */
export const removeLocalDatabase = (operation: string, id: ConnectionId, confirmed: boolean) =>
  invoke<RemovalReport>("remove_local_database", { operation, id, confirmed });

export const aiSettings = () => invoke<AiSettings>("ai_settings");

/** Saves the key only if the provider accepts it, and returns its models. */
export const saveAiKey = (args: { operation: string; provider: AiProvider; key: string }) =>
  invoke<AiModel[]>("save_ai_key", args);

export const deleteAiKey = (provider: AiProvider) => invoke<void>("delete_ai_key", { provider });

/** The models the saved key can use, which also tests it. */
export const listAiModels = (args: { operation: string; provider: AiProvider }) =>
  invoke<AiModel[]>("list_ai_models", args);

export const chooseAiModel = (choice: AiChoice) => invoke<void>("choose_ai_model", { choice });

/**
 * Answers `text` about the database of the session, and saves both. Starts a
 * conversation when it is null, and answers the last message again when `text` is.
 */
export const askAi = (
  args: Call & { conversation: number | null; text: string | null },
  onEvent: (event: AiEvent) => void,
) => stream("ask_ai", args, onEvent, "onEvent");

/** Runs a query the user did not write, which is refused unless it only reads. */
export const readQuery = (
  args: Call & { sql: string; page: PageRequest; timeoutSeconds: number | null },
  onResult: (event: ResultEvent) => void,
) => stream("read_query", args, onResult);

/** The conversations of every connection whose title has `search`, the latest used first. */
export const listConversations = (
  connection: ConnectionId | null,
  search: string,
  page: PageRequest,
) => invoke<Conversation[]>("list_conversations", { connection, search, page });

/** The messages of a conversation, newest first. */
export const listMessages = (conversation: number, page: PageRequest) =>
  invoke<Message[]>("list_messages", { conversation, page });

export const renameConversation = (conversation: number, title: string) =>
  invoke<void>("rename_conversation", { conversation, title });

/** Changes the look of a chart, which is the part `part` of an answer. */
export const setChartTheme = (answer: number, part: number, theme: ChartTheme) =>
  invoke<void>("set_chart_theme", { answer, part, theme });

/** Lets the models of `provider` ask for rows, or none with null, which also stops them. */
export const setAnalysis = (connection: ConnectionId, provider: AiProvider | null) =>
  invoke<void>("set_analysis", { connection, provider });

/** Decides about the rows that the answer of `operation` waits to send. */
export const decideRows = (args: { operation: string; query: number; decision: RowsDecision }) =>
  invoke<void>("decide_rows", args);

/** Asks how many rows a change would affect: it runs and is undone. Null if that is not known. */
export const countChange = (args: Call & { approval: Approval }) =>
  invoke<number | null>("count_change", args);

/** Applies a change that the user approved, if it still affects `expectedRows`. */
export const applyChange = (args: Call & { approval: Approval; expectedRows: number | null }) =>
  invoke<Applied>("apply_change", args);

export const rejectChange = (session: string, approval: Approval) =>
  invoke<void>("reject_change", { session, approval });

export const deleteConversation = (conversation: number) =>
  invoke<void>("delete_conversation", { conversation });

/** Deletes the conversations of every connection. */
export const clearConversations = () => invoke<void>("clear_conversations", { connection: null });
