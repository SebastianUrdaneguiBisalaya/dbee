import { create } from "zustand";

import { errorMessage } from "#lib/errors";

import {
  cancelOperation,
  closeSession,
  describeTable,
  openSession,
  queryTable,
  referencingKeys,
  type Column,
  type ConnectionId,
  type ReferencingKey,
  type TableQuery,
  type TableRef,
  type TableStructure,
  type Value,
} from "../ipc";
import { withHostKey } from "./host-key";

export const PAGE_SIZE = 500;

export type Page = { columns: Column[]; rows: Value[][]; offset: number; hasMore: boolean };

/** A table structure, with the keys of other tables that point at it. */
export type Details = TableStructure & { referencingKeys: ReferencingKey[] };

export type Load<T> =
  | { status: "loading"; operation: string }
  | { status: "ready"; data: T }
  | { status: "failed"; message: string };

/** Which rows of the table are shown, and in what order. */
export type Query = Omit<TableQuery, "table">;

export type Tab = {
  id: string;
  connection: ConnectionId;
  table: TableRef;
  view: "data" | "structure";
  query: Query;
  /** Null until the tab has opened its own session. */
  session: string | null;
  /** The last page that loaded, kept while another one loads or fails. */
  page: Page | null;
  /** The operation loading a page, to cancel it. */
  loading: string | null;
  error: string | null;
  structure: Load<Details> | null;
};

type State = {
  tabs: Tab[];
  active: Partial<Record<ConnectionId, string>>;
  /** Shows the tab of a table, opening one if there is none. */
  open: (connection: ConnectionId, table: TableRef) => void;
  activate: (id: string) => void;
  close: (id: string) => void;
  closeConnection: (connection: ConnectionId) => void;
  load: (id: string, offset: number) => Promise<void>;
  /** Changes the filters or the ordering and loads the first page again. */
  refine: (id: string, change: Partial<Query>) => Promise<void>;
  /** Cycles a column through ascending, descending and unsorted. */
  toggleSort: (id: string, column: string, additive: boolean) => void;
  show: (id: string, view: Tab["view"]) => void;
  describe: (id: string) => Promise<void>;
};

export const sameTable = (a: TableRef, b: TableRef) => a.schema === b.schema && a.name === b.name;

/** The tab shown for a connection. */
export const activeTab = ({ tabs, active }: State, connection: ConnectionId) =>
  tabs.find(({ id }) => id === active[connection]);

// Cancels what a tab is doing and closes its session.
const release = ({ session, loading, structure }: Tab) => {
  if (loading) void cancelOperation(loading);
  if (structure?.status === "loading") void cancelOperation(structure.operation);
  if (session) void closeSession(session);
};

