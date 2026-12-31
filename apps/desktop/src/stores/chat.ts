import type { VirtualItem } from "@tanstack/react-virtual";
import { create } from "zustand";

import { providerNames } from "#lib/ai";
import { errorMessage, isDbError } from "#lib/errors";
import { fileName } from "#lib/image";
import { toast } from "@dbee/ui/components/sonner";

import {
  applyChange,
  askAi,
  cancelOperation,
  clearConversations,
  countChange,
  deleteConversation,
  exportQuery,
  listConversations,
  listMessages,
  readQuery,
  rejectChange,
  renameConversation,
  saveFile,
  setChartTheme,
  type AiEvent,
  type Approval,
  type AnswerEnd,
  type Change,
  type ChartTheme,
  type ConnectionId,
  type Conversation,
  type ExportFormat,
  type Message,
  type ResultEvent,
  type ResultView,
  type SharedRows,
  type Usage,
} from "../ipc";
import { useAi } from "./ai";
import { useConnections } from "./connections";
import { schemaMayHaveChanged } from "./diagram";
import { messages as texts } from "./locale";
import { usePanels } from "./panels";
import { PAGE_SIZE, useTabs, type ChatSource, type Page } from "./tabs";

const CONVERSATIONS = 50;
const MESSAGES = 30;
// Conversations kept in memory with the rows of their queries.
const KEPT = 4;
// Text arrives in small pieces, which are shown together.
const REFRESH = 50;

/** Rows that the model asks to read, which wait for the user. */
export type RowsReview = {
  /** The answer that waits. */
  operation: string;
  /** Position of the query among those of the answer. */
  query: number;
  /** Who would receive them. */
  provider: string;
  rows: SharedRows;
};

export type QueryPart = {
  type: "query";
  sql: string;
  status: "running" | "worked" | "failed";
  /** Why it failed. Never saved, so it is only known until dbee closes. */
  error: string | null;
  /** Its rows, which are not saved either. */
  page: Page | null;
  /** The operation that runs it again, or exports its rows. */
  running: string | null;
  /** The table or chart the model chose for its rows. */
  view: ResultView | null;
  /** Whether the user prefers the table of its chart. */
  asTable: boolean;
  review: RowsReview | null;
  /** Whether the model received its rows. */
  sent: boolean;
};

export type ChangePart = {
  type: "change";
  change: Change;
  /** What the user typed for its parameters. Never saved. */
  values: Record<string, string>;
  /** Rows it would affect: undefined until counted, and null if that is not known. */
  affected: number | null | undefined;
  /** Whether that number is not the one that the user approved. */
  moved: boolean;
  error: string | null;
  /** The operation that counts its rows or applies it. */
  running: string | null;
};

export type Part = { type: "text"; text: string } | QueryPart | ChangePart;

export type Answer = {
  key: string;
  role: "assistant";
  parts: Part[];
  /** Its message in the storage, or null until it is completely written. */
  saved: number | null;
  /** Null while it is written, or if it was interrupted. */
  end: AnswerEnd | null;
  error: string | null;
  /** Its tokens, or null if it was written before they were counted. */
  usage: Usage | null;
  /** What the model is doing, when nothing else shows it. */
  activity: "thinking" | "schema" | { wait: number } | null;
};

export type ChatMessage = { key: string; role: "user"; text: string } | Answer;

/**
 * Where a conversation was left, with the sizes of the messages already drawn.
 * They only fit where they were measured: the page or next to the tabs.
 */
export type Place = { offset: number; sizes: VirtualItem[]; beside: boolean };

/** A conversation being shown, saved or not yet. */
export type Thread = {
  key: string;
  connection: ConnectionId | null;
  /** Null until its first message is saved. */
  conversation: Conversation | null;
  /** Oldest first. */
  messages: ChatMessage[];
  /** Whether there are older messages to read. */
  more: boolean;
  loading: boolean;
  /** The operation that answers. */
  running: string | null;
  /** What is being written. */
  draft: string;
  error: string | null;
  /** Null if it was left at its end, which is where it opens. */
  place: Place | null;
};

