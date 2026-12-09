import { create } from "zustand";

import { errorMessage } from "#lib/errors";

import {
  deleteSavedQuery,
  listSavedQueries,
  saveQuery,
  type ConnectionId,
  type SavedQuery,
} from "../ipc";
import type { Load } from "./tabs";

type State = {
  /** The saved queries of each connection, read when first needed. */
  lists: Partial<Record<ConnectionId, Load<SavedQuery[]>>>;
  /** Reads them again, since another window or a save may have changed them. */
  load: (connection: ConnectionId) => Promise<void>;
  /** Replaces the query of the same name, if there is one. */
  save: (connection: ConnectionId, name: string, statement: string) => Promise<SavedQuery>;
  remove: (connection: ConnectionId, id: number) => Promise<void>;
};

export const useSaved = create<State>()((set, get) => {
  const put = (connection: ConnectionId, list: Load<SavedQuery[]>) =>
    set(({ lists }) => ({ lists: { ...lists, [connection]: list } }));

  const ready = (connection: ConnectionId) => {
    const list = get().lists[connection];
    return list?.status === "ready" ? list.data : null;
  };

  return {
    lists: {},

    load: async (connection) => {
      const operation = crypto.randomUUID();
      // What was shown stays while it reads again.
      if (!ready(connection)) put(connection, { status: "loading", operation });
      try {
        put(connection, { status: "ready", data: await listSavedQueries(connection) });
      } catch (error) {
        put(connection, { status: "failed", message: errorMessage(error) });
      }
    },

    save: async (connection, name, statement) => {
      const saved = await saveQuery(connection, name, statement);
      // Read back, so the list keeps the order the store gives it.
      await get().load(connection);
      return saved;
    },

    remove: async (connection, id) => {
      await deleteSavedQuery(connection, id);
      const list = ready(connection);
      if (list) put(connection, { status: "ready", data: list.filter((query) => query.id !== id) });
    },
  };
});
