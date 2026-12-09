import { create } from "zustand";

import { errorMessage } from "#lib/errors";

import {
  cancelOperation,
  describeTable,
  listSchemas,
  listTables,
  referencingKeys,
  type ConnectionId,
  type ReferencingKey,
  type TableRef,
  type TableStructure,
  type TableSummary,
} from "../ipc";

type Load<T> =
  | { status: "loading"; operation: string }
  | { status: "ready"; data: T }
  | { status: "failed"; message: string };

/** A table structure, with the keys of other tables that point at it. */
export type Details = TableStructure & { referencingKeys: ReferencingKey[] };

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
  selected: TableRef | null;
  structure: Load<Details> | null;
};

type State = {
  showSystem: boolean;
  explorers: Partial<Record<ConnectionId, Explorer>>;
  load: (id: ConnectionId, session: string) => Promise<void>;
  select: (id: ConnectionId, table: TableRef) => Promise<void>;
  setSearch: (id: ConnectionId, search: string) => void;
  toggle: (id: ConnectionId, schema: string, expanded: boolean) => void;
};

export const sameTable = (a: TableRef | null, b: TableRef) =>
  a?.schema === b.schema && a.name === b.name;

export const useSchema = create<State>()((set, get) => {
  const patch = (id: ConnectionId, change: Partial<Explorer>) =>
    set(({ explorers }) => {
      const explorer = explorers[id];
      return explorer ? { explorers: { ...explorers, [id]: { ...explorer, ...change } } } : {};
    });

  // A newer load or another session makes a result stale.
  const isCurrent = (id: ConnectionId, key: "objects" | "structure", operation: string) => {
    const load = get().explorers[id]?.[key];
    return load?.status === "loading" && load.operation === operation;
  };

  const run = async <T>(
    id: ConnectionId,
    key: "objects" | "structure",
    request: (operation: string) => Promise<T>,
  ) => {
    const previous = get().explorers[id]?.[key];
    if (previous?.status === "loading") void cancelOperation(previous.operation);
    const operation = crypto.randomUUID();
    patch(id, { [key]: { status: "loading", operation } });
    try {
      const data = await request(operation);
      if (isCurrent(id, key, operation)) patch(id, { [key]: { status: "ready", data } });
    } catch (error) {
      if (isCurrent(id, key, operation)) {
        patch(id, { [key]: { status: "failed", message: errorMessage(error) } });
      }
    }
  };

  return {
    showSystem: false,
    explorers: {},

    load: async (id, session) => {
      const system = get().showSystem;
      const previous = get().explorers[id];
      const kept = previous?.session === session ? previous : null;
      const explorer: Explorer = kept
        ? { ...kept, system }
        : {
            session,
            system,
            objects: { status: "ready", data: { schemas: [], tables: [] } },
            search: "",
            expanded: {},
            selected: null,
            structure: null,
          };
      set(({ explorers }) => ({ explorers: { ...explorers, [id]: explorer } }));
      await run(id, "objects", async (operation) => {
        // In turn, because an operation cancels one call at a time.
        const schemas = await listSchemas({ operation, session, system });
        const tables = await listTables({ operation, session, system });
        return { schemas, tables };
      });
      // The selected table may be gone, or hidden with the system schemas.
      const current = get().explorers[id];
      const selected = current?.selected;
      if (current?.objects.status !== "ready" || !selected) return;
      if (current.objects.data.tables.some(({ table }) => sameTable(selected, table))) {
        await get().select(id, selected);
      } else {
        patch(id, { selected: null, structure: null });
      }
    },

    select: async (id, table) => {
      const session = get().explorers[id]?.session;
      if (!session) return;
      patch(id, { selected: table });
      await run(id, "structure", async (operation) => {
        const structure = await describeTable({ operation, session, table });
        const incoming = await referencingKeys({ operation, session, table });
        return { ...structure, referencingKeys: incoming };
      });
    },

    setSearch: (id, search) => patch(id, { search }),

    toggle: (id, schema, expanded) =>
      patch(id, { expanded: { ...get().explorers[id]?.expanded, [schema]: expanded } }),
  };
});
