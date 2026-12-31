import { Pencil } from "lucide-react";
import { useId, useState } from "react";

import { ConnectionMark } from "#components/connections/mark";
import { Spinner } from "#components/spinner";
import { errorMessage } from "#lib/errors";
import { Button } from "@dbee/ui/components/button";
import {
  Dialog,
  DialogBody,
  DialogContent,
  DialogFooter,
  DialogHeader,
  DialogTitle,
  DialogTrigger,
} from "@dbee/ui/components/dialog";
import { Textarea } from "@dbee/ui/components/textarea";

import {
  cancelOperation,
  planDescription,
  saveDescription,
  type ConnectionId,
  type DescriptionChange,
  type TableRef,
} from "../../ipc";
import { useConnections } from "../../stores/connections";
import { useMessages } from "../../stores/locale";

// The limit of MySQL, which Rust checks for every database.
const MAX_LENGTH = 1024;

/** Where a description is written, and what to do once it is saved. */
export type DescriptionTarget = {
  connection: ConnectionId;
  session: string;
  table: TableRef;
  /** How the table is shown. */
  name: string;
  saved: () => void;
};

// Runs once, when the element appears.
const focus = (element: HTMLElement | null) => element?.focus();

// What was reviewed is exactly what gets saved.
type Review = { change: DescriptionChange; sql: string };

function Editor({
  target,
  column,
  description,
  close,
  busy,
  setBusy,
}: {
  target: DescriptionTarget;
  column: string | null;
  description: string | null;
  close: () => void;
  /** The operation that is running. */
  busy: string | null;
  setBusy: (operation: string | null) => void;
}) {
  const { connection, session, table, name } = target;
  const [text, setText] = useState(description ?? "");
  const [review, setReview] = useState<Review | null>(null);
  const [error, setError] = useState<string | null>(null);
  // dbee keeps those of SQLite, so there is no SQL to review.
  const kept = useConnections(
    (state) => state.connections.find(({ id }) => id === connection)?.params.kind === "sqlite",
  );
  const hint = useId();
  const t = useMessages();
  const d = t.schema.description;
  const unchanged = text.trim() === (description ?? "").trim();

  const work = async (step: (operation: string) => Promise<void>) => {
    const operation = crypto.randomUUID();
    setBusy(operation);
    setError(null);
    try {
      await step(operation);
    } catch (failure) {
      setError(errorMessage(failure));
    }
    setBusy(null);
  };

  const save = async (operation: string, change: DescriptionChange, approved: string | null) => {
    await saveDescription({ operation, session, change, approved });
    target.saved();
    close();
  };

  const submit = () => {
    if (busy) return;
    if (review) {
      void work((operation) => save(operation, review.change, review.sql));
      return;
    }
    if (unchanged) return;
    void work(async (operation) => {
      const change = { table, column, description: text };
      const sql = await planDescription({ operation, session, change });
      if (sql === null) await save(operation, change, null);
      else setReview({ change, sql });
    });
  };

  return (
    <form
      className="flex min-h-0 flex-col gap-4"
      onSubmit={(event) => {
        event.preventDefault();
        submit();
      }}
    >
      <DialogHeader>
        <DialogTitle>{review ? d.review : d.title(column ?? name)}</DialogTitle>
      </DialogHeader>
      <DialogBody className="flex flex-col gap-2">
        {review ? (
          <>
            <ConnectionMark id={connection} />
            <pre className="font-mono text-xs break-all whitespace-pre-wrap select-text">
              {review.sql};
            </pre>
          </>
        ) : (
          <>
            <Textarea
              aria-label={d.title(column ?? name)}
              aria-describedby={hint}
              className="max-h-60"
              value={text}
              maxLength={MAX_LENGTH}
              disabled={busy !== null}
              onChange={(event) => setText(event.target.value)}
            />
            <p id={hint} className="text-xs text-muted-foreground">
              {kept ? d.kept : d.comment} {d.empty}
            </p>
          </>
        )}
        {error && (
          <p role="alert" className="text-sm text-destructive select-text">
            {error}
          </p>
        )}
      </DialogBody>
      <DialogFooter>
        {busy ? (
          <Button
            key="stop"
            type="button"
            variant="outline"
            onClick={() => void cancelOperation(busy)}
          >
            <Spinner data-icon="inline-start" />
            {t.common.cancel}
          </Button>
        ) : review ? (
          // Focused instead of the one that runs the SQL, which has to be a choice.
          <Button
            key="back"
            ref={focus}
            type="button"
            variant="outline"
            onClick={() => {
              setError(null);
              setReview(null);
            }}
          >
            {d.back}
          </Button>
        ) : (
          <Button key="close" type="button" variant="outline" onClick={close}>
            {t.common.cancel}
          </Button>
        )}
        {review ? (
          <Button
            key="run"
            type="button"
            disabled={busy !== null}
            // The second click of a double one was for the button before.
            onClick={(event) => event.detail < 2 && submit()}
          >
            {d.run}
          </Button>
        ) : (
          <Button key="next" type="submit" disabled={busy !== null || unchanged}>
            {kept ? t.common.save : d.review}
          </Button>
        )}
      </DialogFooter>
    </form>
  );
}

/** A button that edits the description of a table, or of one of its columns. */
export function EditDescription({
  target,
  column = null,
  description,
}: {
  target: DescriptionTarget;
  column?: string | null;
  description: string | null;
}) {
  const [open, setOpen] = useState(false);
  const [busy, setBusy] = useState<string | null>(null);
  const t = useMessages();
  const label = t.schema.description.edit(column ?? target.name);
  return (
    // It cannot be closed while saving, to not lose the outcome.
    <Dialog open={open} onOpenChange={(next) => !busy && setOpen(next)}>
      <DialogTrigger
        render={<Button variant="ghost" size="icon-xs" aria-label={label} title={label} />}
      >
        <Pencil />
      </DialogTrigger>
      <DialogContent closeLabel={t.common.close} className="flex max-h-[80vh] flex-col sm:max-w-lg">
        <Editor
          target={target}
          column={column}
          description={description}
          close={() => setOpen(false)}
          busy={busy}
          setBusy={setBusy}
        />
      </DialogContent>
    </Dialog>
  );
}