export const useTabs = create<State>()((set, get) => {
  const find = (id: string) => get().tabs.find((tab) => tab.id === id);

  const patch = (id: string, change: Partial<Tab>) =>
    set(({ tabs }) => ({
      tabs: tabs.map((tab) => (tab.id === id ? Object.assign({}, tab, change) : tab)),
    }));

  const connect = async (tab: Tab, operation: string) => {
    if (tab.session) return tab.session;
    const session = crypto.randomUUID();
    await withHostKey((approvedFingerprint) =>
      openSession({
        operation,
        session,
        id: tab.connection,
        database: null,
        approvedFingerprint,
      }),
    );
    // Closed while it was still connecting.
    if (!find(tab.id)) {
      await closeSession(session);
      return null;
    }
    patch(tab.id, { session });
    return session;
  };

  return {
    tabs: [],
    active: {},

    open: (connection, table) => {
      const existing = get().tabs.find(
        (tab) => tab.connection === connection && sameTable(tab.table, table),
      );
      if (existing) return get().activate(existing.id);
      const tab: Tab = {
        id: crypto.randomUUID(),
        connection,
        table,
        view: "data",
        query: { filters: [], mode: "all", sort: [] },
        session: null,
        page: null,
        loading: null,
        error: null,
        structure: null,
      };
      set(({ tabs, active }) => ({
        tabs: [...tabs, tab],
        active: { ...active, [connection]: tab.id },
      }));
      void get().load(tab.id, 0);
    },

    activate: (id) => {
      const tab = find(id);
      if (tab) set(({ active }) => ({ active: { ...active, [tab.connection]: id } }));
    },

    close: (id) => {
      const tab = find(id);
      if (!tab) return;
      release(tab);
      set(({ tabs, active }) => {
        const siblings = tabs.filter(({ connection }) => connection === tab.connection);
        const index = siblings.findIndex((sibling) => sibling.id === id);
        // The neighbor takes the place of a closed tab.
        const next = siblings[index + 1] ?? siblings[index - 1];
        return {
          tabs: tabs.filter((other) => other.id !== id),
          active:
            active[tab.connection] === id ? { ...active, [tab.connection]: next?.id } : active,
        };
      });
    },

    closeConnection: (connection) => {
      for (const tab of get().tabs) if (tab.connection === connection) release(tab);
      set(({ tabs, active }) => ({
        tabs: tabs.filter((tab) => tab.connection !== connection),
        active: { ...active, [connection]: undefined },
      }));
    },

    load: async (id, offset) => {
      const tab = find(id);
      if (!tab || tab.loading) return;
      const operation = crypto.randomUUID();
      patch(id, { loading: operation, error: null });
      try {
        const session = await connect(tab, operation);
        if (!session) return;
        const page: Page = { columns: [], rows: [], offset, hasMore: false };
        await queryTable(
          {
            operation,
            session,
            query: { table: tab.table, ...tab.query },
            page: { offset, limit: PAGE_SIZE },
          },
          (event) => {
            if (event.type === "columns") page.columns = event.columns;
            else if (event.type === "rows") for (const row of event.rows) page.rows.push(row);
            else page.hasMore = event.hasMore;
          },
        );
        // A load that was superseded must not replace the newer one.
        if (find(id)?.loading === operation) patch(id, { page, loading: null });
      } catch (error) {
        if (find(id)?.loading === operation) {
          patch(id, { error: errorMessage(error), loading: null });
        }
      }
    },

    refine: async (id, change) => {
      const tab = find(id);
      // Without a session, cancelling would abort the connection being opened.
      if (!tab?.session || !tab.page) return;
      if (tab.loading) void cancelOperation(tab.loading);
      patch(id, {
        query: { ...tab.query, ...change },
        // The old rows do not answer the new query.
        page: { columns: tab.page.columns, rows: [], offset: 0, hasMore: false },
        loading: null,
      });
      await get().load(id, 0);
    },

    toggleSort: (id, column, additive) => {
      const sort = find(id)?.query.sort;
      if (!sort) return;
      const current = sort.find((entry) => entry.column === column);
      const next = current?.descending ? [] : [{ column, descending: current !== undefined }];
      let kept = next;
      if (additive) {
        kept = current
          ? sort.flatMap((entry) => (entry === current ? next : [entry]))
          : [...sort, ...next];
      }
      void get().refine(id, { sort: kept });
    },

    show: (id, view) => {
      patch(id, { view });
      if (view === "structure" && !find(id)?.structure) void get().describe(id);
    },

    describe: async (id) => {
      const tab = find(id);
      const session = tab?.session;
      if (!tab || !session || tab.structure?.status === "loading") return;
      const { table } = tab;
      const operation = crypto.randomUUID();
      patch(id, { structure: { status: "loading", operation } });
      try {
        // In turn, because an operation cancels one call at a time.
        const structure = await describeTable({ operation, session, table });
        const incoming = await referencingKeys({ operation, session, table });
        const data = { ...structure, referencingKeys: incoming };
        patch(id, { structure: { status: "ready", data } });
      } catch (error) {
        patch(id, { structure: { status: "failed", message: errorMessage(error) } });
      }
    },
  };
});
