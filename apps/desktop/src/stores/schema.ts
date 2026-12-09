import { create } from "zustand";

import { errorMessage } from "#lib/errors";

import {
  cancelOperation,
  listSchemas,
  listTables,
  type ConnectionId,
  type TableSummary,
} from "../ipc";
import type { Load } from "./tabs";

type Objects = { schemas: string[]; tables: TableSummary[] };

/** What is being explored of a connection, valid for one session. */
export type Explorer = {
  session: string;
  /** Whether `objects` was asked with the system schemas. */
  system: boolean;
  objects: Load<Objects>;
  search: string;
  /** Schemas opened or closed by the user. */
  expanded: Partial<Record<string, boolean>>;
};

type State = {
  showSystem: boolean;
  explorers: Partial<Record<ConnectionId, Explorer>>;
  load: (id: ConnectionId, session: string) => Promise<void>;
  setSearch: (id: ConnectionId, search: string) => void;
  toggle: (id: ConnectionId, schema: string, expanded: boolean) => void;
};

export const useSchema = create<State>()((set, get) => {
  const patch = (id: ConnectionId, change: Partial<Explorer>) =>
    set(({ explorers }) => {
      const explorer = explorers[id];
      return explorer ? { explorers: { ...explorers, [id]: { ...explorer, ...change } } } : {};
    });

  // A newer load or another session makes a result stale.
  const isCurrent = (id: ConnectionId, operation: string) => {
    const load = get().explorers[id]?.objects;
    return load?.status === "loading" && load.operation === operation;
  };

  return {
    showSystem: false,
    explorers: {},

    load: async (id, session) => {
      const system = get().showSystem;
      const previous = get().explorers[id];
      if (previous?.objects.status === "loading") {
        void cancelOperation(previous.objects.operation);
      }
      const operation = crypto.randomUUID();
      const kept = previous?.session === session ? previous : null;
      const explorer: Explorer = {
        session,
        system,
        objects: { status: "loading", operation },
        search: kept?.search ?? "",
        expanded: kept?.expanded ?? {},
      };
      set(({ explorers }) => ({ explorers: { ...explorers, [id]: explorer } }));
      try {
        // In turn, because an operation cancels one call at a time.
        const schemas = await listSchemas({ operation, session, system });
        const tables = await listTables({ operation, session, system });
        if (isCurrent(id, operation)) {
          patch(id, { objects: { status: "ready", data: { schemas, tables } } });
        }
      } catch (error) {
        if (isCurrent(id, operation)) {
          patch(id, { objects: { status: "failed", message: errorMessage(error) } });
        }
      }
    },

    setSearch: (id, search) => patch(id, { search }),

    toggle: (id, schema, expanded) =>
      patch(id, { expanded: { ...get().explorers[id]?.expanded, [schema]: expanded } }),
  };
});
