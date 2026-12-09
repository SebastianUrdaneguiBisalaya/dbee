import { create } from "zustand";

import {
  cancelOperation,
  metadata as readMetadata,
  type ConnectionId,
  type Metadata,
} from "../ipc";

/**
 * The names the editor completes, read once per connection and shared by its
 * tabs: each tab holding its own copy cost memory for every tab opened.
 */
type Entry = { metadata: Metadata | null; operation: string | null };

type State = {
  entries: Partial<Record<ConnectionId, Entry>>;
  /** The editor version each tab last read the names at, so a tab shown again reads nothing. */
  seen: Partial<Record<string, number>>;
};

export const useMetadata = create<State>()(() => ({ entries: {}, seen: {} }));

const setEntry = (connection: ConnectionId, entry: Entry | undefined) =>
  useMetadata.setState(({ entries }) => ({ entries: { ...entries, [connection]: entry } }));

/**
 * Reads the names of a connection through the session of a tab, unless they
 * are read already. `version` grows when a statement of the tab may have
 * changed them; a version the tab has not read at reads them again.
 */
export const loadMetadata = async (
  connection: ConnectionId,
  tab: string,
  session: string,
  version: number,
) => {
  const { entries, seen } = useMetadata.getState();
  const entry = entries[connection];
  const refresh = version > (seen[tab] ?? 0);
  if (!refresh && entry && (entry.metadata || entry.operation)) return;
  // A newer read replaces one still running.
  if (entry?.operation) void cancelOperation(entry.operation);
  const operation = crypto.randomUUID();
  setEntry(connection, { metadata: entry?.metadata ?? null, operation });
  useMetadata.setState((state) => ({ seen: { ...state.seen, [tab]: version } }));
  try {
    const metadata = await readMetadata({ operation, session, refresh });
    if (useMetadata.getState().entries[connection]?.operation === operation) {
      setEntry(connection, { metadata, operation: null });
    }
  } catch (error) {
    // The editor works without completion.
    console.warn(error);
    const current = useMetadata.getState().entries[connection];
    if (current?.operation === operation) setEntry(connection, { ...current, operation: null });
  }
};

/** Drops the names of a connection that closed, and stops reading them. */
export const forgetMetadata = (connection: ConnectionId) => {
  const operation = useMetadata.getState().entries[connection]?.operation;
  if (operation) void cancelOperation(operation);
  setEntry(connection, undefined);
};
