import { Check, Eye, Play, X } from "lucide-react";
import { memo } from "react";

import { CopyButton } from "#components/chat/copy";
import { InsertButton } from "#components/chat/insert";
import { OpenButton } from "#components/chat/open";
import { Result } from "#components/chat/result";
import { Review } from "#components/chat/review";
import { SqlCode } from "#components/chat/sql";
import { Spinner } from "#components/spinner";
import { Button } from "@dbee/ui/components/button";

import { cancelOperation, type Dialect } from "../../ipc";
import { useChat, type QueryPart } from "../../stores/chat";
import { useMessages } from "../../stores/locale";

const count = new Intl.NumberFormat();

// What the storage writes in place of a statement with credentials.
const REDACTED = "[redacted: contains credentials]";

/** A query of an answer and its rows. */
export const Query = memo(function Query({
  thread,
  message,
  index,
  part,
  saved,
  dialect,
}: {
  thread: string;
  message: string;
  index: number;
  part: QueryPart;
  /** Whether its answer is completely written. */
  saved: boolean;
  dialect: Dialect;
}) {
  const runAgain = useChat((state) => state.runAgain);
  const showAsTable = useChat((state) => state.showAsTable);
  const exportRows = useChat((state) => state.exportRows);
  const setTheme = useChat((state) => state.setTheme);
  const { sql, status, error, page, running, view, asTable, review, sent } = part;
  const t = useMessages();
  const c = t.chat;
  const rows = page?.rows.length ?? 0;

  return (
    <section aria-label={c.query} className="@container overflow-hidden rounded-lg border">
      <header className="flex h-8 items-center gap-1.5 border-b bg-muted/40 pr-1.5 pl-3 text-xs text-muted-foreground">
        {status === "running" ? (
          <Spinner className="size-3.5" />
        ) : status === "worked" ? (
          <Check aria-hidden className="size-3.5" />
        ) : (
          <X aria-hidden className="size-3.5 text-destructive" />
        )}
        <span className="mr-auto min-w-0 truncate">
          {status === "running" ? c.queryRunning : status === "worked" ? c.query : c.queryFailed}
        </span>
        {sent && (
          <span
            title={c.analysis.sentHint}
            className="flex shrink-0 items-center gap-1 text-foreground"
          >
            <Eye aria-hidden className="size-3.5" />
            {c.analysis.rowsSent}
          </span>
        )}
        {running ? (
          <Button variant="ghost" size="xs" onClick={() => void cancelOperation(running)}>
            <Spinner data-icon="inline-start" />
            {t.common.cancel}
          </Button>
        ) : (
          status === "worked" &&
          !page &&
          !sql.includes(REDACTED) && (
            <Button
              variant="ghost"
              size="xs"
              title={view?.type === "chart" ? c.showChart : c.showRows}
              onClick={() => void runAgain(thread, message, index)}
            >
              <Play data-icon="inline-start" />
              {/* Next to the tabs there is only place for its icon. */}
              <span className="@max-md:sr-only">
                {view?.type === "chart" ? c.showChart : c.showRows}
              </span>
            </Button>
          )
        )}
        <InsertButton thread={thread} block={`${message}:${index}`} sql={sql} />
        <OpenButton thread={thread} block={`${message}:${index}`} sql={sql} />
        <CopyButton text={sql} label={c.copyQuery} />
      </header>
      <div className="max-h-60 overflow-auto px-3 py-2">
        <SqlCode code={sql} dialect={dialect} />
      </div>
      {error && (
        <p role="alert" className="border-t px-3 py-2 text-xs text-destructive select-text">
          {error}
        </p>
      )}
      {page && (
        <>
          <Result
            page={page}
            view={view}
            asTable={asTable}
            onChange={(next) => showAsTable(thread, message, index, next)}
            onExport={
              saved && !running ? (format) => void exportRows(thread, message, index, format) : null
            }
            onTheme={saved ? (theme) => void setTheme(thread, message, index, theme) : null}
          />
          <p className="border-t bg-muted/40 px-3 py-1 text-xs text-muted-foreground tabular-nums">
            {page.hasMore
              ? c.firstRows(count.format(rows))
              : t.app.status.rows(rows, count.format(rows))}
            {page.durationMs !== null && ` · ${count.format(page.durationMs)} ms`}
          </p>
        </>
      )}
      {review && <Review review={review} />}
    </section>
  );
});
