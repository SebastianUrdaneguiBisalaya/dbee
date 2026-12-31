import { useHotkeyAction } from "@usehotkeys/react";
import { Plus, RefreshCw } from "lucide-react";
import { useEffect } from "react";

import { fullName, Structure } from "#components/schema/structure";
import { PendingChanges } from "#components/tabs/changes";
import { ExportMenu } from "#components/tabs/export";
import { Filters } from "#components/tabs/filters";
import { Grid } from "#components/tabs/grid";
import { ImportButton } from "#components/tabs/import";
import { dialogOpen } from "#lib/actions";
import { Button } from "@dbee/ui/components/button";
import { ToggleGroup, ToggleGroupItem } from "@dbee/ui/components/toggle-group";

import { useConnections } from "../../stores/connections";
import { useMessages } from "../../stores/locale";
import { useTabs, type Tab } from "../../stores/tabs";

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
  const follow = useTabs((state) => state.follow);
  const readOnly = useConnections(
    (state) => state.connections.find(({ id }) => id === tab.connection)?.readOnly ?? true,
  );
  const driver = useConnections(
    (state) => state.connections.find(({ id }) => id === tab.connection)?.params.kind,
  );
  const { id, table, kind, view, session, query, page, pending, loading, error, structure } = tab;
  const t = useMessages();
  const v = t.tabs.view;
  const canEdit = !readOnly && kind === "table" && session !== null && page !== null;
  // dbee keeps the descriptions of SQLite, and MySQL has none for views.
  const canDescribe =
    session !== null &&
    (driver === "sqlite" || (!readOnly && (driver === "postgres" || kind === "table")));
  const details = structure?.status === "ready" ? structure.data : null;

  // The relations make foreign keys and the row numbers links to other rows.
  useEffect(() => {
    if (session && !structure) void describe(id);
  }, [describe, id, session, structure]);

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
          aria-label={v.label}
          value={[view]}
          onValueChange={([next]) => {
            if (next === "data" || next === "structure") show(id, next);
          }}
        >
          <ToggleGroupItem value="data">{v.data}</ToggleGroupItem>
          <ToggleGroupItem value="structure" disabled={!session}>
            {v.structure}
          </ToggleGroupItem>
        </ToggleGroup>
        {canEdit && view === "data" && (
          <Button variant="ghost" size="sm" disabled={loading !== null} onClick={() => addRow(id)}>
            <Plus data-icon="inline-start" />
            {v.addRow}
          </Button>
        )}
        <Button
          variant="ghost"
          size="icon-sm"
          aria-label={v.refresh}
          title={v.refresh}
          onClick={refresh}
        >
          <RefreshCw />
        </Button>
      </div>
      {view === "structure" && structure ? (
        <Structure
          key={id}
          structure={structure}
          retry={() => void describe(id)}
          target={
            canDescribe
              ? {
                  connection: tab.connection,
                  session,
                  table,
                  name: fullName(table),
                  saved: () => void describe(id, true),
                }
              : null
          }
        />
      ) : (
        <>
          <Filters
            tab={tab}
            actions={
              <>
                <ExportMenu
                  id={id}
                  variant="outline"
                  source={session ? { kind: "table", query: { table, ...query } } : null}
                  disabled={loading !== null}
                />
                {canEdit && <ImportButton tab={tab} />}
              </>
            }
          />
          {canEdit && !tab.key && !loading && (
            <p className="border-b px-3 py-1 text-xs text-muted-foreground">{v.noKey}</p>
          )}
          {error && (
            <div className="flex items-center gap-2 border-b px-3 py-2 text-sm">
              <p className="mr-auto text-destructive select-text">{error}</p>
              <Button size="sm" variant="outline" onClick={refresh}>
                {t.common.retry}
              </Button>
            </div>
          )}
          {/* No keys here: the view is mounted again for each tab, and two siblings
              with the same key left stale copies of the rows in the page. */}
          {page ? (
            <Grid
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
              links={
                details
                  ? {
                      outgoing: details.foreignKeys,
                      incoming: details.referencingKeys,
                      follow: (link) => follow(tab.connection, link.table, link.filters),
                    }
                  : undefined
              }
            />
          ) : (
            <div className="flex-1" />
          )}
          <PendingChanges tab={tab} />
        </>
      )}
    </section>
  );
}
