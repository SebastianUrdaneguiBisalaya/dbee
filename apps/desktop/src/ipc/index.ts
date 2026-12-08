// The only place that calls `invoke`. Commands reject with `Error`.

import { invoke } from "@tauri-apps/api/core";

import type {
  Connection,
  ConnectionDraft,
  ConnectionId,
  HistoryEntry,
  PageRequest,
  SavedSecrets,
  SecretInput,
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
