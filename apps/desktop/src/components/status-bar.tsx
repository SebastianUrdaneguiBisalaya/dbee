import {
  ChevronLeft,
  ChevronRight,
  ChevronsLeft,
  ChevronsRight,
  History,
  Lock,
} from "lucide-react";

import { SchemaPicker } from "#components/schema/picker";
import { Button } from "@dbee/ui/components/button";
import { Label } from "@dbee/ui/components/label";
import { Separator } from "@dbee/ui/components/separator";
import { Spinner } from "@dbee/ui/components/spinner";
import { Switch } from "@dbee/ui/components/switch";

import { cancelOperation } from "../ipc";
import { useConnections } from "../stores/connections";
import { useMessages } from "../stores/locale";
import { toggleHistory, usePanels } from "../stores/panels";
import { activeTab, PAGE_SIZE, showsStatement, useTabs, type Tab } from "../stores/tabs";

const count = new Intl.NumberFormat();

type StatusMessages = ReturnType<typeof useMessages>["app"]["status"];

/** What the active tab shows: rows and time, or rows affected by a write. */
function summary({ page, editor }: Tab, t: StatusMessages) {
  if (!page) return null;
  const affected = editor.rowsAffected;
  const rows =
    affected === null || affected === undefined
      ? t.rows(page.rows.length, count.format(page.rows.length))
      : t.affected(affected, count.format(affected));
  return page.durationMs === null ? rows : `${rows} · ${count.format(page.durationMs)} ms`;
}

/** First, previous, the page number, next and last page of the active tab. */
function Pagination({ tab }: { tab: Tab }) {
  const load = useTabs((state) => state.load);
  const run = useTabs((state) => state.run);
  const { id, page, loading, total, editor } = tab;
  const offset = page?.offset ?? 0;
  const busy = loading !== null;
  // A query tab asks for its statement again; a table tab for its rows.
  const go = (next: number) => {
    if (editor.ran) {
      const { sql, confirmed, parameters } = editor.ran;
      void run(id, sql, next, confirmed, parameters);
    } else if (tab.table) void load(id, next);
  };
  const current = Math.floor(offset / PAGE_SIZE) + 1;
  const pages = total === null ? null : Math.max(1, Math.ceil(total / PAGE_SIZE));
  const last = pages === null ? null : (pages - 1) * PAGE_SIZE;
  const t = useMessages().app.status;

  return (
    <div className="flex items-center gap-1">
      <Button
        variant="ghost"
        size="icon-xs"
        aria-label={t.first}
        title={t.first}
        disabled={busy || offset === 0}
        onClick={() => go(0)}
      >
        <ChevronsLeft />
      </Button>
      <Button
        variant="ghost"
        size="icon-xs"
        aria-label={t.previous}
        title={t.previous}
        disabled={busy || offset === 0}
        onClick={() => go(Math.max(0, offset - PAGE_SIZE))}
      >
        <ChevronLeft />
      </Button>
      <span className="min-w-12 text-center tabular-nums">
        {pages === null ? current : `${current} / ${pages}`}
      </span>
      <Button
        variant="ghost"
        size="icon-xs"
        aria-label={t.next}
        title={t.next}
        disabled={busy || !page?.hasMore}
        onClick={() => go(offset + PAGE_SIZE)}
      >
        <ChevronRight />
      </Button>
      <Button
        variant="ghost"
        size="icon-xs"
        aria-label={t.last}
        title={t.last}
        disabled={busy || last === null || offset >= last}
        onClick={() => last !== null && go(last)}
      >
        <ChevronsRight />
      </Button>
    </div>
  );
}

/** One bar under the workspace: connection security, the result of the active tab and panels. */
export function StatusBar() {
  const connection = useConnections((state) =>
    state.connections.find(({ id }) => id === state.selected),
  );
  const tab = useTabs((state) => connection && activeTab(state, connection.id));
  const history = usePanels((state) => state.history);
  const t = useMessages();
  const params = connection?.params;
  // "Prefer" may end up unencrypted, so it is not claimed.
  const encrypted =
    ((params?.kind === "postgres" || params?.kind === "mysql") &&
      (params.tls === "require" || params.tls === "verify-full")) ||
    (params?.kind === "redis" && params.tls);
  const result = tab && summary(tab, t.app.status);

  return (
    <footer className="flex h-9 shrink-0 items-center gap-3 border-t bg-sidebar px-3 text-xs text-muted-foreground">
      {encrypted && (
        <span className="flex items-center gap-1">
          <Lock className="size-3" />
          TLS
        </span>
      )}
      {connection?.ssh && <span>SSH {connection.ssh.host}</span>}
      {result && (
        <>
          {(encrypted || connection?.ssh) && <Separator orientation="vertical" className="h-4" />}
          <span className="tabular-nums">{result}</span>
        </>
      )}
      {tab?.loading && (
        <>
          <Spinner />
          <Button
            variant="outline"
            size="xs"
            onClick={() => tab.loading && void cancelOperation(tab.loading)}
          >
            {t.common.cancel}
          </Button>
        </>
      )}
      <div className="flex flex-1 justify-center">
        {tab?.page &&
          tab.page.columns.length > 0 &&
          (showsStatement(tab) || tab.view === "data") && <Pagination tab={tab} />}
      </div>
      {connection?.params.kind === "postgres" && <SchemaPicker connection={connection.id} />}
      <Label className="gap-1.5 text-xs font-normal text-muted-foreground">
        <History className="size-3.5" />
        {t.app.status.history}
        <Switch size="sm" checked={history} onCheckedChange={toggleHistory} />
      </Label>
    </footer>
  );
}