type State = {
  /** The saved conversations that match the search, or null until they are read. */
  list: Conversation[] | null;
  search: string;
  more: boolean;
  listError: string | null;
  /** The latest shown is the last one. */
  threads: Thread[];
  /** The one that the page shows. */
  current: string | null;
  /** The one shown next to the tabs of each connection. */
  beside: Partial<Record<ConnectionId, string>>;
  /** Reads the list again, with as many as it already had. */
  refresh: () => Promise<void>;
  loadMore: () => Promise<void>;
  setSearch: (search: string) => void;
  /** Shows an empty conversation about `connection`. */
  start: (connection: ConnectionId | null) => void;
  open: (conversation: Conversation) => void;
  /** The same as `start` and `open`, next to the tabs of the connection. */
  startBeside: (connection: ConnectionId) => void;
  openBeside: (conversation: Conversation) => void;
  /** Goes on with a conversation in the page. */
  showOnPage: (key: string) => void;
  loadOlder: (key: string) => Promise<void>;
  setDraft: (key: string, draft: string) => void;
  /**
   * Chooses the database to ask about. A conversation is about one, so once it
   * started this goes on in a new one, with what was being written.
   */
  setConnection: (key: string, connection: ConnectionId) => void;
  /** Sends what was written. */
  send: (key: string) => Promise<void>;
  /** Answers the last message again. */
  retry: (key: string) => Promise<void>;
  stop: (key: string) => void;
  /** Runs a saved query again to see its rows. */
  runAgain: (key: string, message: string, part: number) => Promise<void>;
  /** Writes every row of a query to a file that the user picks. */
  exportRows: (key: string, message: string, part: number, format: ExportFormat) => Promise<void>;
  /** Chooses between a chart and its table. */
  showAsTable: (key: string, message: string, part: number, asTable: boolean) => void;
  /** Changes the look of a chart, and saves it with its answer. */
  setTheme: (key: string, message: string, part: number, theme: ChartTheme) => Promise<void>;
  /** Gives a value to a parameter of a proposed change. */
  fillChange: (key: string, message: string, part: number, name: string, value: string) => void;
  countChange: (key: string, message: string, part: number) => Promise<void>;
  /** Applies a change, which is what approving it means. */
  applyChange: (key: string, message: string, part: number) => Promise<void>;
  rejectChange: (key: string, message: string, part: number) => Promise<void>;
  /**
   * Shows an SQL block in the query editor, without running it. It goes back
   * to the tab the block opened before, if there is one.
   */
  openSql: (source: ChatSource, sql: string) => Promise<void>;
  setPlace: (key: string, place: Place | null) => void;
  rename: (conversation: number, title: string) => Promise<void>;
  remove: (conversation: number) => Promise<void>;
  clear: () => Promise<void>;
};

const blank = (connection: ConnectionId | null, conversation: Conversation | null): Thread => ({
  key: crypto.randomUUID(),
  connection,
  conversation,
  messages: [],
  more: false,
  loading: false,
  running: null,
  draft: "",
  error: null,
  place: null,
});

const newQuery = (
  sql: string,
  status: QueryPart["status"],
  view: ResultView | null = null,
  sent = false,
): QueryPart => ({
  type: "query",
  sql,
  status,
  error: null,
  page: null,
  running: null,
  view,
  asTable: false,
  review: null,
  sent,
});

const newChange = (change: Change): ChangePart => ({
  type: "change",
  change,
  values: {},
  affected: undefined,
  moved: false,
  error: null,
  running: null,
});

const restored = ({ id, content, usage }: Message): ChatMessage => {
  const key = String(id);
  if (content.role === "user") return { key, role: "user", text: content.text };
  return {
    key,
    role: "assistant",
    parts: content.parts.map((part) =>
      part.type === "text"
        ? part
        : part.type === "change"
          ? newChange(part.change)
          : newQuery(part.sql, part.worked ? "worked" : "failed", part.view, part.sent),
    ),
    saved: id,
    end: content.end,
    error: null,
    usage,
    activity: null,
  };
};

