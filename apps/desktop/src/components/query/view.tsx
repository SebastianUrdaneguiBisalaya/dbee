import type { EditorView } from "@codemirror/view";
import { useHotkeyAction } from "@usehotkeys/react";
import { ArrowLeft, Ban, Check, Lock, Play, RotateCcw, Timer } from "lucide-react";
import { useEffect, useRef, useState } from "react";

import { Editor } from "#components/query/editor";
import { ExportMenu } from "#components/tabs/export";
import { Grid } from "#components/tabs/grid";
import { TabView } from "#components/tabs/view";
import { keysOf } from "#lib/shortcuts";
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
import { Badge } from "@dbee/ui/components/badge";
import { Button } from "@dbee/ui/components/button";
import { Kbd } from "@dbee/ui/components/kbd";
import {
  ResizableHandle,
  ResizablePanel,
  ResizablePanelGroup,
} from "@dbee/ui/components/resizable";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@dbee/ui/components/select";
import { Separator } from "@dbee/ui/components/separator";

import {
  cancelOperation,
  metadata as loadMetadata,
  type Destructive,
  type Metadata,
} from "../../ipc";
import { useConnections } from "../../stores/connections";
import { showsStatement, useTabs, type QueryState, type Tab } from "../../stores/tabs";

const destroys: Record<Destructive, string> = {
  delete: "It removes rows.",
  drop: "It removes a table or another object.",
  truncate: "It empties a table.",
  updateAll: "It updates every row, because it has no WHERE.",
  alterDrop: "It removes part of an object.",
  replace: "It replaces existing rows.",
  script: "It has several statements, which are not checked one by one.",
  server: "It affects the server.",
};

const transactionLabels = { active: "In transaction", failed: "Transaction failed" };

const seconds = (value: number) =>
  value === 0 ? "No limit" : value % 60 === 0 ? `${value / 60}m` : `${value}s`;

const limits = [5, 15, 30, 60, 300, 0];

/** How long a statement of the tab may run, the connection's unless changed. */
function TimeoutSelect({ tab, editor }: { tab: Tab; editor: QueryState }) {
  const limit = useTabs((state) => state.limit);
  const saved = useConnections(
    (state) => state.connections.find(({ id }) => id === tab.connection)?.queryTimeoutSeconds,
  );
  const fallback = saved ?? 0;
  const items = [
    { value: "connection", label: `${seconds(fallback)} (connection)` },
    ...limits.map((value) => ({ value: String(value), label: seconds(value) })),
  ];
  return (
    <Select
      items={items}
      value={editor.timeout === null ? "connection" : String(editor.timeout)}
      onValueChange={(next) => {
        if (next) limit(tab.id, next === "connection" ? null : Number(next));
      }}
    >
      <SelectTrigger size="sm" aria-label="Statement timeout" title="Statement timeout">
        <Timer />
        <SelectValue />
      </SelectTrigger>
      <SelectContent>
        {items.map(({ value, label }) => (
          <SelectItem key={value} value={value}>
            {label}
          </SelectItem>
        ))}
      </SelectContent>
    </Select>
  );
}

function Results({ tab }: { tab: Tab }) {
  const load = useTabs((state) => state.load);
  const { page, error, table, loading } = tab;
  return (
    <div className="flex h-full flex-col">
      {table && (
        <div className="flex shrink-0 items-center gap-2 border-b px-3 py-1">
          <span className="mr-auto text-xs text-muted-foreground">Rows of the statement</span>
          <Button
            variant="ghost"
            size="sm"
            disabled={loading !== null}
            onClick={() => void load(tab.id, 0)}
          >
            <ArrowLeft data-icon="inline-start" />
            Back to {table.name}
          </Button>
        </div>
      )}
      {error && <p className="border-b px-3 py-2 text-sm text-destructive select-text">{error}</p>}
      {page && page.columns.length > 0 ? <Grid page={page} /> : <div className="flex-1" />}
    </div>
  );
}

/**
 * A tab: an SQL editor with the controls of its transaction, over the rows of
 * its table or of the last statement.
 */
