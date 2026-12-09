import { create } from "zustand";

import { errorMessage, isDbError } from "#lib/errors";
import { showReply } from "#lib/redis";

import {
  cancelOperation,
  closeSession,
  countDatabases,
  createKey,
  deleteKey,
  editValue,
  keyTtl,
  openSession,
  readValue,
  runCommand,
  scanKeys,
  setTtl,
  type CommandReply,
  type ConnectionId,
  type Content,
  type Destructive,
  type KeyEntry,
  type NewValue,
  type Ttl,
  type Value,
  type ValueEdit,
} from "../ipc";
import { withHostKey } from "./host-key";
import { messages } from "./locale";

const PAGE = 500;
// Enough keys to fill the list before a scan stops by itself.
const WANTED = 100;
const MAX_LOG = 100;

/** The value of the selected key, with every page loaded so far. */
export type Loaded = {
  pages: Content[];
  length: number;
  cursor: string | null;
  ttl: Ttl;
};

export type Entry = {
  id: string;
  line: string;
  output: string;
  failed: boolean;
  truncated: boolean;
};

export type Browser = {
  /** Null for the database of the connection. */
  database: number | null;
  /** Null while the session of another database opens. */
  session: string | null;
  /** Whether `session` was opened here, so is closed here too. */
  owned: boolean;
  /** How many databases the server has, or null if it did not say. */
  databases: number | null;
  pattern: string;
  keys: KeyEntry[];
  cursor: string | null;
  scanning: string | null;
  scanError: string | null;
  selected: Value | null;
  value: Loaded | null;
  reading: string | null;
  error: string | null;
  panel: "value" | "console";
  log: Entry[];
  running: string | null;
  /** A destructive command waiting to be confirmed. */
  confirm: { line: string; reason: Destructive } | null;
};

type State = {
  browsers: Partial<Record<ConnectionId, Browser>>;
  /** Starts browsing with the session of the connection. */
  start: (id: ConnectionId, session: string) => void;
  select: (id: ConnectionId, database: number | null, main: string) => Promise<void>;
  close: (id: ConnectionId) => void;
  /** Scans from the start, or continues if `more`. */
  scan: (id: ConnectionId, more: boolean) => Promise<void>;
  setPattern: (id: ConnectionId, pattern: string) => void;
  open: (id: ConnectionId, key: Value) => Promise<void>;
  loadMore: (id: ConnectionId) => Promise<void>;
  /** Applies an edit and reads the value again. Returns why it failed. */
  edit: (id: ConnectionId, edit: ValueEdit) => Promise<string | null>;
  expire: (id: ConnectionId, seconds: number | null) => Promise<string | null>;
  /** Creates a key and opens it. Returns why it failed. */
  create: (id: ConnectionId, key: Value, value: NewValue) => Promise<string | null>;
  /** Deletes the selected key. Returns why it failed. */
  remove: (id: ConnectionId) => Promise<string | null>;
  run: (id: ConnectionId, line: string, confirmed: boolean) => Promise<void>;
  dismiss: (id: ConnectionId) => void;
  show: (id: ConnectionId, panel: Browser["panel"]) => void;
};

export const sameKey = (a: Value | null, b: Value) => JSON.stringify(a) === JSON.stringify(b);

const fresh = (database: number | null, session: string | null): Browser => ({
  database,
  session,
  owned: false,
  databases: null,
  pattern: "",
  keys: [],
  cursor: null,
  scanning: null,
  scanError: null,
  selected: null,
  value: null,
  reading: null,
  error: null,
  panel: "value",
  log: [],
  running: null,
  confirm: null,
});

const release = ({ session, owned, scanning, reading, running }: Browser) => {
  for (const operation of [scanning, reading, running]) {
    if (operation) void cancelOperation(operation);
  }
  if (owned && session) void closeSession(session);
};

const explain = (error: unknown) =>
  isDbError(error) && error.kind === "rowMismatch"
    ? messages().redis.errors.changed
    : errorMessage(error);

