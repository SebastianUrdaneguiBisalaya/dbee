import { create } from "zustand";

import { countChanges, noChanges, type Pending } from "#lib/changes";
import { errorMessage, isDbError } from "#lib/errors";
import { toast } from "@dbee/ui/components/sonner";

import {
  cancelOperation,
  closeSession,
  countTable,
  beginTransaction,
  commitTransaction,
  describeTable,
  execute,
  executeScript,
  exportRows,
  saveFile,
  type ExportFormat,
  type ExportSource,
  rollbackTransaction,
  transactionState,
  openSession,
  pickCellFile,
  queryTable,
  referencingKeys,
  rowKey,
  type Column,
  type ConnectionId,
  type Destructive,
  type DestructiveStatement,
  type Filter,
  type TransactionState,
  type ReferencingKey,
  type TableKind,
  type TableQuery,
  type TableRef,
  type TableStructure,
  type Value,
} from "../ipc";
import { applySchema, followSchema, readSchema } from "./default-schema";
import { schemaMayHaveChanged } from "./diagram";
import { withHostKey } from "./host-key";
import { messages } from "./locale";
import { leaveChat } from "./panels";

export const PAGE_SIZE = 500;

export type Page = {
  columns: Column[];
  rows: Value[][];
  offset: number;
  hasMore: boolean;
  /** How long the page took, or null until it has loaded. */
  durationMs: number | null;
};

/** A table structure, with the keys of other tables that point at it. */
export type Details = TableStructure & { referencingKeys: ReferencingKey[] };

export type Load<T> =
  | { status: "loading"; operation: string }
  | { status: "ready"; data: T }
  | { status: "failed"; message: string };

/** Which rows of the table are shown, and in what order. */
export type Query = Omit<TableQuery, "table">;

export type RowRef = { type: "loaded"; index: number } | { type: "new"; id: string };

export type Split = "both" | "editor" | "results";

/** Values of the named parameters of a statement, such as `email` for `:email`. */
export type Parameters = Record<string, string>;

/** What happened to each statement of a script. */
export type Script = {
  statements: string[];
  /** Those that ran, which are always the first ones. */
  runs: { rowsAffected: number | null; durationMs: number }[];
  /** The one that stopped the script. */
  failure: { index: number; message: string } | null;
  /** The one whose rows are shown, or null if none returned any. */
  shown: number | null;
};

/** The SQL editor every tab has above its rows. */
export type QueryState = {
  /** A table's name, or the number of a query, written in the language shown. */
  title: string | number;
  sql: string;
  /** Seconds a statement may run: null keeps the connection's, 0 is no limit. */
  timeout: number | null;
  /** Which of the editor and the rows are shown; never neither. */
  split: Split;
  /** Height of the editor in percent, kept while it is hidden. */
  editorSize: number;
  /** The statement of the shown results, to ask for its other pages. */
  ran: { sql: string; confirmed: boolean; parameters: Parameters } | null;
  rowsAffected: number | null;
  /** The last script, until something else runs. */
  script: Script | null;
  transaction: TransactionState;
  /** A destructive statement waiting to be confirmed. */
  confirm: {
    sql: string;
    reason: Destructive;
    parameters: Parameters;
    /** Rows it would update or delete, or null if that is not known. */
    rows: number | null;
    /** Whether it was confirmed for another number of rows, so it was undone. */
    changed: boolean;
  } | null;
  /** A script waiting to be confirmed, with the statements that destroy something. */
  confirmScript: {
    sql: string;
    statements: DestructiveStatement[];
    parameters: Parameters;
  } | null;
  /** The values last given to named parameters such as `:email`, by name. */
  values: Parameters;
  /** Grows when the names of the database may have changed. */
  version: number;
};

/** An SQL block of a conversation. */
export type ChatSource = { thread: string; block: string };

export type Tab = {
  id: string;
  connection: ConnectionId;
  /** Null for a query tab. */
  table: TableRef | null;
  /** The schema a diagram tab draws, null for the default one; absent otherwise. */
  diagram?: { schema: string | null };
  /** The SQL block of the chat that opened it, to come back to it. */
  source?: ChatSource;
  editor: QueryState;
  kind: TableKind;
  /** Columns that identify a row, or null if there are none. */
  key: string[] | null;
  pending: Pending;
  view: "data" | "structure";
  query: Query;
  /** Null until the tab has opened its own session. */
  session: string | null;
  /** The last page that loaded, kept while another one loads or fails. */
  page: Page | null;
  /** The operation loading a page, to cancel it. */
  loading: string | null;
  /** Rows of the table that match the query, or null until counted. */
  total: number | null;
  /** The operation counting them, to cancel it. */
  counting: string | null;
  /** Whether what is loading is an export, which nothing else may cancel. */
  exporting: boolean;
  error: string | null;
  structure: Load<Details> | null;
};

