// The only place that calls `invoke`. Commands reject with `Error`.

import { Channel, invoke } from "@tauri-apps/api/core";

import type {
  ChangeSet,
  Connection,
  ConnectionDraft,
  ConnectionId,
  CsvImport,
  ExportFormat,
  ExportSource,
  HistoryEntry,
  Metadata,
  PageRequest,
  PlannedStatement,
  ResultEvent,
  SavedSecrets,
  SecretInput,
  TableQuery,
  TableRef,
  TableStructure,
  TableSummary,
  TransactionState,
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

/** Saves a `postgres://` or `redis://` URL as a new connection. */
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

/** A running call, which `cancelOperation` stops by its `operation`. */
type Call = { operation: string; session: string };

/** Opens a PostgreSQL or SQLite session under an ID chosen by the caller, one per tab. */
export const openSession = (args: Call & { id: ConnectionId; approvedFingerprint: string | null }) =>
  invoke<void>("open_session", args);

export const closeSession = (session: string) => invoke<void>("close_session", { session });

// Resolves once the last event arrived, which may be after the command returns.
const stream = async (
  command: string,
  args: Record<string, unknown>,
  onEvent: (event: ResultEvent) => void,
) => {
  const channel = new Channel<ResultEvent>();
  const done = new Promise<void>((resolve) => {
    channel.onmessage = (event) => {
      onEvent(event);
      if (event.type === "done") resolve();
    };
  });
  await invoke<void>(command, { ...args, onResult: channel });
  await done;
};

/** Rejects with `unconfirmed` until a destructive statement is sent as `confirmed`. */
export const execute = (
  args: Call & { sql: string; page: PageRequest; confirmed: boolean },
  onEvent: (event: ResultEvent) => void,
) => stream("execute", args, onEvent);

export const queryTable = (
  args: Call & { query: TableQuery; page: PageRequest },
  onEvent: (event: ResultEvent) => void,
) => stream("query_table", args, onEvent);

export const exportRows = (
  args: Call & { source: ExportSource; format: ExportFormat; path: string },
) => invoke<number>("export_rows", args);

export const importCsv = (args: Call & { import: CsvImport; path: string }) =>
  invoke<number>("import_csv", args);

export const csvSample = (path: string, limit: number) =>
  invoke<(string | null)[][]>("csv_sample", { path, limit });

export const planChanges = (args: Call & { changes: ChangeSet }) =>
  invoke<PlannedStatement[]>("plan_changes", args);

export const applyChanges = (args: Call & { changes: ChangeSet }) =>
  invoke<number>("apply_changes", args);

export const listDatabases = (args: Call) => invoke<string[]>("list_databases", args);

export const listSchemas = (args: Call) => invoke<string[]>("list_schemas", args);

export const listTables = (args: Call) => invoke<TableSummary[]>("list_tables", args);

export const describeTable = (args: Call & { table: TableRef }) =>
  invoke<TableStructure>("describe_table", args);

/** Names to autocomplete, cached by the session unless `refresh`. */
export const metadata = (args: Call & { refresh: boolean }) => invoke<Metadata>("metadata", args);

export const transactionState = (args: Call) =>
  invoke<TransactionState>("transaction_state", args);

export const beginTransaction = (args: Call) => invoke<void>("begin_transaction", args);

export const commitTransaction = (args: Call) => invoke<void>("commit_transaction", args);

export const rollbackTransaction = (args: Call) => invoke<void>("rollback_transaction", args);
