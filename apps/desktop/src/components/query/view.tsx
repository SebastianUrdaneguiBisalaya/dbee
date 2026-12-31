import type { EditorView } from "@codemirror/view";
import { useHotkeyAction } from "@usehotkeys/react";
import {
  ArrowLeft,
  Ban,
  Check,
  Lock,
  PanelBottom,
  PanelTop,
  Play,
  RotateCcw,
  Rows2,
  Timer,
} from "lucide-react";
import { useEffect, useRef, useState } from "react";

import { ConnectionMark } from "#components/connections/mark";
import { Editor } from "#components/query/editor";
import { ParametersDialog } from "#components/query/parameters";
import { SaveQuery } from "#components/query/save";
import { ConfirmScript, ScriptSummary } from "#components/query/script";
import { ExportMenu } from "#components/tabs/export";
import { Grid } from "#components/tabs/grid";
import { TabView } from "#components/tabs/view";
import { dialogOpen } from "#lib/actions";
import { registerEditor } from "#lib/editor";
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
  usePanelRef,
  type PanelSize,
} from "@dbee/ui/components/resizable";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@dbee/ui/components/select";
import { Separator } from "@dbee/ui/components/separator";
import { ToggleGroup, ToggleGroupItem } from "@dbee/ui/components/toggle-group";

import { cancelOperation, statementParameters } from "../../ipc";
import { useConnections } from "../../stores/connections";
import { useMessages } from "../../stores/locale";
import { loadMetadata, useMetadata } from "../../stores/metadata";
import {
  showsStatement,
  tabTitle,
  useTabs,
  type QueryState,
  type Split,
  type Tab,
} from "../../stores/tabs";

type QueryMessages = ReturnType<typeof useMessages>["query"];

const seconds = (value: number, t: QueryMessages) =>
  value === 0 ? t.noLimit : value % 60 === 0 ? `${value / 60}m` : `${value}s`;

const count = new Intl.NumberFormat();

/** How many rows a statement waiting to be confirmed would affect. */
function AffectedRows({ confirm }: { confirm: NonNullable<QueryState["confirm"]> }) {
  const t = useMessages().query;
  const { reason, rows, changed } = confirm;
  // Only updates and deletes are counted.
  if (reason !== "delete" && reason !== "update" && reason !== "updateAll") return null;
  return (
    <div className="text-sm">
      <p className="font-medium">
        {rows === null ? t.affects.unknown : t.affects.rows(rows, count.format(rows))}
      </p>
      {changed && <p className="text-muted-foreground">{t.affects.changed}</p>}
    </div>
  );
}

const limits = [5, 15, 30, 60, 300, 0];

