import { useVirtualizer } from "@tanstack/react-virtual";
import { Check, CircleDashed, Minus, X } from "lucide-react";
import { useEffect, useRef } from "react";

import { ConnectionMark } from "#components/connections/mark";
import { Spinner } from "#components/spinner";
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

import { useMessages } from "../../stores/locale";
import { useTabs, type QueryState, type Script, type Tab } from "../../stores/tabs";

const ROW_HEIGHT = 28;

const number = new Intl.NumberFormat();

// A file written into a statement would freeze the list.
const shorten = (sql: string, length: number) =>
  sql.length > length ? `${sql.slice(0, length)}…` : sql;

type Status = "done" | "running" | "failed" | "waiting" | "skipped";

const statusOf = ({ runs, failure }: Script, index: number, busy: boolean): Status => {
  if (index < runs.length) return "done";
  if (failure) return index === failure.index ? "failed" : "skipped";
  if (!busy) return "skipped";
  return index === runs.length ? "running" : "waiting";
};

function StatusIcon({ status, label }: { status: Status; label: string }) {
  return (
    <span title={label} className="flex size-4 items-center">
      <span className="sr-only">{label}</span>
      {status === "done" && <Check className="size-3.5 text-primary" />}
      {status === "running" && <Spinner />}
      {status === "failed" && <X className="size-3.5 text-destructive" />}
      {status === "waiting" && <CircleDashed className="size-3.5 text-muted-foreground" />}
      {status === "skipped" && <Minus className="size-3.5 text-muted-foreground" />}
    </span>
  );
}

/** What happened to each statement of the last script, and what is left to do. */
export function ScriptSummary({ script, tab }: { script: Script; tab: Tab }) {
  const { statements, runs, failure, shown } = script;
  const busy = tab.loading !== null;
  const failed = failure?.index;
  const scroller = useRef<HTMLElement>(null);
  const s = useMessages().query.script;

  // The React Compiler is not used, so nothing memoizes what it returns.
  // oxlint-disable-next-line react/incompatible-library
  const virtualizer = useVirtualizer({
    count: statements.length,
    getScrollElement: () => scroller.current,
    estimateSize: () => ROW_HEIGHT,
    overscan: 10,
  });
  useEffect(() => {
    if (failed !== undefined) virtualizer.scrollToIndex(failed, { align: "center" });
  }, [failed, virtualizer]);

  const after = failure ? statements.length - failure.index - 1 : 0;
  return (
    <div className="flex max-h-1/2 shrink-0 flex-col border-b text-xs">
      <output className="block shrink-0 px-3 py-1.5 select-text">
        {failure ? (
          <>
            <span className="block max-h-24 overflow-auto text-sm text-destructive">
              <span className="font-medium">{s.failed(failure.index + 1, statements.length)}:</span>{" "}
              {failure.message}
            </span>
            <span className="block text-muted-foreground">
              {s.ranBefore(runs.length)} {after > 0 && s.notRun(after)}{" "}
              {/* Unknown until the database is asked. */}
              {!busy && s.transaction[tab.editor.transaction]}
            </span>
          </>
        ) : (
          <span className="block text-muted-foreground tabular-nums">
            {s.progress(runs.length, statements.length)}
          </span>
        )}
      </output>
      <section
        ref={scroller}
        aria-label={s.label}
        // Scrolls with the keyboard.
        // oxlint-disable-next-line jsx-a11y/no-noninteractive-tabindex
        tabIndex={0}
        className="max-h-36 min-h-0 overflow-auto border-t outline-none focus-visible:ring-2 focus-visible:ring-ring/50 focus-visible:ring-inset"
      >
        <ol className="relative" style={{ height: virtualizer.getTotalSize() }}>
          {virtualizer.getVirtualItems().map(({ index, start }) => {
            const sql = statements[index] ?? "";
            const run = runs[index];
            const status = statusOf(script, index, busy);
            return (
              <li
                key={index}
                className="absolute inset-x-0 top-0 flex items-center gap-2 px-3"
                style={{ height: ROW_HEIGHT, transform: `translateY(${start}px)` }}
              >
                <StatusIcon status={status} label={s.status[status]} />
                <span className="text-muted-foreground tabular-nums">{index + 1}</span>
                <span className="min-w-0 flex-1 truncate font-mono" title={shorten(sql, 1000)}>
                  {shorten(sql, 200)}
                </span>
                {index === shown && <Badge variant="secondary">{s.shown}</Badge>}
                {run && (
                  <span className="shrink-0 text-muted-foreground tabular-nums">
                    {run.rowsAffected !== null &&
                      `${s.affected(run.rowsAffected, number.format(run.rowsAffected))} · `}
                    {number.format(run.durationMs)} ms
                  </span>
                )}
              </li>
            );
          })}
        </ol>
      </section>
    </div>
  );
}