type State = {
  tabs: Tab[];
  active: Partial<Record<ConnectionId, string>>;
  /** Shows the tab of a table, opening one if there is none. */
  open: (connection: ConnectionId, table: TableRef, kind: TableKind) => void;
  /** Shows the diagram of a schema, opening a tab for it if there is none. */
  openDiagram: (connection: ConnectionId, schema: string | null) => void;
  /** Shows the rows of a table that match the filters, as a link between rows does. */
  follow: (connection: ConnectionId, table: TableRef, filters: Filter[]) => void;
  /** Opens an SQL editor with its own session, titled with a saved query's name. */
  newQuery: (
    connection: ConnectionId,
    sql?: string,
    title?: string,
    source?: ChatSource,
  ) => Promise<void>;
  write: (id: string, sql: string) => void;
  /** Seconds the statements of the tab may run; null keeps the connection's. */
  limit: (id: string, timeout: number | null) => void;
  /** Shows the editor, the rows or both, and keeps the editor's height. */
  arrange: (id: string, change: Partial<Pick<QueryState, "split" | "editorSize">>) => void;
  run: (
    id: string,
    sql: string,
    offset: number,
    confirmed: boolean,
    parameters?: Parameters,
    /** The rows it was confirmed for, if they were known. */
    expectedRows?: number | null,
  ) => Promise<void>;
  /** Shows another page of the statement whose rows are shown. */
  turn: (id: string, offset: number) => Promise<void>;
  dismiss: (id: string) => void;
  transact: (id: string, action: "begin" | "commit" | "rollback") => Promise<void>;
  activate: (id: string) => void;
  close: (id: string) => void;
  closeConnection: (connection: ConnectionId) => void;
  load: (id: string, offset: number) => Promise<void>;
  /** Changes the filters or the ordering and loads the first page again. */
  refine: (id: string, change: Partial<Query>) => Promise<void>;
  /** Cycles a column through ascending, descending and unsorted. */
  toggleSort: (id: string, column: string, additive: boolean) => void;
  /** An undefined value drops the change of that cell. */
  setCell: (id: string, row: RowRef, column: string, value: Value | undefined) => void;
  /** Marks or unmarks a loaded row, or drops a new one. */
  toggleDelete: (id: string, row: RowRef) => void;
  addRow: (id: string) => void;
  discard: (id: string) => void;
  /** Forgets the changes that were saved and loads the page again. */
  applied: (id: string) => Promise<void>;
  /** Fills a cell with the bytes of a file. */
  attachFile: (id: string, row: RowRef, column: string) => Promise<void>;
  /** The action waiting for an answer, because it loses pending changes. */
  discarding: (() => void) | null;
  /** Runs `action`, asking first if a tab it affects has pending changes. */
  guard: (affects: (tab: Tab) => boolean, action: () => void) => void;
  show: (id: string, view: Tab["view"]) => void;
  /** Writes every row to a file the user names. */
  exportRows: (id: string, source: ExportSource, format: ExportFormat) => Promise<void>;
  /** `quietly` keeps showing the known structure meanwhile. */
  describe: (id: string, quietly?: boolean) => Promise<void>;
  /** Makes `schema` the default of every session of the connection. */
  chooseSchema: (connection: ConnectionId, schema: string) => Promise<void>;
};

export const sameTable = (a: TableRef, b: TableRef) => a.schema === b.schema && a.name === b.name;

const withValue = (
  values: Pending["inserts"][number]["values"],
  column: string,
  value: Value | undefined,
) => {
  const next = { ...values, [column]: value };
  if (!value) delete next[column];
  return next;
};

export const isDirty = ({ pending }: Tab) => countChanges(pending) > 0;

/** Whether closing the tab would lose something not saved in the database. */
export const hasUnsaved = (tab: Tab) => isDirty(tab) || tab.editor.transaction !== "idle";

/** The name of a tab, in the current language. */
export const tabTitle = ({ editor }: Tab, queryTitle: (number: number) => string) =>
  typeof editor.title === "number" ? queryTitle(editor.title) : editor.title;

/** Whether the rows below the editor are those of a statement, not of the table. */
export const showsStatement = ({ table, editor }: Tab) =>
  !table || editor.ran !== null || editor.script !== null;

