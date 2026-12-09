import type { EditorView } from "@codemirror/view";
import { useHotkeyAction } from "@usehotkeys/react";
import { Play } from "lucide-react";
import { useEffect, useRef, useState } from "react";

import { Editor } from "#components/query/editor";
import { ExportMenu } from "#components/tabs/export";
import { Grid } from "#components/tabs/grid";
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
import {
  ResizableHandle,
  ResizablePanel,
  ResizablePanelGroup,
} from "@dbee/ui/components/resizable";

import {
  cancelOperation,
  metadata as loadMetadata,
  type Destructive,
  type Metadata,
} from "../../ipc";
import { useConnections } from "../../stores/connections";
import { useTabs, type QueryState, type Tab } from "../../stores/tabs";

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

function Results({ tab }: { tab: Tab }) {
  const { page, error } = tab;
  return (
    <div className="flex h-full flex-col">
      {error && <p className="border-b px-3 py-2 text-sm text-destructive select-text">{error}</p>}
      {page && page.columns.length > 0 ? <Grid page={page} /> : <div className="flex-1" />}
    </div>
  );
}

/** An SQL editor over its results, with the controls of its transaction. */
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
      <div className="flex shrink-0 items-center gap-2 border-b px-3 py-1">
        <Button size="sm" disabled={busy} onClick={execute} title="Run the selection or everything">
          <Play data-icon="inline-start" />
          Run
        </Button>
        <ExportMenu
          id={id}
          source={readable ? { kind: "query", sql: ran.sql } : null}
          disabled={busy}
        />
        <div className="ml-auto flex items-center gap-2">
          {transaction === "idle" ? (
            <Button
              variant="ghost"
              size="sm"
              disabled={busy}
              onClick={() => void transact(id, "begin")}
            >
              Begin transaction
            </Button>
          ) : (
            <>
              <Badge variant={transaction === "failed" ? "destructive" : "secondary"}>
                {transactionLabels[transaction]}
              </Badge>
              {transaction === "active" && (
                <Button size="sm" disabled={busy} onClick={() => void transact(id, "commit")}>
                  Commit
                </Button>
              )}
              <Button
                variant="outline"
                size="sm"
                disabled={busy}
                onClick={() => void transact(id, "rollback")}
              >
                Roll back
              </Button>
            </>
          )}
        </div>
      </div>
      <ResizablePanelGroup orientation="vertical" className="min-h-0 flex-1">
        <ResizablePanel defaultSize="40%" minSize="15%">
          <Editor
            initial={editor.sql}
            dialect={dialect}
            metadata={metadata}
            onChange={(sql) => write(id, sql)}
            viewRef={view}
          />
        </ResizablePanel>
        <ResizableHandle />
        <ResizablePanel minSize="20%">
          <Results tab={tab} />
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