// Mounted with the dialog, so the list can measure its container.
function DestructiveList({
  statements,
}: {
  statements: NonNullable<QueryState["confirmScript"]>["statements"];
}) {
  const scroller = useRef<HTMLElement>(null);
  const q = useMessages().query;
  // oxlint-disable-next-line react/incompatible-library
  const virtualizer = useVirtualizer({
    count: statements.length,
    getScrollElement: () => scroller.current,
    estimateSize: () => 64,
    overscan: 5,
  });
  return (
    <section
      ref={scroller}
      aria-label={q.script.label}
      // Scrolls with the keyboard.
      // oxlint-disable-next-line jsx-a11y/no-noninteractive-tabindex
      tabIndex={0}
      className="max-h-64 overflow-auto rounded-lg bg-muted text-xs outline-none select-text focus-visible:ring-3 focus-visible:ring-ring/50"
    >
      <ol className="relative" style={{ height: virtualizer.getTotalSize() }}>
        {virtualizer.getVirtualItems().map(({ index, start }) => {
          const statement = statements[index];
          if (!statement) return null;
          return (
            <li
              key={index}
              ref={virtualizer.measureElement}
              data-index={index}
              className="absolute inset-x-0 top-0 flex flex-col gap-1 p-2"
              style={{ transform: `translateY(${start}px)` }}
            >
              <span className="font-medium">
                {statement.index + 1}. {q.destroys[statement.reason]}
              </span>
              <pre className="font-mono break-all whitespace-pre-wrap">
                {shorten(statement.sql, 2000)}
              </pre>
            </li>
          );
        })}
      </ol>
    </section>
  );
}

/** Asks once for every statement of a script that destroys something. */
export function ConfirmScript({
  tab,
  confirm,
}: {
  tab: Tab;
  confirm: NonNullable<QueryState["confirmScript"]>;
}) {
  const run = useTabs((state) => state.run);
  const dismiss = useTabs((state) => state.dismiss);
  const t = useMessages();
  const s = t.query.script;
  const { sql, statements, parameters } = confirm;
  return (
    <AlertDialog open onOpenChange={(open) => !open && dismiss(tab.id)}>
      <AlertDialogContent className="data-[size=default]:sm:max-w-lg">
        <AlertDialogHeader>
          <AlertDialogTitle>{s.confirmTitle}</AlertDialogTitle>
        </AlertDialogHeader>
        <ConnectionMark id={tab.connection} />
        <AlertDialogDescription>{s.confirmBody(statements.length)}</AlertDialogDescription>
        <DestructiveList statements={statements} />
        <p className="text-sm text-muted-foreground">{s.stops}</p>
        <AlertDialogFooter>
          <AlertDialogCancel>{t.common.cancel}</AlertDialogCancel>
          <AlertDialogAction
            variant="destructive"
            onClick={() => void run(tab.id, sql, 0, true, parameters)}
          >
            {t.query.run}
          </AlertDialogAction>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  );
}