/** The tab shown for a connection. */
export const activeTab = ({ tabs, active }: State, connection: ConnectionId) =>
  tabs.find(({ id }) => id === active[connection]);

// Cancels what a tab is doing and closes its session.
const release = ({ session, loading, counting, structure }: Tab) => {
  if (loading) void cancelOperation(loading);
  if (counting) void cancelOperation(counting);
  if (structure?.status === "loading") void cancelOperation(structure.operation);
  if (session) void closeSession(session);
};

const transactions = {
  begin: beginTransaction,
  commit: commitTransaction,
  rollback: rollbackTransaction,
};

const blank = (connection: ConnectionId, title: string | number, sql = ""): Tab => ({
  id: crypto.randomUUID(),
  connection,
  table: null,
  editor: {
    title,
    sql,
    timeout: null,
    split: "both",
    editorSize: 0,
    ran: null,
    rowsAffected: null,
    script: null,
    transaction: "idle",
    confirm: null,
    confirmScript: null,
    values: {},
    version: 0,
  },
  kind: "view",
  key: null,
  pending: noChanges,
  view: "data",
  query: { filters: [], mode: "all", sort: [] },
  session: null,
  page: null,
  loading: null,
  total: null,
  counting: null,
  exporting: false,
  error: null,
  structure: null,
});