export const useRedis = create<State>()((set, get) => {
  const put = (id: ConnectionId, browser: Browser | undefined) =>
    set(({ browsers }) => ({ browsers: { ...browsers, [id]: browser } }));

  const patch = (id: ConnectionId, change: Partial<Browser>) => {
    const browser = get().browsers[id];
    if (browser) put(id, { ...browser, ...change });
  };

  // Reads a page and appends it, or starts over without a `previous` one.
  const read = async (id: ConnectionId, key: Value, previous: Loaded | null) => {
    const { session, reading } = get().browsers[id] ?? {};
    if (!session) return;
    if (reading) void cancelOperation(reading);
    const operation = crypto.randomUUID();
    const current = () => get().browsers[id]?.reading === operation;
    patch(id, { reading: operation, error: null });
    try {
      const cursor = previous?.cursor ?? null;
      const page = await readValue({ operation, session, key, cursor, limit: PAGE });
      const ttl = page && (await keyTtl({ operation, session, key }));
      if (!current()) return;
      if (!page || !ttl) {
        patch(id, { reading: null, value: null, error: messages().redis.errors.gone });
        return;
      }
      const pages = [...(previous?.pages ?? []), page.content];
      patch(id, {
        reading: null,
        value: { pages, length: page.length, cursor: page.cursor, ttl },
      });
    } catch (error) {
      if (current()) patch(id, { reading: null, error: errorMessage(error) });
    }
  };

  const change = async (
    id: ConnectionId,
    apply: (session: string, key: Value, operation: string) => Promise<void>,
  ) => {
    const { session, selected } = get().browsers[id] ?? {};
    if (!session || !selected) return messages().redis.errors.noKey;
    try {
      await apply(session, selected, crypto.randomUUID());
    } catch (error) {
      return explain(error);
    }
    await read(id, selected, null);
    return null;
  };

  return {
    browsers: {},

    start: (id, session) => {
      put(id, fresh(null, session));
      void get().scan(id, false);
      void countDatabases({ operation: crypto.randomUUID(), session })
        .then((databases) => patch(id, { databases }))
        // The default list stays.
        .catch(() => {});
    },

    select: async (id, database, main) => {
      const previous = get().browsers[id];
      if (previous) release(previous);
      const pattern = previous?.pattern ?? "";
      const panel = previous?.panel ?? "value";
      const databases = previous?.databases ?? null;
      const kept = { pattern, panel, databases };
      if (database === null) {
        put(id, { ...fresh(null, main), ...kept });
        return get().scan(id, false);
      }
      const session = crypto.randomUUID();
      const operation = crypto.randomUUID();
      put(id, { ...fresh(database, null), ...kept, scanning: operation });
      const current = () => get().browsers[id]?.scanning === operation;
      try {
        await withHostKey((approvedFingerprint) =>
          openSession({ operation, session, id, database, approvedFingerprint }),
        );
        // Another database was chosen, or the connection closed, meanwhile.
        if (!current()) return closeSession(session);
        patch(id, { session, owned: true, scanning: null });
        await get().scan(id, false);
      } catch (error) {
        if (current()) patch(id, { scanning: null, scanError: errorMessage(error) });
      }
    },

    close: (id) => {
      const browser = get().browsers[id];
      if (browser) release(browser);
      put(id, undefined);
    },

    scan: async (id, more) => {
      const browser = get().browsers[id];
      const session = browser?.session;
      if (!browser || !session) return;
      if (browser.scanning) void cancelOperation(browser.scanning);
      const operation = crypto.randomUUID();
      const current = () => get().browsers[id]?.scanning === operation;
      const keys = new Map(
        (more ? browser.keys : []).map((entry) => [JSON.stringify(entry.name), entry]),
      );
      let cursor = more ? browser.cursor : null;
      const target = keys.size + WANTED;
      patch(id, { scanning: operation, scanError: null, keys: [...keys.values()], cursor });
      try {
        // A page of a scan can be empty before the last one.
        do {
          // Each page starts where the last one ended.
          // oxlint-disable-next-line no-await-in-loop
          const page = await scanKeys({
            operation,
            session,
            pattern: browser.pattern || null,
            cursor,
            limit: PAGE,
          });
          if (!current()) return;
          for (const entry of page.keys) keys.set(JSON.stringify(entry.name), entry);
          cursor = page.cursor;
          patch(id, { keys: [...keys.values()], cursor });
        } while (cursor !== null && keys.size < target);
        patch(id, { scanning: null });
      } catch (error) {
        if (current()) patch(id, { scanning: null, scanError: errorMessage(error) });
      }
    },

    setPattern: (id, pattern) => patch(id, { pattern }),

    open: async (id, key) => {
      patch(id, { selected: key, value: null, panel: "value" });
      await read(id, key, null);
    },

    loadMore: async (id) => {
      const { selected, value } = get().browsers[id] ?? {};
      if (selected && value?.cursor) await read(id, selected, value);
    },

    edit: (id, edit) =>
      change(id, (session, key, operation) => editValue({ operation, session, key, edit })),

    expire: (id, seconds) =>
      change(id, (session, key, operation) => setTtl({ operation, session, key, seconds })),

    create: async (id, key, value) => {
      const session = get().browsers[id]?.session;
      if (!session) return messages().redis.errors.closed;
      try {
        await createKey({ operation: crypto.randomUUID(), session, key, value });
      } catch (error) {
        return isDbError(error) && error.kind === "rowMismatch"
          ? messages().redis.errors.exists
          : errorMessage(error);
      }
      const browser = get().browsers[id];
      // Another database was chosen meanwhile.
      if (browser?.session !== session) return null;
      const entry: KeyEntry = { name: key, kind: value.type };
      patch(id, { keys: [entry, ...browser.keys.filter(({ name }) => !sameKey(key, name))] });
      await get().open(id, key);
      return null;
    },

    remove: async (id) => {
      const { session, selected, reading } = get().browsers[id] ?? {};
      if (!session || !selected) return messages().redis.errors.noKey;
      try {
        await deleteKey({ operation: crypto.randomUUID(), session, key: selected });
      } catch (error) {
        // Already gone is what was asked.
        if (!(isDbError(error) && error.kind === "rowMismatch")) return errorMessage(error);
      }
      const browser = get().browsers[id];
      if (browser?.session !== session) return null;
      if (reading) void cancelOperation(reading);
      patch(id, {
        keys: browser.keys.filter(({ name }) => !sameKey(selected, name)),
        selected: null,
        value: null,
        reading: null,
        error: null,
      });
      return null;
    },

    run: async (id, line, confirmed) => {
      const { session, running } = get().browsers[id] ?? {};
      if (!session || running) return;
      const operation = crypto.randomUUID();
      patch(id, { running: operation, confirm: null });
      const record = (output: string, failed: boolean, truncated = false) => {
        const browser = get().browsers[id];
        if (browser?.running !== operation) return;
        const entry = { id: operation, line, output, failed, truncated };
        patch(id, { running: null, log: [...browser.log, entry].slice(-MAX_LOG) });
      };
      try {
        const reply: CommandReply = await runCommand({ operation, session, line, confirmed });
        record(showReply(reply.reply), reply.reply.type === "error", reply.truncated);
      } catch (error) {
        if (isDbError(error) && error.kind === "unconfirmed") {
          patch(id, { running: null, confirm: { line, reason: error.reason } });
        } else record(errorMessage(error), true);
      }
    },

    dismiss: (id) => patch(id, { confirm: null }),

    show: (id, panel) => patch(id, { panel }),
  };
});