export function QueryView({ tab, editor }: { tab: Tab; editor: QueryState }) {
  const run = useTabs((state) => state.run);
  const write = useTabs((state) => state.write);
  const transact = useTabs((state) => state.transact);
  const dialect = useConnections((state) =>
    state.connections.find(({ id }) => id === tab.connection)?.params.kind === "sqlite"
      ? "sqlite"
      : "postgres",
  );
  const [metadata, setMetadata] = useState<Metadata | null>(null);
  const view = useRef<EditorView>(null);
  const container = useRef<HTMLElement>(null);
  const { id, session, loading } = tab;
  const { transaction, confirm, version, ran, rowsAffected } = editor;
  // Only a result with rows can be read again into a file.
  const readable = ran && rowsAffected === null && (tab.page?.columns.length ?? 0) > 0;
  const busy = loading !== null;
  const statement = showsStatement(tab);

  // Read again after a statement that may have changed the names.
  useEffect(() => {
    if (!session) return;
    const operation = crypto.randomUUID();
    loadMetadata({ operation, session, refresh: version > 0 })
      .then(setMetadata)
      // The editor works without completion.
      .catch(console.warn);
    return () => void cancelOperation(operation);
  }, [session, version]);

  // The selection, or everything if there is none.
  const execute = () => {
    const state = view.current?.state;
    if (!state) return;
    const { from, to } = state.selection.main;
    const sql = from === to ? state.doc.toString() : state.sliceDoc(from, to);
    if (sql.trim()) void run(id, sql, 0, false);
  };
  useHotkeyAction("run", execute, {
    element: container,
    ignoreInputs: false,
    preventDefault: true,
  });

  return (
    <section ref={container} aria-label={editor.title} className="flex min-h-0 flex-1 flex-col">
      <div className="flex shrink-0 flex-wrap items-center gap-2 border-b px-3 py-1.5">
        <Button size="sm" disabled={busy} onClick={execute} title="Run the selection or everything">
          <Play data-icon="inline-start" />
          Run
          <Kbd className="bg-transparent text-current">{keysOf("run")}</Kbd>
        </Button>
        <Button
          variant="outline"
          size="sm"
          disabled={!busy || tab.exporting}
          onClick={() => loading && void cancelOperation(loading)}
        >
          <Ban data-icon="inline-start" />
          Cancel
        </Button>
        <Separator orientation="vertical" className="h-4" />
        <Button
          variant="ghost"
          size="sm"
          disabled={busy || transaction !== "idle"}
          onClick={() => void transact(id, "begin")}
        >
          <Lock data-icon="inline-start" />
          Begin
        </Button>
        <Button
          variant="ghost"
          size="sm"
          disabled={busy || transaction !== "active"}
          onClick={() => void transact(id, "commit")}
        >
          <Check data-icon="inline-start" />
          Commit
        </Button>
        <Button
          variant="ghost"
          size="sm"
          disabled={busy || transaction === "idle"}
          onClick={() => void transact(id, "rollback")}
        >
          <RotateCcw data-icon="inline-start" />
          Rollback
        </Button>
        {transaction !== "idle" && (
          <Badge variant={transaction === "failed" ? "destructive" : "secondary"}>
            <span
              aria-hidden
              className={`size-1.5 rounded-full ${transaction === "failed" ? "bg-destructive" : "bg-primary"}`}
            />
            {transactionLabels[transaction]}
          </Badge>
        )}
        <TimeoutSelect tab={tab} editor={editor} />
        {statement && (
          <div className="ml-auto">
            <ExportMenu
              id={id}
              source={readable ? { kind: "query", sql: ran.sql } : null}
              disabled={busy}
            />
          </div>
        )}
      </div>
      <ResizablePanelGroup orientation="vertical" className="min-h-0 flex-1">
        {/* A table tab opens on its rows, so its editor starts smaller. */}
        <ResizablePanel defaultSize={tab.table ? "25%" : "40%"} minSize="10%">
          <Editor
            initial={editor.sql}
            dialect={dialect}
            metadata={metadata}
            onChange={(sql) => write(id, sql)}
            viewRef={view}
          />
        </ResizablePanel>
        <ResizableHandle />
        <ResizablePanel minSize="20%" className="flex flex-col">
          {statement ? <Results tab={tab} /> : <TabView tab={tab} />}
        </ResizablePanel>
      </ResizablePanelGroup>
      {confirm && (
        <AlertDialog open onOpenChange={(open) => !open && useTabs.getState().dismiss(id)}>
          <AlertDialogContent>
            <AlertDialogHeader>
              <AlertDialogTitle>Run this statement?</AlertDialogTitle>
            </AlertDialogHeader>
            <AlertDialogDescription>{destroys[confirm.reason]}</AlertDialogDescription>
            <pre className="max-h-40 overflow-auto rounded-lg bg-muted p-2 text-xs whitespace-pre-wrap select-text">
              {confirm.sql}
            </pre>
            <AlertDialogFooter>
              <AlertDialogCancel>Cancel</AlertDialogCancel>
              <AlertDialogAction
                variant="destructive"
                onClick={() => void run(id, confirm.sql, 0, true)}
              >
                Run
              </AlertDialogAction>
            </AlertDialogFooter>
          </AlertDialogContent>
        </AlertDialog>
      )}
    </section>
  );
}