export const useTabs = create<State>()((set, get) => {
  let queries = 0;

  const find = (id: string) => get().tabs.find((tab) => tab.id === id);

  const patch = (id: string, change: Partial<Tab>) =>
    set(({ tabs }) => ({
      tabs: tabs.map((tab) => (tab.id === id ? Object.assign({}, tab, change) : tab)),
    }));

  // Rows must not move or change under an edit, so none is taken while loading.
  const amend = (id: string, change: (pending: Pending) => Pending) => {
    const tab = find(id);
    if (tab && !tab.loading) patch(id, { pending: change(tab.pending) });
  };

  // Loading replaces the rows the pending changes refer to.
  const refuse = (tab: Tab) => {
    if (!isDirty(tab)) return false;
    const t = messages().tabs;
    toast.warning(t.unapplied, {
      id: tab.id,
      description: t.unappliedAction,
      action: { label: t.discardChanges, onClick: () => get().discard(tab.id) },
    });
    return true;
  };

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
    // Before the session is shown, so nothing reads it with the old schema.
    await followSchema(tab.connection, session);
    void readSchema(tab.connection, session);
    patch(tab.id, { session });
    return session;
  };

  const edit = (id: string, change: Partial<QueryState>) => {
    const editor = find(id)?.editor;
    if (editor) patch(id, { editor: { ...editor, ...change } });
  };

  const add = (tab: Tab) => {
    set(({ tabs, active }) => ({
      tabs: [...tabs, tab],
      active: { ...active, [tab.connection]: tab.id },
    }));
    // The chat would hide it.
    leaveChat();
  };

  // Statements can begin and end transactions too, so the server is asked.
  // Counted after the rows, for the number of pages. A failure only hides it.
  const countRows = async (id: string) => {
    const tab = find(id);
    if (!tab?.table || !tab.session) return;
    const operation = crypto.randomUUID();
    patch(id, { counting: operation });
    try {
      const query = { table: tab.table, ...tab.query };
      const total = await countTable({ operation, session: tab.session, query });
      if (find(id)?.counting === operation) patch(id, { total, counting: null });
    } catch {
      if (find(id)?.counting === operation) patch(id, { counting: null });
    }
  };

  const refreshTransaction = async (id: string) => {
    const session = find(id)?.session;
    if (!session) return;
    try {
      const transaction = await transactionState({ operation: crypto.randomUUID(), session });
      edit(id, { transaction });
    } catch (error) {
      patch(id, { error: errorMessage(error) });
    }
  };

  // Runs several statements and shows each one as it finishes. Rejects if
  // nothing ran.
  const runScript = async (
    id: string,
    args: {
      operation: string;
      session: string;
      sql: string;
      parameters: Parameters;
      confirmed: boolean;
      timeoutSeconds: number | null;
    },
  ) => {
    const { confirmed, parameters } = args;
    const page: Page = { columns: [], rows: [], offset: 0, hasMore: false, durationMs: null };
    const script: Script = { statements: [], runs: [], failure: null, shown: null };
    const show = (change: Partial<QueryState> = {}) =>
      edit(id, { ...change, script: { ...script, runs: [...script.runs] } });
    // Fast statements are shown together, so a long script does not freeze.
    let waiting: ReturnType<typeof setTimeout> | undefined;
    try {
      await executeScript({ ...args, pageSize: PAGE_SIZE }, (event) => {
        if (event.type === "started") {
          script.statements = event.statements;
          // Older results must not pass for those of the script.
          patch(id, { page: null });
          show({ ran: null, rowsAffected: null });
        } else if (event.type === "finished") {
          const { rowsAffected, durationMs } = event;
          script.runs.push({ rowsAffected, durationMs });
          waiting ??= setTimeout(() => {
            waiting = undefined;
            show();
          }, 100);
        } else if (event.type === "failed") {
          script.failure = { index: event.index, message: errorMessage(event.error) };
        } else if (event.type === "result") {
          script.shown = event.index;
          page.columns = event.columns;
          page.hasMore = event.hasMore;
        } else if (event.type === "rows") for (const row of event.rows) page.rows.push(row);
      });
    } finally {
      clearTimeout(waiting);
    }
    const shown = script.shown;
    const statement = shown === null ? undefined : script.statements[shown];
    const outcome = shown === null ? undefined : script.runs[shown];
    if (statement !== undefined && outcome) {
      patch(id, { page: { ...page, durationMs: outcome.durationMs } });
      show({
        // Its other pages repeat that statement, never the script.
        ran: { sql: statement, confirmed, parameters },
        rowsAffected: outcome.rowsAffected,
      });
    } else show();
    const tab = find(id);
    if (tab && script.runs.length > 0) {
      edit(id, { version: tab.editor.version + 1 });
      schemaMayHaveChanged(tab.connection);
    }
  };

  const runStatement = async (
    id: string,
    {
      sql,
      offset,
      confirmed,
      parameters,
      expectedRows,
      paging,
    }: {
      sql: string;
      offset: number;
      confirmed: boolean;
      parameters: Parameters;
      expectedRows: number | null;
      /** Whether it repeats the statement shown, maybe the last of a script. */
      paging: boolean;
    },
  ) => {
    const tab = find(id);
    // The rows of a statement would replace those the changes refer to.
    if (!tab || tab.loading || refuse(tab)) return;
    const operation = crypto.randomUUID();
    patch(id, { loading: operation, error: null });
    // What a statement returns must be seen, and the values are offered again.
    edit(id, {
      confirm: null,
      confirmScript: null,
      split: tab.editor.split === "editor" ? "both" : tab.editor.split,
      values: { ...tab.editor.values, ...parameters },
    });
    const { timeout: timeoutSeconds } = tab.editor;
    const kept = paging ? tab.editor.script : null;
    try {
      const session = await connect(tab, operation);
      if (!session) return;
      const page: Page = { columns: [], rows: [], offset, hasMore: false, durationMs: null };
      let rowsAffected: number | null = null;
      const args = { operation, session, sql, parameters, confirmed, timeoutSeconds };
      try {
        await execute({ ...args, page: { offset, limit: PAGE_SIZE }, expectedRows }, (event) => {
          if (event.type === "columns") page.columns = event.columns;
          else if (event.type === "rows") for (const row of event.rows) page.rows.push(row);
          else {
            page.hasMore = event.hasMore;
            page.durationMs = event.durationMs;
            rowsAffected = event.rowsAffected;
          }
        });
        patch(id, { page });
        const version = find(id)?.editor.version ?? 0;
        edit(id, {
          ran: { sql, confirmed, parameters },
          rowsAffected,
          script: kept,
          // Only a statement without columns can have changed the names.
          version: page.columns.length === 0 ? version + 1 : version,
        });
        if (page.columns.length === 0) schemaMayHaveChanged(tab.connection);
      } catch (error) {
        if (paging || !isDbError(error) || error.kind !== "multipleStatements") throw error;
        await runScript(id, args);
      }
    } catch (error) {
      if (isDbError(error) && error.kind === "unconfirmed") {
        const { reason, rows } = error;
        edit(id, { confirm: { sql, reason, parameters, rows, changed: expectedRows !== null } });
      } else if (isDbError(error) && error.kind === "unconfirmedScript") {
        edit(id, { confirmScript: { sql, statements: error.statements, parameters } });
      } else {
        // Older results must not pass for those of this statement.
        patch(id, { page: null, error: errorMessage(error) });
        edit(id, { ran: null, rowsAffected: null, script: kept });
      }
    }
    await refreshTransaction(id);
    patch(id, { loading: null });
  };

  return {
    tabs: [],
    active: {},
    discarding: null,

    open: (connection, table, kind) => {
      const existing = get().tabs.find(
        (tab) => tab.connection === connection && tab.table && sameTable(tab.table, table),
      );
      if (existing) return get().activate(existing.id);
      const base = blank(connection, table.name);
      // A table tab opens on its rows, so its editor starts smaller.
      const tab = { ...base, table, kind, editor: { ...base.editor, editorSize: 25 } };
      add(tab);
      void get().load(tab.id, 0);
    },

    openDiagram: (connection, schema) => {
      const existing = get().tabs.find(
        (tab) => tab.connection === connection && tab.diagram && tab.diagram.schema === schema,
      );
      if (existing) return get().activate(existing.id);
      add({ ...blank(connection, schema ?? messages().diagram.open), diagram: { schema } });
    },

    follow: (connection, table, filters) => {
      const existing = get().tabs.find(
        (tab) => tab.connection === connection && tab.table && sameTable(tab.table, table),
      );
      if (existing) {
        get().activate(existing.id);
        void get().refine(existing.id, { filters, mode: "all" });
        return;
      }
      // Only a table can be the end of a foreign key.
      const base = blank(connection, table.name);
      const tab: Tab = {
        ...base,
        table,
        kind: "table",
        query: { ...base.query, filters },
        editor: { ...base.editor, editorSize: 25 },
      };
      add(tab);
      void get().load(tab.id, 0);
    },

    newQuery: async (connection, sql = "", title, source) => {
      let base: Tab;
      if (title === undefined) {
        queries += 1;
        base = blank(connection, queries, sql);
      } else base = blank(connection, title, sql);
      const tab = { ...base, source, editor: { ...base.editor, editorSize: 40 } };
      add(tab);
      const operation = crypto.randomUUID();
      patch(tab.id, { loading: operation });
      try {
        await connect(tab, operation);
        patch(tab.id, { loading: null });
      } catch (error) {
        patch(tab.id, { loading: null, error: errorMessage(error) });
      }
    },

    write: (id, sql) => edit(id, { sql }),

    limit: (id, timeout) => edit(id, { timeout }),

    arrange: (id, change) => edit(id, change),

    run: (id, sql, offset, confirmed, parameters = {}, expectedRows = null) =>
      runStatement(id, { sql, offset, confirmed, parameters, expectedRows, paging: false }),

    turn: async (id, offset) => {
      const ran = find(id)?.editor.ran;
      if (ran) await runStatement(id, { ...ran, offset, expectedRows: null, paging: true });
    },

    dismiss: (id) => edit(id, { confirm: null, confirmScript: null }),

    transact: async (id, action) => {
      const tab = find(id);
      if (!tab?.session || tab.loading) return;
      const operation = crypto.randomUUID();
      patch(id, { loading: operation, error: null });
      try {
        await transactions[action]({ operation, session: tab.session });
      } catch (error) {
        patch(id, { error: errorMessage(error) });
      }
      await refreshTransaction(id);
      patch(id, { loading: null });
    },

    activate: (id) => {
      const tab = find(id);
      if (!tab) return;
      set(({ active }) => ({ active: { ...active, [tab.connection]: id } }));
      leaveChat();
    },

    close: (id) => {
      const tab = find(id);
      if (!tab) return;
      release(tab);
      toast.dismiss(id);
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
      if (!tab?.table || tab.loading || refuse(tab)) return;
      const { table } = tab;
      const operation = crypto.randomUUID();
      // A count holds the session, so it waits until the rows are in.
      if (tab.counting) void cancelOperation(tab.counting);
      patch(id, { loading: operation, counting: null, error: null });
      try {
        const session = await connect(tab, operation);
        if (!session) return;
        const page: Page = { columns: [], rows: [], offset, hasMore: false, durationMs: null };
        await queryTable(
          {
            operation,
            session,
            query: { table, ...tab.query },
            page: { offset, limit: PAGE_SIZE },
          },
          (event) => {
            if (event.type === "columns") page.columns = event.columns;
            else if (event.type === "rows") for (const row of event.rows) page.rows.push(row);
            else {
              page.hasMore = event.hasMore;
              page.durationMs = event.durationMs;
            }
          },
        );
        const key = tab.kind === "table" ? await rowKey({ operation, session, table }) : null;
        // A load that was superseded must not replace the newer one.
        if (find(id)?.loading === operation) {
          patch(id, { page, key, pending: noChanges, loading: null });
          // The table is shown again instead of the rows of a statement.
          edit(id, { ran: null, rowsAffected: null, script: null });
          if (find(id)?.total === null) void countRows(id);
        }
      } catch (error) {
        if (find(id)?.loading === operation) {
          patch(id, { error: errorMessage(error), loading: null });
        }
      }
    },

    refine: async (id, change) => {
      const tab = find(id);
      // Without a session, cancelling would abort the connection being opened.
      if (!tab?.session || !tab.page || refuse(tab)) return;
      if (tab.exporting) {
        toast.warning(messages().tabs.export.busy);
        return;
      }
      if (tab.loading) void cancelOperation(tab.loading);
      patch(id, {
        query: { ...tab.query, ...change },
        // The old rows do not answer the new query.
        page: { columns: tab.page.columns, rows: [], offset: 0, hasMore: false, durationMs: null },
        loading: null,
        total: null,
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

    setCell: (id, row, column, value) =>
      amend(id, (pending) => {
        if (row.type === "new") {
          const inserts = pending.inserts.map((insert) =>
            insert.id === row.id
              ? { id: insert.id, values: withValue(insert.values, column, value) }
              : insert,
          );
          return { ...pending, inserts };
        }
        const updates = {
          ...pending.updates,
          [row.index]: withValue(pending.updates[row.index] ?? {}, column, value),
        };
        if (Object.keys(updates[row.index] ?? {}).length === 0) delete updates[row.index];
        return { ...pending, updates };
      }),

    toggleDelete: (id, row) =>
      amend(id, (pending) => {
        if (row.type === "new") {
          return { ...pending, inserts: pending.inserts.filter((insert) => insert.id !== row.id) };
        }
        const deletes = pending.deletes.includes(row.index)
          ? pending.deletes.filter((index) => index !== row.index)
          : [...pending.deletes, row.index];
        return { ...pending, deletes };
      }),

    addRow: (id) =>
      amend(id, (pending) => ({
        ...pending,
        inserts: [{ id: crypto.randomUUID(), values: {} }, ...pending.inserts],
      })),

    discard: (id) => {
      toast.dismiss(id);
      patch(id, { pending: noChanges });
    },

    applied: async (id) => {
      get().discard(id);
      // Inserts and deletes change the count.
      patch(id, { total: null });
      await get().load(id, find(id)?.page?.offset ?? 0);
    },

    attachFile: async (id, row, column) => {
      const page = find(id)?.page;
      try {
        const bytes = await pickCellFile();
        // The row may be another one if the page was replaced meanwhile.
        if (!bytes || find(id)?.page !== page) return;
        get().setCell(id, row, column, { type: "bytes", value: bytes });
      } catch (error) {
        toast.error(errorMessage(error));
      }
    },

    guard: (affects, action) => {
      const loses = get().tabs.some((tab) => affects(tab) && hasUnsaved(tab));
      if (loses) set({ discarding: action });
      else action();
    },

    exportRows: async (id, source, format) => {
      try {
        const name = find(id)?.table?.name ?? messages().tabs.export.fileName;
        const path = await saveFile(`${name}.${format}`, format);
        const tab = find(id);
        if (!path || !tab?.session || tab.loading) return;
        const operation = crypto.randomUUID();
        patch(id, { loading: operation, exporting: true });
        try {
          const count = await exportRows({
            operation,
            session: tab.session,
            source,
            format,
            path,
          });
          toast.success(messages().tabs.export.exported(count));
        } finally {
          patch(id, { loading: null, exporting: false });
        }
      } catch (error) {
        toast.error(errorMessage(error));
      }
    },

    show: (id, view) => {
      patch(id, { view });
      if (view === "structure" && !find(id)?.structure) void get().describe(id);
    },

    chooseSchema: async (connection, schema) => {
      const own = get().tabs.filter((tab) => tab.connection === connection);
      await applySchema(
        connection,
        own.flatMap(({ session }) => (session ? [session] : [])),
        schema,
      );
      // Which names complete unqualified depends on the schema.
      for (const { id } of own) {
        const version = find(id)?.editor.version;
        if (version !== undefined) edit(id, { version: version + 1 });
      }
    },

    describe: async (id, quietly = false) => {
      const tab = find(id);
      const session = tab?.session;
      if (!tab?.table || !session || tab.structure?.status === "loading") return;
      const { table } = tab;
      const operation = crypto.randomUUID();
      if (!quietly) patch(id, { structure: { status: "loading", operation } });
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
