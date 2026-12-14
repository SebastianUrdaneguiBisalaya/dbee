import { useState } from "react";

import { ConnectionMark } from "#components/connections/mark";
import { countChanges, toRowChanges } from "#lib/changes";
import { errorMessage } from "#lib/errors";
import { Button } from "@dbee/ui/components/button";
import {
  Dialog,
  DialogBody,
  DialogContent,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@dbee/ui/components/dialog";
import { Spinner } from "@dbee/ui/components/spinner";

import {
  applyChanges,
  cancelOperation,
  planChanges,
  type ChangeSet,
  type PlannedStatement,
} from "../../ipc";
import { useMessages } from "../../stores/locale";
import { useTabs, type Tab } from "../../stores/tabs";

// What was previewed is exactly what gets applied.
type Review = { changes: ChangeSet; plan: PlannedStatement[] };

// A file written into a statement would freeze the preview.
const shorten = (sql: string) => (sql.length > 2000 ? `${sql.slice(0, 2000)}… ;` : `${sql};`);

const number = new Intl.NumberFormat();

/** How many rows the previewed statements add, change and remove. */
function Summary({ changes }: { changes: ChangeSet["changes"] }) {
  const c = useMessages().tabs.changes;
  const rows = { insert: 0, update: 0, delete: 0 };
  // Each change becomes one statement.
  for (const { type } of changes) rows[type] += 1;
  const parts = (["insert", "update", "delete"] as const)
    .filter((type) => rows[type] > 0)
    .map((type) => c.rows[type](rows[type], number.format(rows[type])));
  return (
    <div>
      <p className="font-medium">{parts.join(" · ")}</p>
      {rows.update + rows.delete > 0 && <p className="text-muted-foreground">{c.oneRow}</p>}
    </div>
  );
}

/** The pending changes of a tab, to preview, commit or discard. */
export function PendingChanges({ tab }: { tab: Tab }) {
  const discard = useTabs((state) => state.discard);
  const applied = useTabs((state) => state.applied);
  const [review, setReview] = useState<Review | null>(null);
  const [applying, setApplying] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const t = useMessages();
  const c = t.tabs.changes;
  const { id, table, session, page, pending, key } = tab;
  const count = countChanges(pending);
  if (count === 0 || !table || !session || !page) return null;

  const collect = (): ChangeSet => {
    const columns = page.columns.map(({ name }) => name);
    return { table, changes: toRowChanges(pending, columns, page.rows, key ?? []) };
  };

  const preview = async () => {
    setError(null);
    const changes = collect();
    try {
      const operation = crypto.randomUUID();
      setReview({ changes, plan: await planChanges({ operation, session, changes }) });
    } catch (failure) {
      setError(errorMessage(failure));
    }
  };

  const apply = async (changes: ChangeSet) => {
    const operation = crypto.randomUUID();
    setApplying(operation);
    setError(null);
    try {
      await applyChanges({ operation, session, changes });
      setReview(null);
      void applied(id);
    } catch (failure) {
      setError(errorMessage(failure));
    }
    setApplying(null);
  };

  return (
    <div className="flex shrink-0 items-center gap-2 border-t bg-primary/10 px-3 py-1 text-xs">
      <span aria-hidden className="size-2 shrink-0 rounded-full bg-primary" />
      <span>{c.pending(count)}</span>
      {error && !review && <span className="truncate text-destructive select-text">{error}</span>}
      <Button
        variant="ghost"
        size="xs"
        className="ml-auto"
        disabled={applying !== null}
        onClick={() => void preview()}
      >
        {c.preview}
      </Button>
      <Button variant="ghost" size="xs" disabled={applying !== null} onClick={() => discard(id)}>
        {c.discard}
      </Button>
      {applying && !review ? (
        <Button variant="outline" size="xs" onClick={() => void cancelOperation(applying)}>
          <Spinner data-icon="inline-start" />
          {t.common.cancel}
        </Button>
      ) : (
        <Button size="xs" disabled={applying !== null} onClick={() => void apply(collect())}>
          {c.commit}
        </Button>
      )}
      {review && (
        // It cannot be closed while applying, to not lose the outcome.
        <Dialog open onOpenChange={(open) => !open && !applying && setReview(null)}>
          <DialogContent
            closeLabel={t.common.close}
            className="flex max-h-[80vh] flex-col sm:max-w-2xl"
          >
            <DialogHeader>
              <DialogTitle>{c.preview}</DialogTitle>
            </DialogHeader>
            <DialogBody className="flex flex-col gap-2">
              <ConnectionMark id={tab.connection} />
              <Summary changes={review.changes.changes} />
              <pre className="font-mono text-xs break-all whitespace-pre-wrap select-text">
                {review.plan.map(({ preview: sql }) => shorten(sql)).join("\n")}
              </pre>
              {error && <p className="text-destructive select-text">{error}</p>}
            </DialogBody>
            <DialogFooter>
              {applying ? (
                <Button variant="outline" onClick={() => void cancelOperation(applying)}>
                  <Spinner data-icon="inline-start" />
                  {t.common.cancel}
                </Button>
              ) : (
                <Button variant="outline" onClick={() => setReview(null)}>
                  {t.common.close}
                </Button>
              )}
              {/* What was previewed is exactly what gets applied. */}
              <Button disabled={applying !== null} onClick={() => void apply(review.changes)}>
                {c.commit}
              </Button>
            </DialogFooter>
          </DialogContent>
        </Dialog>
      )}
    </div>
  );
}
