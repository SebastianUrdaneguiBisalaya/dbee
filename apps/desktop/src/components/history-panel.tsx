import { useVirtualizer } from "@tanstack/react-virtual";
import { Copy, RefreshCw, Trash2, X } from "lucide-react";
import { useCallback, useEffect, useRef, useState } from "react";

import { errorMessage } from "#lib/errors";
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from "@dbee/ui/components/alert-dialog";
import { Button } from "@dbee/ui/components/button";
import { toast } from "@dbee/ui/components/sonner";
import { ToggleGroup, ToggleGroupItem } from "@dbee/ui/components/toggle-group";

import { clearHistory, listHistory, type Connection, type HistoryEntry } from "../ipc";
import { useConnections } from "../stores/connections";
import { messages, useMessages } from "../stores/locale";
import { usePanels } from "../stores/panels";
import { useSaved } from "../stores/saved";
import { useTabs } from "../stores/tabs";

const PAGE = 100;
const ROW_HEIGHT = 52;

const when = new Intl.DateTimeFormat(undefined, { dateStyle: "short", timeStyle: "medium" });

const copy = (statement: string) =>
  navigator.clipboard.writeText(statement).then(
    () => toast.success(messages().common.copied),
    (failure: unknown) => toast.error(errorMessage(failure)),
  );

function Entries({ connection }: { connection: Connection }) {
  const { id, params } = connection;
  // Only a connected SQL database can open a statement in an editor.
  const runnable = useConnections(
    (state) => params.kind !== "redis" && state.links[id]?.status === "connected",
  );
  const t = useMessages();
  const [entries, setEntries] = useState<HistoryEntry[]>([]);
  const [more, setMore] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [confirming, setConfirming] = useState(false);
  const scroller = useRef<HTMLDivElement>(null);

  const load = useCallback(
    async (offset: number) => {
      try {
        const page = await listHistory(id, { offset, limit: PAGE });
        setEntries((current) => (offset === 0 ? page : [...current.slice(0, offset), ...page]));
        setMore(page.length === PAGE);
        setError(null);
      } catch (failure) {
        setError(errorMessage(failure));
      }
    },
    [id],
  );
  useEffect(() => void load(0), [load]);

  // The React Compiler is not used, so nothing memoizes what it returns.
  // oxlint-disable-next-line react/incompatible-library
  const virtualizer = useVirtualizer({
    count: entries.length,
    getScrollElement: () => scroller.current,
    estimateSize: () => ROW_HEIGHT,
    overscan: 10,
  });

  const clear = async () => {
    setConfirming(false);
    try {
      await clearHistory(id);
      await load(0);
    } catch (failure) {
      setError(errorMessage(failure));
    }
  };

  return (
    <>
      <div className="flex items-center gap-1 border-b px-3 py-1">
        <span className="mr-auto truncate text-xs text-muted-foreground">{connection.name}</span>
        <Button
          variant="ghost"
          size="icon-xs"
          aria-label={t.app.history.reload}
          title={t.common.reload}
          onClick={() => void load(0)}
        >
          <RefreshCw />
        </Button>
        <Button
          variant="ghost"
          size="icon-xs"
          aria-label={t.app.history.clear}
          title={t.common.clear}
          disabled={entries.length === 0}
          onClick={() => setConfirming(true)}
        >
          <Trash2 />
        </Button>
      </div>
      {error && <p className="p-3 text-sm text-destructive select-text">{error}</p>}
      {entries.length === 0 && !error && (
        <p className="p-3 text-sm text-muted-foreground">{t.app.history.empty}</p>
      )}
      <div ref={scroller} className="min-h-0 flex-1 overflow-auto">
        <ul className="relative" style={{ height: virtualizer.getTotalSize() }}>
          {virtualizer.getVirtualItems().map(({ index, start }) => {
            const entry = entries[index];
            if (!entry) return null;
            const { statement, executedAt, durationMs, succeeded } = entry;
            return (
              <li
                key={entry.id}
                className="absolute inset-x-0 top-0 flex items-center gap-1 border-b px-2 hover:bg-muted/50"
                style={{ height: ROW_HEIGHT, transform: `translateY(${start}px)` }}
              >
                <button
                  type="button"
                  title={statement.slice(0, 1000)}
                  disabled={!runnable}
                  onClick={() => void useTabs.getState().newQuery(id, statement)}
                  className="flex min-w-0 flex-1 flex-col rounded-md px-1 py-1 text-left outline-none focus-visible:ring-3 focus-visible:ring-ring/50"
                >
                  <span className="w-full truncate font-mono text-xs">
                    {statement.slice(0, 200)}
                  </span>
                  <span className="text-xs text-muted-foreground">
                    {when.format(executedAt)} · {durationMs} ms
                    {!succeeded && (
                      <span className="text-destructive"> · {t.app.history.failed}</span>
                    )}
                  </span>
                </button>
                <Button
                  variant="ghost"
                  size="icon-xs"
                  aria-label={t.app.history.copy}
                  title={t.common.copy}
                  onClick={() => void copy(statement)}
                >
                  <Copy />
                </Button>
              </li>
            );
          })}
        </ul>
      </div>
      {more && (
        <footer className="border-t p-2">
          <Button variant="outline" size="xs" onClick={() => void load(entries.length)}>
            {t.common.loadMore}
          </Button>
        </footer>
      )}
      <AlertDialog open={confirming} onOpenChange={setConfirming}>
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>{t.app.history.confirmTitle}</AlertDialogTitle>
          </AlertDialogHeader>
          <AlertDialogDescription>
            {t.app.history.confirmBody(connection.name)}
          </AlertDialogDescription>
          <AlertDialogFooter>
            <AlertDialogCancel>{t.common.cancel}</AlertDialogCancel>
            <AlertDialogAction variant="destructive" onClick={() => void clear()}>
              {t.common.clear}
            </AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </>
  );
}