/** How long a statement of the tab may run, the connection's unless changed. */
function TimeoutSelect({ tab, editor }: { tab: Tab; editor: QueryState }) {
  const limit = useTabs((state) => state.limit);
  const saved = useConnections(
    (state) => state.connections.find(({ id }) => id === tab.connection)?.queryTimeoutSeconds,
  );
  const fallback = saved ?? 0;
  const t = useMessages().query;
  const items = [
    { value: "connection", label: t.connectionTimeout(seconds(fallback, t)) },
    ...limits.map((value) => ({ value: String(value), label: seconds(value, t) })),
  ];
  return (
    <Select
      items={items}
      value={editor.timeout === null ? "connection" : String(editor.timeout)}
      onValueChange={(next) => {
        if (next) limit(tab.id, next === "connection" ? null : Number(next));
      }}
    >
      <SelectTrigger size="sm" aria-label={t.timeout} title={t.timeout}>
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

const splits: { value: Split; icon: typeof Rows2 }[] = [
  { value: "editor", icon: PanelTop },
  { value: "both", icon: Rows2 },
  { value: "results", icon: PanelBottom },
];

/** Shows the editor, the rows or both. One of them is always pressed. */
function SplitControl({ id, split }: { id: string; split: Split }) {
  const arrange = useTabs((state) => state.arrange);
  const t = useMessages().query.split;
  return (
    <ToggleGroup
      size="sm"
      variant="outline"
      aria-label={t.label}
      value={[split]}
      onValueChange={([next]) => {
        if (next === "both" || next === "editor" || next === "results") {
          arrange(id, { split: next });
        }
      }}
    >
      {splits.map(({ value, icon: Icon }) => (
        <ToggleGroupItem key={value} value={value} aria-label={t[value]} title={t[value]}>
          <Icon />
        </ToggleGroupItem>
      ))}
    </ToggleGroup>
  );
}

// The other side, so a hidden one comes back instead of leaving nothing.
const toggled = (split: Split, side: "editor" | "results"): Split => {
  if (split === "both") return side === "editor" ? "results" : "editor";
  return "both";
};

function Results({ tab }: { tab: Tab }) {
  const load = useTabs((state) => state.load);
  const { page, error, table, loading } = tab;
  const t = useMessages().query;
  return (
    <div className="flex h-full flex-col">
      {table && (
        <div className="flex shrink-0 items-center gap-2 border-b px-3 py-1">
          <span className="mr-auto text-xs text-muted-foreground">{t.statementRows}</span>
          <Button
            variant="ghost"
            size="sm"
            disabled={loading !== null}
            onClick={() => void load(tab.id, 0)}
          >
            <ArrowLeft data-icon="inline-start" />
            {t.back(table.name)}
          </Button>
        </div>
      )}
      {tab.editor.script && <ScriptSummary script={tab.editor.script} tab={tab} />}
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
  const arrange = useTabs((state) => state.arrange);
  const top = usePanelRef();
  const bottom = usePanelRef();
  const dialect = useConnections((state) => {
    const kind = state.connections.find(({ id }) => id === tab.connection)?.params.kind;
    return kind === "sqlite" || kind === "mysql" ? kind : "postgres";
  });
  const metadata = useMetadata((state) => state.entries[tab.connection]?.metadata ?? null);
  const view = useRef<EditorView>(null);
  const container = useRef<HTMLElement>(null);
  const { id, session, loading } = tab;
  const { transaction, confirm, version, ran, rowsAffected, split, editorSize } = editor;
  // Only a result with rows can be read again into a file; an export does not
  // take the values of parameters.
  const readable =
    ran &&
    Object.keys(ran.parameters).length === 0 &&
    rowsAffected === null &&
    (tab.page?.columns.length ?? 0) > 0;
  // A statement whose parameters are being asked for.
  const [asking, setAsking] = useState<{ sql: string; names: string[] } | null>(null);
  const busy = loading !== null;
  const statement = showsStatement(tab);
  const t = useMessages();
  const q = t.query;

  // Shared by the tabs of the connection; read again after a statement that may have changed the names.
  useEffect(() => {
    if (session) void loadMetadata(tab.connection, id, session, version);
  }, [tab.connection, id, session, version]);

  // The chat next to the tabs reads it and adds to it. It exists by now, since
  // the effects of a child run first.
  useEffect(() => (view.current ? registerEditor(id, view.current) : undefined), [id]);

  // The selection, or everything if there is none.
  const execute = () => {
    const state = view.current?.state;
    if (!state) return;
    const { from, to } = state.selection.main;
    // A hidden editor shows no selection, so everything runs.
    const whole = from === to || split === "results";
    const sql = whole ? state.doc.toString() : state.sliceDoc(from, to);
    if (!sql.trim() || busy) return;
    statementParameters(dialect, sql).then(
      (names) => (names.length > 0 ? setAsking({ sql, names }) : void run(id, sql, 0, false)),
      // Reading the names cannot fail on valid input; the database reports the rest.
      () => void run(id, sql, 0, false),
    );
  };
  useHotkeyAction("run", execute, {
    element: container,
    ignoreInputs: false,
    preventDefault: true,
  });
  const shortcut = { enabled: () => !dialogOpen(), ignoreInputs: false, preventDefault: true };
  useHotkeyAction("toggleEditor", () => arrange(id, { split: toggled(split, "editor") }), shortcut);
  useHotkeyAction(
    "toggleResults",
    () => arrange(id, { split: toggled(split, "results") }),
    shortcut,
  );

  // The panels follow the control, the shortcuts and a run.
  useEffect(() => {
    if (split === "results") top.current?.collapse();
    else top.current?.expand();
    if (split === "editor") bottom.current?.collapse();
    else bottom.current?.expand();
  }, [split, top, bottom]);

  // And the control follows a panel dragged to the edge.
  const resized = (side: "editor" | "results") => (size: PanelSize) => {
    const collapsed = size.asPercentage === 0;
    if (side === "editor" && !collapsed && split === "both") {
      arrange(id, { editorSize: size.asPercentage });
    }
    const other = side === "editor" ? bottom : top;
    let next: Split = "both";
    if (collapsed) next = side === "editor" ? "results" : "editor";
    else if (other.current?.isCollapsed()) next = side;
    if (next !== split) arrange(id, { split: next });
  };

  return (
    <section
      ref={container}
      aria-label={tabTitle(tab, t.tabs.queryTitle)}
      className="flex min-h-0 flex-1 flex-col"
    >
      <div className="flex shrink-0 flex-wrap items-center gap-2 border-b px-3 py-1.5">
        <Button size="sm" disabled={busy} onClick={execute} title={q.runHint}>
          <Play data-icon="inline-start" />
          {q.run}
          <Kbd className="bg-transparent text-current">{keysOf("run")}</Kbd>
        </Button>
        <Button
          variant="outline"
          size="sm"
          disabled={!busy || tab.exporting}
          onClick={() => loading && void cancelOperation(loading)}
        >
          <Ban data-icon="inline-start" />
          {t.common.cancel}
        </Button>
        <Separator orientation="vertical" className="h-4" />
        <Button
          variant="ghost"
          size="sm"
          disabled={busy || transaction !== "idle"}
          onClick={() => void transact(id, "begin")}
        >
          <Lock data-icon="inline-start" />
          {q.begin}
        </Button>
        <Button
          variant="ghost"
          size="sm"
          disabled={busy || transaction !== "active"}
          onClick={() => void transact(id, "commit")}
        >
          <Check data-icon="inline-start" />
          {q.commit}
        </Button>
        <Button
          variant="ghost"
          size="sm"
          disabled={busy || transaction === "idle"}
          onClick={() => void transact(id, "rollback")}
        >
          <RotateCcw data-icon="inline-start" />
          {q.rollback}
        </Button>
        {transaction !== "idle" && (
          <Badge variant={transaction === "failed" ? "destructive" : "secondary"}>
            <span
              aria-hidden
              className={`size-1.5 rounded-full ${transaction === "failed" ? "bg-destructive" : "bg-primary"}`}
            />
            {q.transaction[transaction]}
          </Badge>
        )}
        <TimeoutSelect tab={tab} editor={editor} />
        <SaveQuery tab={tab} editor={editor} container={container} />
        <div className="ml-auto flex items-center gap-2">
          {statement && (
            <ExportMenu
              id={id}
              source={readable ? { kind: "query", sql: ran.sql } : null}
              disabled={busy}
            />
          )}
          <SplitControl id={id} split={split} />
        </div>
      </div>
      <ResizablePanelGroup
        orientation="vertical"
        className="min-h-0 flex-1"
        defaultLayout={{
          editor: split === "results" ? 0 : split === "editor" ? 100 : editorSize,
          results: split === "editor" ? 0 : split === "results" ? 100 : 100 - editorSize,
        }}
      >
        {/* Double-clicking the handle goes back to these sizes. */}
        <ResizablePanel
          id="editor"
          panelRef={top}
          defaultSize={tab.table ? "25%" : "40%"}
          minSize="10%"
          collapsible
          onResize={resized("editor")}
        >
          <Editor
            initial={editor.sql}
            dialect={dialect}
            metadata={metadata}
            onChange={(sql) => write(id, sql)}
            viewRef={view}
          />
        </ResizablePanel>
        <ResizableHandle withHandle />
        <ResizablePanel
          id="results"
          panelRef={bottom}
          minSize="15%"
          collapsible
          onResize={resized("results")}
          className="flex flex-col"
        >
          {statement ? <Results tab={tab} /> : <TabView tab={tab} />}
        </ResizablePanel>
      </ResizablePanelGroup>
      {asking && (
        <ParametersDialog
          names={asking.names}
          initial={editor.values}
          onCancel={() => setAsking(null)}
          onRun={(values) => {
            setAsking(null);
            void run(id, asking.sql, 0, false, values);
          }}
        />
      )}
      {confirm && (
        <AlertDialog open onOpenChange={(open) => !open && useTabs.getState().dismiss(id)}>
          <AlertDialogContent>
            <AlertDialogHeader>
              <AlertDialogTitle>{q.confirmTitle}</AlertDialogTitle>
            </AlertDialogHeader>
            <ConnectionMark id={tab.connection} />
            <AlertDialogDescription>{q.destroys[confirm.reason]}</AlertDialogDescription>
            <AffectedRows confirm={confirm} />
            <pre className="max-h-40 overflow-auto rounded-lg bg-muted p-2 text-xs whitespace-pre-wrap select-text">
              {confirm.sql}
            </pre>
            <AlertDialogFooter>
              <AlertDialogCancel>{t.common.cancel}</AlertDialogCancel>
              <AlertDialogAction
                variant="destructive"
                onClick={() => void run(id, confirm.sql, 0, true, confirm.parameters, confirm.rows)}
              >
                {q.run}
              </AlertDialogAction>
            </AlertDialogFooter>
          </AlertDialogContent>
        </AlertDialog>
      )}
      {editor.confirmScript && <ConfirmScript tab={tab} confirm={editor.confirmScript} />}
    </section>
  );
}
