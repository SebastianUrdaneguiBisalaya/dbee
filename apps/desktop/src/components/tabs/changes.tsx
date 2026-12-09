import { useState } from "react";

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
import { useTabs, type Tab } from "../../stores/tabs";

// What was previewed is exactly what gets applied.
type Review = { changes: ChangeSet; plan: PlannedStatement[] };

// A file written into a statement would freeze the preview.
const shorten = (sql: string) => (sql.length > 2000 ? `${sql.slice(0, 2000)}… ;` : `${sql};`);

/** The pending changes of a tab, to review and apply or to discard. */
export function PendingChanges({ tab }: { tab: Tab }) {
  const discard = useTabs((state) => state.discard);
  const applied = useTabs((state) => state.applied);
  const [review, setReview] = useState<Review | null>(null);
  const [applying, setApplying] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const { id, table, session, page, pending, key } = tab;
  const count = countChanges(pending);
  if (count === 0 || !table || !session || !page) return null;

  const preview = async () => {
    setError(null);
    const columns = page.columns.map(({ name }) => name);
    const changes = { table, changes: toRowChanges(pending, columns, page.rows, key ?? []) };
    try {
      const operation = crypto.randomUUID();
      setReview({ changes, plan: await planChanges({ operation, session, changes }) });
    } catch (failure) {
      setError(errorMessage(failure));
    }
  };

  const apply = async ({ changes }: Review) => {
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
      <span>
        {count} pending {count === 1 ? "change" : "changes"}
      </span>
      {error && !review && <span className="truncate text-destructive select-text">{error}</span>}
      <Button variant="ghost" size="xs" className="ml-auto" onClick={() => discard(id)}>
        Discard
      </Button>
      <Button size="xs" onClick={() => void preview()}>
        Review SQL…
      </Button>
      {review && (
        // It cannot be closed while applying, to not lose the outcome.
        <Dialog open onOpenChange={(open) => !open && !applying && setReview(null)}>
          <DialogContent className="flex max-h-[80vh] flex-col sm:max-w-2xl">
            <DialogHeader>
              <DialogTitle>Apply changes</DialogTitle>
            </DialogHeader>
            <DialogBody className="flex flex-col gap-2">
              <pre className="font-mono text-xs break-all whitespace-pre-wrap select-text">
                {review.plan.map(({ preview: sql }) => shorten(sql)).join("\n")}
              </pre>
              {error && <p className="text-destructive select-text">{error}</p>}
            </DialogBody>
            <DialogFooter>
              {applying ? (
                <Button variant="outline" onClick={() => void cancelOperation(applying)}>
                  <Spinner data-icon="inline-start" />
                  Cancel
                </Button>
              ) : (
                <Button variant="outline" onClick={() => setReview(null)}>
                  Close
                </Button>
              )}
              <Button disabled={applying !== null} onClick={() => void apply(review)}>
                Apply
              </Button>
            </DialogFooter>
          </DialogContent>
        </Dialog>
      )}
    </div>
  );
}
