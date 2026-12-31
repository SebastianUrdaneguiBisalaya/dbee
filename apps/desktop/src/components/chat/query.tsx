import { Check, Play, X } from "lucide-react";
import { memo } from "react";

import { CopyButton } from "#components/chat/copy";
import { OpenButton } from "#components/chat/open";
import { SqlCode } from "#components/chat/sql";
import { Spinner } from "#components/spinner";
import { Grid } from "#components/tabs/grid";
import { Button } from "@dbee/ui/components/button";

import { cancelOperation, type Dialect } from "../../ipc";
import { useChat, type QueryPart } from "../../stores/chat";
import { useMessages } from "../../stores/locale";

const count = new Intl.NumberFormat();

// Those of the grid, with room for its horizontal scrollbar.
const ROW_HEIGHT = 28;
const SCROLLBAR = 14;
const MAX_ROWS = 10;

// What the storage writes in place of a statement with credentials.
const REDACTED = "[redacted: contains credentials]";

/** A query of an answer and its rows. */
export const Query = memo(function Query({
  thread,
  message,
  index,
  part,
  dialect,
}: {
  thread: string;
  message: string;
  index: number;
  part: QueryPart;
  dialect: Dialect;
}) {
  const runAgain = useChat((state) => state.runAgain);
  const { sql, status, error, page, running } = part;
  const t = useMessages();
  const c = t.chat;
  const rows = page?.rows.length ?? 0;

  return (
    <section aria-label={c.query} className="overflow-hidden rounded-lg border">
      <header className="flex h-8 items-center gap-1.5 border-b bg-muted/40 pr-1.5 pl-3 text-xs text-muted-foreground">
        {status === "running" ? (
          <Spinner className="size-3.5" />
        ) : status === "worked" ? (
          <Check aria-hidden className="size-3.5" />
        ) : (
          <X aria-hidden className="size-3.5 text-destructive" />
        )}
        <span className="mr-auto">
          {status === "running" ? c.queryRunning : status === "worked" ? c.query : c.queryFailed}
        </span>
        {running ? (
          <Button variant="ghost" size="xs" onClick={() => void cancelOperation(running)}>
            <Spinner data-icon="inline-start" />
            {t.common.cancel}
          </Button>
        ) : (
          status === "worked" &&
          !page &&
          !sql.includes(REDACTED) && (
            <Button variant="ghost" size="xs" onClick={() => void runAgain(thread, message, index)}>
              <Play data-icon="inline-start" />
              {c.showRows}
            </Button>
          )
        )}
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
          {page.columns.length > 0 && (
            <div
              className="flex border-t"
              style={{ height: (Math.min(rows, MAX_ROWS) + 1) * ROW_HEIGHT + SCROLLBAR }}
            >
              <Grid page={page} />
            </div>
          )}
          <p className="border-t bg-muted/40 px-3 py-1 text-xs text-muted-foreground tabular-nums">
            {page.hasMore
              ? c.firstRows(count.format(rows))
              : t.app.status.rows(rows, count.format(rows))}
            {page.durationMs !== null && ` · ${count.format(page.durationMs)} ms`}
          </p>
        </>
      )}
    </section>
  );
});