/** The queries saved for a connection, by name. */
function Saved({ connection }: { connection: Connection }) {
  const { id, params } = connection;
  const runnable = useConnections(
    (state) => params.kind !== "redis" && state.links[id]?.status === "connected",
  );
  const list = useSaved((state) => state.lists[id]);
  const t = useMessages();
  const s = t.app.saved;
  const [deleting, setDeleting] = useState<{ id: number; name: string } | null>(null);
  const scroller = useRef<HTMLDivElement>(null);
  const queries = list?.status === "ready" ? list.data : [];

  useEffect(() => void useSaved.getState().load(id), [id]);

  // oxlint-disable-next-line react/incompatible-library
  const virtualizer = useVirtualizer({
    count: queries.length,
    getScrollElement: () => scroller.current,
    estimateSize: () => ROW_HEIGHT,
    overscan: 10,
  });

  const remove = async () => {
    const target = deleting;
    setDeleting(null);
    if (!target) return;
    try {
      await useSaved.getState().remove(id, target.id);
    } catch (failure) {
      toast.error(errorMessage(failure));
    }
  };

  return (
    <>
      <div className="flex items-center gap-1 border-b px-3 py-1">
        <span className="mr-auto truncate text-xs text-muted-foreground">{connection.name}</span>
        <Button
          variant="ghost"
          size="icon-xs"
          aria-label={t.common.reload}
          title={t.common.reload}
          onClick={() => void useSaved.getState().load(id)}
        >
          <RefreshCw />
        </Button>
      </div>
      {list?.status === "failed" && (
        <p className="p-3 text-sm text-destructive select-text">{list.message}</p>
      )}
      {list?.status === "ready" && queries.length === 0 && (
        <p className="p-3 text-sm text-muted-foreground">{s.empty}</p>
      )}
      <div ref={scroller} className="min-h-0 flex-1 overflow-auto">
        <ul className="relative" style={{ height: virtualizer.getTotalSize() }}>
          {virtualizer.getVirtualItems().map(({ index, start }) => {
            const query = queries[index];
            if (!query) return null;
            const { name, statement } = query;
            return (
              <li
                key={query.id}
                className="absolute inset-x-0 top-0 flex items-center gap-1 border-b px-2 hover:bg-muted/50"
                style={{ height: ROW_HEIGHT, transform: `translateY(${start}px)` }}
              >
                <button
                  type="button"
                  title={statement.slice(0, 1000)}
                  disabled={!runnable}
                  onClick={() => void useTabs.getState().newQuery(id, statement, name)}
                  className="flex min-w-0 flex-1 flex-col rounded-md px-1 py-1 text-left outline-none focus-visible:ring-3 focus-visible:ring-ring/50"
                >
                  <span className="w-full truncate text-sm">{name}</span>
                  <span className="w-full truncate font-mono text-xs text-muted-foreground">
                    {statement.slice(0, 200)}
                  </span>
                </button>
                <Button
                  variant="ghost"
                  size="icon-xs"
                  aria-label={s.copy}
                  title={t.common.copy}
                  onClick={() => void copy(statement)}
                >
                  <Copy />
                </Button>
                <Button
                  variant="ghost"
                  size="icon-xs"
                  aria-label={s.delete(name)}
                  title={s.delete(name)}
                  onClick={() => setDeleting({ id: query.id, name })}
                >
                  <Trash2 />
                </Button>
              </li>
            );
          })}
        </ul>
      </div>
      <AlertDialog open={deleting !== null} onOpenChange={(open) => !open && setDeleting(null)}>
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>{s.confirmTitle}</AlertDialogTitle>
          </AlertDialogHeader>
          <AlertDialogDescription>{s.confirmBody(deleting?.name ?? "")}</AlertDialogDescription>
          <AlertDialogFooter>
            <AlertDialogCancel>{t.common.cancel}</AlertDialogCancel>
            <AlertDialogAction variant="destructive" onClick={() => void remove()}>
              {t.common.delete}
            </AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </>
  );
}

/** The statements that ran on the selected connection, newest first, or the saved ones. */
export function HistoryPanel() {
  const connection = useConnections((state) =>
    state.connections.find(({ id }) => id === state.selected),
  );
  const [view, setView] = useState<"recent" | "saved">("recent");
  const t = useMessages();
  // Redis has no saved queries.
  const sql = connection && connection.params.kind !== "redis";

  return (
    <aside
      aria-label={t.app.history.title}
      className="flex w-80 shrink-0 flex-col border-l bg-sidebar"
    >
      <div className="flex items-center border-b px-3 py-1">
        <h2 className="mr-auto text-sm font-medium">{t.app.history.title}</h2>
        {sql && (
          <ToggleGroup
            size="sm"
            aria-label={t.app.history.view}
            value={[view]}
            onValueChange={([next]) => {
              if (next === "recent" || next === "saved") setView(next);
            }}
          >
            <ToggleGroupItem value="recent">{t.app.history.recent}</ToggleGroupItem>
            <ToggleGroupItem value="saved">{t.app.history.saved}</ToggleGroupItem>
          </ToggleGroup>
        )}
        <Button
          variant="ghost"
          size="icon-xs"
          aria-label={t.app.history.close}
          title={t.common.close}
          onClick={() => usePanels.setState({ history: false })}
        >
          <X />
        </Button>
      </div>
      {connection && sql && view === "saved" ? (
        <Saved key={connection.id} connection={connection} />
      ) : connection ? (
        <Entries key={connection.id} connection={connection} />
      ) : (
        <p className="p-3 text-sm text-muted-foreground">{t.app.history.none}</p>
      )}
    </aside>
  );
}
