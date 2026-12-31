import { Check, CircleHelp, PenLine, TriangleAlert, X } from "lucide-react";
import { memo, useId } from "react";

import { CopyButton } from "#components/chat/copy";
import { InsertButton } from "#components/chat/insert";
import { OpenButton } from "#components/chat/open";
import { SqlCode } from "#components/chat/sql";
import { EnvironmentBadge } from "#components/connections/environment-badge";
import { Spinner } from "#components/spinner";
import { Button } from "@dbee/ui/components/button";
import { Field, FieldLabel } from "@dbee/ui/components/field";
import { Input } from "@dbee/ui/components/input";
import { cn } from "@dbee/ui/lib/utils";

import { cancelOperation, type Dialect } from "../../ipc";
import { useChat, type ChangePart } from "../../stores/chat";
import { useConnections } from "../../stores/connections";
import { useMessages } from "../../stores/locale";

const count = new Intl.NumberFormat();

/** A change that the model proposes. Only the buttons of this card run it. */
export const ChangeCard = memo(function ChangeCard({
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
  part: ChangePart;
  /** Whether its answer is completely written, so that it can be decided. */
  saved: boolean;
  dialect: Dialect;
}) {
  const fillChange = useChat((state) => state.fillChange);
  const countChange = useChat((state) => state.countChange);
  const applyChange = useChat((state) => state.applyChange);
  const rejectChange = useChat((state) => state.rejectChange);
  const about = useChat((state) => state.threads.find(({ key }) => key === thread)?.connection);
  const connection = useConnections((state) => state.connections.find(({ id }) => id === about));
  const t = useMessages();
  const c = t.chat.change;
  const id = useId();
  const { change, values, affected, moved, error, running } = part;
  const { sql, destroys, warning, counted, parameters } = change.proposal;
  const { state, rows } = change;
  const open = state === "pending" || state === "failed";
  const locked = connection?.readOnly ?? false;
  const filled = parameters.every((name) => values[name] !== undefined);
  const ready = saved && !running && !locked && filled;
  const counting = counted && affected === undefined;
  const run = () => {
    if (!ready) return;
    void (counting ? countChange : applyChange)(thread, message, index);
  };

  return (
    <section
      aria-label={c.title}
      className={cn(
        "overflow-hidden rounded-lg border",
        open && warning && "border-destructive/60",
      )}
    >
      <header className="flex min-h-8 items-center gap-1.5 border-b bg-muted/40 pr-1.5 pl-3 text-xs text-muted-foreground">
        {running ? (
          <Spinner className="size-3.5" />
        ) : state === "applied" ? (
          <Check aria-hidden className="size-3.5" />
        ) : state === "started" ? (
          <CircleHelp aria-hidden className="size-3.5 text-destructive" />
        ) : state === "pending" ? (
          <PenLine aria-hidden className="size-3.5" />
        ) : (
          <X aria-hidden className={cn("size-3.5", state === "failed" && "text-destructive")} />
        )}
        <output className="mr-auto">
          {running ? c.running : c.states[state]}
          {state === "applied" &&
            rows !== null &&
            ` · ${t.app.status.rows(rows, count.format(rows))}`}
        </output>
        <InsertButton thread={thread} block={`${message}:${index}`} sql={sql} />
        <OpenButton thread={thread} block={`${message}:${index}`} sql={sql} />
        <CopyButton text={sql} label={t.chat.copyQuery} />
      </header>
      {connection && (
        <p className="flex items-center gap-2 border-b px-3 py-1.5 text-xs">
          <span className="truncate font-medium">{connection.name}</span>
          {connection.environment && (
            <EnvironmentBadge environment={connection.environment} color={connection.color} />
          )}
          {locked && <span className="text-muted-foreground">{t.common.readOnly}</span>}
        </p>
      )}
      <div className="max-h-96 overflow-auto px-3 py-2">
        <SqlCode code={sql} dialect={dialect} />
      </div>
      {open && (
        <form
          className="flex flex-col gap-3 border-t px-3 py-2.5 text-sm"
          onSubmit={(event) => {
            event.preventDefault();
            run();
          }}
        >
          {warning ? (
            <p className="flex items-start gap-2 rounded-md bg-destructive/10 px-2.5 py-2 font-medium text-destructive">
              <TriangleAlert aria-hidden className="mt-0.5 size-4 shrink-0" />
              <span>
                {c.warnings[warning]}
                {destroys && warning === "structure" && ` ${t.query.destroys[destroys]}`}
              </span>
            </p>
          ) : (
            destroys && <p className="text-muted-foreground">{t.query.destroys[destroys]}</p>
          )}
          {parameters.length > 0 && (
            <fieldset className="flex flex-col gap-2" disabled={running !== null}>
              <legend className="mb-2 text-xs text-muted-foreground">{c.parameters}</legend>
              {parameters.map((name) => (
                <Field key={name}>
                  <FieldLabel htmlFor={`${id}-${name}`} className="font-mono">
                    :{name}
                  </FieldLabel>
                  <Input
                    id={`${id}-${name}`}
                    autoComplete="off"
                    value={values[name] ?? ""}
                    onChange={(event) =>
                      fillChange(thread, message, index, name, event.target.value)
                    }
                  />
                </Field>
              ))}
            </fieldset>
          )}
          {counted && affected !== undefined && (
            <div aria-live="polite">
              <p className="font-medium">
                {affected === null
                  ? t.query.affects.unknown
                  : t.query.affects.rows(affected, count.format(affected))}
              </p>
              {moved && <p className="text-muted-foreground">{t.query.affects.changed}</p>}
            </div>
          )}
          {!saved && <p className="text-xs text-muted-foreground">{c.writing}</p>}
          {saved && counting && <p className="text-xs text-muted-foreground">{c.countHint}</p>}
          {locked && <p className="text-muted-foreground">{c.locked}</p>}
          {error && (
            <p role="alert" className="text-xs text-destructive select-text">
              {error}
            </p>
          )}
          <div className="flex justify-end gap-2">
            {running ? (
              <Button
                type="button"
                variant="outline"
                size="sm"
                onClick={() => void cancelOperation(running)}
              >
                {t.common.cancel}
              </Button>
            ) : (
              <>
                <Button
                  type="button"
                  variant="outline"
                  size="sm"
                  disabled={!saved}
                  onClick={() => void rejectChange(thread, message, index)}
                >
                  {c.reject}
                </Button>
                <Button
                  type="submit"
                  size="sm"
                  variant={!counting && (warning || destroys) ? "destructive" : "default"}
                  disabled={!ready}
                >
                  {counting ? c.count : c.apply}
                </Button>
              </>
            )}
          </div>
        </form>
      )}
      {!open && error && (
        <p role="alert" className="border-t px-3 py-2 text-xs text-destructive select-text">
          {error}
        </p>
      )}
      {state === "started" && (
        <p className="border-t px-3 py-2 text-sm text-muted-foreground">{c.unknownHint}</p>
      )}
    </section>
  );
});