const isCancelled = (error: unknown) => isDbError(error) && error.kind === "cancelled";

/** Gathers the events of a result, and returns its page with the last one. */
const collector = () => {
  const page: Page = { columns: [], rows: [], offset: 0, hasMore: false, durationMs: null };
  return (event: ResultEvent) => {
    if (event.type === "columns") page.columns = event.columns;
    else if (event.type === "rows") for (const row of event.rows) page.rows.push(row);
    else return { ...page, hasMore: event.hasMore, durationMs: event.durationMs };
    return null;
  };
};

export const useChat = create<State>()((set, get) => {
  // Answers stopped before they started, which cannot be cancelled yet.
  const stopped = new Set<string>();
  // Only the last search is shown.
  let reading = 0;

  const find = (key: string) => get().threads.find((thread) => thread.key === key);

  const patch = (key: string, change: Partial<Thread>) =>
    set(({ threads }) => ({
      threads: threads.map((thread) =>
        thread.key === key ? Object.assign({}, thread, change) : thread,
      ),
    }));

  const patchAnswer = (key: string, message: string, change: (answer: Answer) => Answer) => {
    const thread = find(key);
    if (!thread) return;
    patch(key, {
      messages: thread.messages.map((item) =>
        item.key === message && item.role === "assistant" ? change(item) : item,
      ),
    });
  };

  const patchQuery = (key: string, message: string, part: number, change: Partial<QueryPart>) =>
    patchAnswer(key, message, (answer) => ({
      ...answer,
      parts: answer.parts.map((item, index) =>
        index === part && item.type === "query" ? Object.assign({}, item, change) : item,
      ),
    }));

  const patchChange = (key: string, message: string, part: number, change: Partial<ChangePart>) =>
    patchAnswer(key, message, (answer) => ({
      ...answer,
      parts: answer.parts.map((item, index) =>
        index === part && item.type === "change" ? Object.assign({}, item, change) : item,
      ),
    }));

  // Runs `action` for a change that is not running yet, in a session of its connection.
  const decide = async (
    key: string,
    message: string,
    part: number,
    action: (
      call: { operation: string; session: string; approval: Approval },
      change: ChangePart,
    ) => Promise<Partial<ChangePart>>,
  ) => {
    const thread = find(key);
    const answered = thread?.messages.find((item) => item.key === message);
    if (!thread?.connection || answered?.role !== "assistant" || answered.saved === null) return;
    const change = answered.parts[part];
    if (change?.type !== "change" || change.running) return;
    const operation = crypto.randomUUID();
    const patchIt = (next: Partial<ChangePart>) => patchChange(key, message, part, next);
    patchIt({ running: operation, error: null, moved: false });
    try {
      const link = await useConnections.getState().connect(thread.connection);
      if ("failure" in link) {
        patchIt({ running: null, error: link.failure });
        return;
      }
      const { number, proposal } = change.change;
      const approval = {
        answer: answered.saved,
        number,
        sql: proposal.sql,
        parameters: change.values,
      };
      const next = await action({ operation, session: link.session, approval }, change);
      patchIt({ ...next, running: null });
    } catch (error) {
      patchIt({ running: null, error: isCancelled(error) ? null : errorMessage(error) });
    }
  };

  // Shows it in the page, or next to the tabs of the connection `side`.
  const show = (thread: Thread, side: ConnectionId | null = null) =>
    set(({ threads, current, beside }) => {
      const shown =
        side === null ? { current: thread.key } : { beside: { ...beside, [side]: thread.key } };
      const kept = new Set([current, ...Object.values(beside)]);
      const others = threads.filter(({ key }) => key !== thread.key);
      // An answer goes on while another conversation is shown, and a draft waits.
      // Reading one again gives its blocks other keys, which would lose their tabs.
      const opened = new Set(useTabs.getState().tabs.map(({ source }) => source?.thread));
      const idle = others.filter(
        ({ key, running, draft }) => !running && draft === "" && !opened.has(key) && !kept.has(key),
      );
      const dropped = new Set(idle.slice(0, Math.max(0, idle.length - KEPT)));
      return {
        threads: [...others.filter((other) => !dropped.has(other)), thread],
        ...shown,
      };
    });

  // The thread of a saved conversation, which is read if it was not.
  const reach = (conversation: Conversation, side: ConnectionId | null) => {
    const known = get().threads.find((thread) => thread.conversation?.id === conversation.id);
    const thread = known ?? blank(conversation.connection, conversation);
    show(thread, side);
    if (!known) void get().loadOlder(thread.key);
  };

  const read = async (offset: number, limit: number) => {
    reading += 1;
    const turn = reading;
    try {
      const found = await listConversations(null, get().search, { offset, limit });
      if (turn !== reading) return;
      set(({ list }) => ({
        list: offset === 0 ? found : [...(list ?? []).slice(0, offset), ...found],
        more: found.length === limit,
        listError: null,
      }));
    } catch (error) {
      if (turn === reading) set({ listError: errorMessage(error) });
    }
  };

  const answer = async (key: string, again: boolean) => {
    const thread = find(key);
    if (!thread?.connection || thread.running || thread.loading) return;
    const { connection, conversation, messages } = thread;
    const text = again ? null : thread.draft.trim();
    if (text === "" || (again && !conversation)) return;
    const operation = crypto.randomUUID();
    const id = crypto.randomUUID();
    const kept = again && messages.at(-1)?.role === "assistant" ? messages.slice(0, -1) : messages;
    const asked: ChatMessage[] =
      text === null ? [] : [{ key: crypto.randomUUID(), role: "user", text }];
    const empty: Answer = {
      key: id,
      role: "assistant",
      parts: [],
      saved: null,
      end: null,
      error: null,
      usage: null,
      activity: "thinking",
    };
    patch(key, {
      messages: [...kept, ...asked, empty],
      running: operation,
      error: null,
      ...(again ? {} : { draft: "" }),
    });

    let started: number | null = null;
    const chosen = useAi.getState().choice?.provider;
    const provider = chosen ? providerNames[chosen] : "";
    let { parts, activity, usage }: Pick<Answer, "parts" | "activity" | "usage"> = empty;
    // Where each query is among the parts.
    const queries: number[] = [];
    const results: ReturnType<typeof collector>[] = [];
    let waiting: ReturnType<typeof setTimeout> | undefined;
    const update = (change: Partial<Answer> = {}) => {
      clearTimeout(waiting);
      waiting = undefined;
      patchAnswer(key, id, (shown) => ({ ...shown, parts, activity, usage, ...change }));
    };
    const settle = (query: number, change: Partial<QueryPart>) => {
      parts = parts.map((part, index) =>
        index === queries[query] && part.type === "query" ? Object.assign({}, part, change) : part,
      );
      activity = "thinking";
    };
    const onEvent = (event: AiEvent) => {
      if (event.type === "started") {
        started = event.answer;
        patch(key, { conversation: event.conversation });
        void get().refresh();
        return;
      }
      if (event.type === "usage") {
        usage = event.usage;
        const saved = find(key)?.conversation;
        if (saved) patch(key, { conversation: { ...saved, usage: event.total } });
        // It comes before each request, so the wait is over.
        if (activity === null || typeof activity === "string") return;
        activity = "thinking";
        update();
        return;
      }
      if (event.type === "text") {
        const last = parts.at(-1);
        if (last?.type === "text") {
          parts = [...parts.slice(0, -1), { type: "text", text: last.text + event.text }];
        } else if (event.text.trim() !== "") {
          parts = [...parts, { type: "text", text: event.text }];
        }
        activity = null;
      } else if (event.type === "schema") {
        activity = "schema";
      } else if (event.type === "waiting") {
        activity = { wait: event.seconds };
      } else if (event.type === "query") {
        queries[event.query] = parts.length;
        results[event.query] = collector();
        parts = [...parts, newQuery(event.sql, "running")];
        activity = null;
      } else if (event.type === "change") {
        parts = [...parts, newChange(event.change)];
        activity = "thinking";
      } else if (event.type === "result") {
        const page = results[event.query]?.(event.result);
        if (!page) return;
        settle(event.query, { status: "worked", page });
      } else if (event.type === "review") {
        const { query, rows } = event;
        settle(query, { review: { operation, query, provider, rows } });
        activity = null;
      } else if (event.type === "reviewed") {
        settle(event.query, { review: null, sent: event.sent });
      } else if (event.type === "view") {
        settle(event.query, { view: event.view });
      } else if (event.type === "failed") {
        settle(event.query, { status: "failed", error: errorMessage(event.error) });
      }
      waiting ??= setTimeout(update, REFRESH);
    };

    const finish = (end: AnswerEnd, error: string | null) => {
      // Nothing runs any more, even if its last event did not arrive.
      parts = parts.map((part) =>
        part.type === "query"
          ? Object.assign({}, part, {
              status: part.status === "running" ? "failed" : part.status,
              review: null,
            })
          : part,
      );
      activity = null;
      update({ end, error, saved: started });
      patch(key, { running: null });
      void get().refresh();
    };

    try {
      const link = await useConnections.getState().connect(connection);
      if ("failure" in link || stopped.has(operation)) {
        const failure = "failure" in link ? link.failure : null;
        patch(key, { error: stopped.has(operation) ? null : failure });
      } else {
        let end: AnswerEnd = "finished";
        const conversationId = conversation?.id ?? null;
        await askAi(
          { operation, session: link.session, conversation: conversationId, text },
          (event) => {
            if (event.type === "done") end = event.end;
            else onEvent(event);
          },
        );
        finish(end, null);
        return;
      }
    } catch (error) {
      const cancelled = isCancelled(error);
      if (started !== null) {
        finish(cancelled ? "cancelled" : "failed", cancelled ? null : errorMessage(error));
        return;
      }
      patch(key, { error: cancelled ? null : errorMessage(error) });
    } finally {
      clearTimeout(waiting);
      stopped.delete(operation);
    }
    // Nothing was saved, so the message goes back to be sent again.
    const written = find(key)?.draft ?? "";
    patch(key, { messages, running: null, draft: written === "" ? (text ?? "") : written });
  };

  const forget = (gone: (thread: Thread) => boolean) => {
    for (const thread of get().threads) if (gone(thread)) get().stop(thread.key);
    set(({ threads, current }) => {
      const kept = threads.filter((thread) => !gone(thread));
      return {
        threads: kept,
        current: kept.some(({ key }) => key === current) ? current : null,
      };
    });
  };

  // Deleting a connection deletes its conversations.
  useConnections.subscribe(({ connections }, before) => {
    if (connections === before.connections) return;
    const removed = new Set(before.connections.map(({ id }) => id));
    for (const { id } of connections) removed.delete(id);
    if (removed.size === 0) return;
    forget(({ connection }) => connection !== null && removed.has(connection));
    if (get().list) void get().refresh();
  });

  return {
    list: null,
    search: "",
    more: false,
    listError: null,
    threads: [],
    current: null,
    beside: {},

    refresh: () => read(0, Math.max(CONVERSATIONS, get().list?.length ?? 0)),
    loadMore: () => read(get().list?.length ?? 0, CONVERSATIONS),

    setSearch: (search) => {
      set({ search });
      void read(0, CONVERSATIONS);
    },

    start: (connection) => {
      const unused = get().threads.find(
        (thread) =>
          thread.conversation === null &&
          thread.running === null &&
          // The one next to some tabs stays about their database.
          (thread.connection === connection || !Object.values(get().beside).includes(thread.key)),
      );
      show(
        unused
          ? { ...unused, connection: connection ?? unused.connection }
          : blank(connection, null),
      );
    },

    startBeside: (connection) => {
      const unused = get().threads.find(
        (thread) =>
          thread.conversation === null &&
          thread.running === null &&
          thread.connection === connection,
      );
      show(unused ?? blank(connection, null), connection);
    },

    open: (conversation) => reach(conversation, null),
    openBeside: (conversation) => reach(conversation, conversation.connection),

    showOnPage: (key) => {
      const thread = find(key);
      if (!thread) return;
      show(thread);
      usePanels.setState({ chat: true });
    },

    loadOlder: async (key) => {
      const thread = find(key);
      if (!thread?.conversation || thread.loading || thread.running) return;
      patch(key, { loading: true, error: null });
      try {
        const page = { offset: thread.messages.length, limit: MESSAGES };
        const found = await listMessages(thread.conversation.id, page);
        const older = found.map(restored);
        older.reverse();
        patch(key, {
          messages: [...older, ...thread.messages],
          more: found.length === MESSAGES,
          loading: false,
        });
      } catch (error) {
        patch(key, { loading: false, more: true, error: errorMessage(error) });
      }
    },

    setDraft: (key, draft) => patch(key, { draft }),
    setConnection: (key, connection) => {
      const thread = find(key);
      if (!thread || thread.connection === connection) return;
      if (!thread.conversation && !thread.running) {
        patch(key, { connection, error: null });
        return;
      }
      get().start(connection);
      const next = get().current;
      if (next === null || next === key || thread.draft === "") return;
      const waiting = find(next)?.draft ?? "";
      patch(next, { draft: waiting === "" ? thread.draft : `${waiting}\n\n${thread.draft}` });
      patch(key, { draft: "" });
    },

    send: (key) => answer(key, false),
    retry: (key) => answer(key, true),

    stop: (key) => {
      const thread = find(key);
      if (!thread?.running || !thread.connection) return;
      stopped.add(thread.running);
      const { links, disconnect } = useConnections.getState();
      if (links[thread.connection]?.status === "connecting") void disconnect(thread.connection);
      else void cancelOperation(thread.running);
    },

    runAgain: async (key, message, part) => {
      const thread = find(key);
      const answered = thread?.messages.find((item) => item.key === message);
      const query = answered?.role === "assistant" ? answered.parts[part] : undefined;
      if (!thread?.connection || query?.type !== "query" || query.running) return;
      const change = (next: Partial<QueryPart>) => patchQuery(key, message, part, next);
      const operation = crypto.randomUUID();
      change({ running: operation, error: null });
      try {
        const link = await useConnections.getState().connect(thread.connection);
        if ("failure" in link) {
          change({ running: null, error: link.failure });
          return;
        }
        let page: Page | null = null;
        const collect = collector();
        await readQuery(
          {
            operation,
            session: link.session,
            sql: query.sql,
            page: { offset: 0, limit: PAGE_SIZE },
            timeoutSeconds: null,
          },
          (event) => {
            page = collect(event);
          },
        );
        change({ running: null, page });
      } catch (error) {
        change({ running: null, error: isCancelled(error) ? null : errorMessage(error) });
      }
    },

    exportRows: async (key, message, part, format) => {
      const locate = () => {
        const answered = find(key)?.messages.find((item) => item.key === message);
        const query = answered?.role === "assistant" ? answered.parts[part] : undefined;
        return query?.type === "query" && !query.running ? query : null;
      };
      const connection = find(key)?.connection;
      const query = locate();
      if (!connection || !query) return;
      const t = texts().tabs.export;
      try {
        const name = fileName(query.view?.title ?? null) ?? t.fileName;
        const path = await saveFile(`${name}.${format}`, format);
        // It could have run again while the dialog was open.
        if (!path || !locate()) return;
        const operation = crypto.randomUUID();
        patchQuery(key, message, part, { running: operation });
        try {
          const link = await useConnections.getState().connect(connection);
          if ("failure" in link) {
            if (link.failure !== null) toast.error(link.failure);
            return;
          }
          const { session } = link;
          const count = await exportQuery({ operation, session, sql: query.sql, format, path });
          toast.success(t.exported(count));
        } finally {
          patchQuery(key, message, part, { running: null });
        }
      } catch (error) {
        if (!isCancelled(error)) toast.error(errorMessage(error));
      }
    },

    showAsTable: (key, message, part, asTable) => patchQuery(key, message, part, { asTable }),

    setTheme: async (key, message, part, theme) => {
      const answered = find(key)?.messages.find((item) => item.key === message);
      if (answered?.role !== "assistant" || answered.saved === null) return;
      const query = answered.parts[part];
      if (query?.type !== "query" || query.view?.type !== "chart") return;
      const { view } = query;
      patchQuery(key, message, part, { view: { ...view, theme } });
      try {
        await setChartTheme(answered.saved, part, theme);
      } catch (error) {
        patchQuery(key, message, part, { view });
        toast.error(errorMessage(error));
      }
    },

    // The number of rows was for the values it had.
    fillChange: (key, message, part, name, value) =>
      patchAnswer(key, message, (current) => ({
        ...current,
        parts: current.parts.map((item, index) =>
          index === part && item.type === "change"
            ? {
                ...item,
                values: { ...item.values, [name]: value },
                affected: undefined,
                moved: false,
              }
            : item,
        ),
      })),

    countChange: (key, message, part) =>
      decide(key, message, part, async (call) => ({ affected: await countChange(call) })),

    applyChange: (key, message, part) =>
      decide(key, message, part, async (call, { change, affected }) => {
        const { state, rows, error } = await applyChange({
          ...call,
          expectedRows: affected ?? null,
        });
        const connection = find(key)?.connection;
        if (state === "applied" && change.proposal.warning === "structure" && connection) {
          schemaMayHaveChanged(connection);
        }
        const next = { change: { ...change, state, rows } };
        if (error?.kind === "unconfirmed") return { ...next, affected: error.rows, moved: true };
        return {
          ...next,
          affected: undefined,
          error: error && !isCancelled(error) ? errorMessage(error) : null,
        };
      }),

    rejectChange: (key, message, part) =>
      decide(key, message, part, async ({ session, approval }, { change }) => {
        await rejectChange(session, approval);
        return { change: { ...change, state: "rejected" }, values: {} };
      }),

    openSql: async (source, sql) => {
      const connection = find(source.thread)?.connection;
      if (!connection) return;
      // The chat stays until there is a database to show.
      const link = await useConnections.getState().connect(connection);
      if ("failure" in link) {
        if (link.failure !== null) toast.error(link.failure);
        return;
      }
      useConnections.setState({ selected: connection });
      const { tabs, activate, arrange, newQuery: openTab } = useTabs.getState();
      const known = tabs.find((tab) => tab.source?.block === source.block);
      if (!known) {
        void openTab(connection, sql, undefined, source);
        return;
      }
      if (known.editor.split === "results") arrange(known.id, { split: "both" });
      activate(known.id);
    },

    setPlace: (key, place) => patch(key, { place }),

    rename: async (conversation, title) => {
      await renameConversation(conversation, title);
      const thread = get().threads.find((item) => item.conversation?.id === conversation);
      if (thread?.conversation) {
        patch(thread.key, { conversation: { ...thread.conversation, title: title.trim() } });
      }
      await get().refresh();
    },

    remove: async (conversation) => {
      await deleteConversation(conversation);
      forget((thread) => thread.conversation?.id === conversation);
      await get().refresh();
    },

    clear: async () => {
      await clearConversations();
      forget((thread) => thread.conversation !== null || thread.running !== null);
      await get().refresh();
    },
  };
});

/** The conversation that the page shows. */
export const currentThread = ({ threads, current }: State) =>
  threads.find(({ key }) => key === current);

/** The conversation shown next to the tabs of `connection`. */
export const besideThread = ({ threads, beside }: State, connection: ConnectionId) =>
  threads.find((thread) => thread.key === beside[connection] && thread.connection === connection);
