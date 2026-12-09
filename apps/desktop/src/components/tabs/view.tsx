import { useHotkeyAction } from "@usehotkeys/react";
import { ChevronLeft, ChevronRight, Plus, RefreshCw } from "lucide-react";

import { fullName, Structure } from "#components/schema/structure";
import { PendingChanges } from "#components/tabs/changes";
import { ExportMenu } from "#components/tabs/export";
import { Filters } from "#components/tabs/filters";
import { Grid } from "#components/tabs/grid";
import { ImportButton } from "#components/tabs/import";
import { dialogOpen } from "#lib/actions";
import { Button } from "@dbee/ui/components/button";
import { Spinner } from "@dbee/ui/components/spinner";
import { ToggleGroup, ToggleGroupItem } from "@dbee/ui/components/toggle-group";

import { cancelOperation } from "../../ipc";
import { useConnections } from "../../stores/connections";
import { PAGE_SIZE, useTabs, type Tab } from "../../stores/tabs";

function Pagination({ tab }: { tab: Tab }) {
  const load = useTabs((state) => state.load);
  const { id, page, loading } = tab;
  const offset = page?.offset ?? 0;
  const count = page?.rows.length ?? 0;

  return (
    <footer className="flex shrink-0 items-center gap-2 border-t px-3 py-1 text-xs text-muted-foreground">
      <span>{count > 0 ? `Rows ${offset + 1}–${offset + count}` : "No rows"}</span>
      {loading && (
        <>
          <Spinner />
          <Button variant="outline" size="xs" onClick={() => void cancelOperation(loading)}>
            Cancel
          </Button>
        </>
      )}
      <Button
        variant="ghost"
        size="icon-xs"
        className="ml-auto"
        aria-label="Previous page"
        title="Previous page"
        disabled={loading !== null || offset === 0}
        onClick={() => void load(id, Math.max(0, offset - PAGE_SIZE))}
      >
        <ChevronLeft />
      </Button>
      <Button
        variant="ghost"
        size="icon-xs"
        aria-label="Next page"
        title="Next page"
        disabled={loading !== null || !page?.hasMore}
        onClick={() => void load(id, offset + PAGE_SIZE)}
      >
        <ChevronRight />
      </Button>
    </footer>
  );
}

/** The rows or the structure of the table of a tab. */
export function TabView({ tab }: { tab: Tab }) {
  const load = useTabs((state) => state.load);
  const show = useTabs((state) => state.show);
  const describe = useTabs((state) => state.describe);
  const toggleSort = useTabs((state) => state.toggleSort);
  const setCell = useTabs((state) => state.setCell);
  const toggleDelete = useTabs((state) => state.toggleDelete);
  const addRow = useTabs((state) => state.addRow);
  const attachFile = useTabs((state) => state.attachFile);
  const readOnly = useConnections(
    (state) => state.connections.find(({ id }) => id === tab.connection)?.readOnly ?? true,
  );
  const { id, table, kind, view, session, query, page, pending, loading, error, structure } = tab;
  const canEdit = !readOnly && kind === "table" && session !== null && page !== null;

  const refresh = () => {
    if (view === "structure") void describe(id);
    else void load(id, page?.offset ?? 0);
  };
  useHotkeyAction("reload", refresh, {
    enabled: () => !dialogOpen(),
    ignoreInputs: false,
    preventDefault: true,
    // Over the one that only keeps the webview from reloading.
    priority: 1,
  });

  if (!table) return null;

  return (
    <section aria-label={fullName(table)} className="flex min-h-0 flex-1 flex-col">
      <div className="flex shrink-0 items-center gap-2 border-b px-3 py-1">
        <h1 className="mr-auto truncate text-sm font-medium select-text">{fullName(table)}</h1>
        <ToggleGroup
          size="sm"
          aria-label="View"
          value={[view]}
          onValueChange={([next]) => {
            if (next === "data" || next === "structure") show(id, next);
          }}
        >
          <ToggleGroupItem value="data">Data</ToggleGroupItem>
          <ToggleGroupItem value="structure" disabled={!session}>
            Structure
          </ToggleGroupItem>
        </ToggleGroup>
        {view === "data" && (
          <ExportMenu
            id={id}
            source={session ? { kind: "table", query: { table, ...query } } : null}
            disabled={loading !== null}
          />
        )}
        {canEdit && view === "data" && <ImportButton tab={tab} />}
        {canEdit && view === "data" && (
          <Button variant="ghost" size="sm" disabled={loading !== null} onClick={() => addRow(id)}>
            <Plus data-icon="inline-start" />
            Add row
          </Button>
        )}
        <Button
          variant="ghost"
          size="icon-sm"
          aria-label="Refresh"
          title="Refresh"
          onClick={refresh}
        >
          <RefreshCw />
        </Button>
      </div>
      {view === "structure" && structure ? (
        <Structure key={id} structure={structure} retry={() => void describe(id)} />
      ) : (
        <>
          <Filters tab={tab} />
          {canEdit && !tab.key && !loading && (
            <p className="border-b px-3 py-1 text-xs text-muted-foreground">
              Without a primary key or unique index, rows can only be added.
            </p>
          )}
          {error && (
            <div className="flex items-center gap-2 border-b px-3 py-2 text-sm">
              <p className="mr-auto text-destructive select-text">{error}</p>
              <Button size="sm" variant="outline" onClick={refresh}>
                Retry
              </Button>
            </div>
          )}
          {page ? (
            <Grid
              key={id}
              page={page}
              sort={query.sort}
              onSort={(column, additive) => toggleSort(id, column, additive)}
              editing={
                canEdit
                  ? {
                      pending,
                      identified: tab.key !== null,
                      setCell: (row, column, value) => setCell(id, row, column, value),
                      toggleDelete: (row) => toggleDelete(id, row),
                      attachFile: (row, column) => void attachFile(id, row, column),
                    }
                  : undefined
              }
            />
          ) : (
            <div className="flex-1" />
          )}
          <PendingChanges key={id} tab={tab} />
          <Pagination tab={tab} />
        </>
      )}
    </section>
  );
}
