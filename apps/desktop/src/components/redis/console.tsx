import { useState } from "react";

import { ConnectionMark } from "#components/connections/mark";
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
import { Button } from "@dbee/ui/components/button";
import { Input } from "@dbee/ui/components/input";
import { Spinner } from "@dbee/ui/components/spinner";

import { cancelOperation, type ConnectionId } from "../../ipc";
import { useMessages } from "../../stores/locale";
import { useRedis, type Browser } from "../../stores/redis";

const reveal = (node: HTMLDivElement | null) => node?.scrollIntoView({ block: "nearest" });

/** Runs commands typed one at a time. */
export function RedisConsole({ id, browser }: { id: ConnectionId; browser: Browser }) {
  const run = useRedis((state) => state.run);
  const dismiss = useRedis((state) => state.dismiss);
  const [line, setLine] = useState("");
  const { log, running, confirm } = browser;
  const t = useMessages();
  const c = t.redis.console;

  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <div className="min-h-0 flex-1 overflow-auto p-3 font-mono text-xs select-text">
        {log.map((entry) => (
          <div key={entry.id} className="mb-3">
            <p className="text-muted-foreground">&gt; {entry.line}</p>
            <pre className={entry.failed ? "text-destructive" : undefined}>{entry.output}</pre>
            {entry.truncated && <p className="text-muted-foreground">{c.truncated}</p>}
          </div>
        ))}
        {/* A new node for each reply, so it is scrolled into sight. */}
        <div key={log.at(-1)?.id} ref={reveal} />
      </div>
      <form
        className="flex shrink-0 items-center gap-2 border-t p-2"
        onSubmit={(event) => {
          event.preventDefault();
          if (!line.trim() || running) return;
          void run(id, line, false);
          setLine("");
        }}
      >
        <Input
          aria-label={c.label}
          placeholder={c.placeholder}
          autoComplete="off"
          spellCheck={false}
          className="font-mono"
          value={line}
          onChange={(event) => setLine(event.target.value)}
        />
        {running ? (
          <Button type="button" variant="outline" onClick={() => void cancelOperation(running)}>
            <Spinner data-icon="inline-start" />
            {t.common.cancel}
          </Button>
        ) : (
          <Button type="submit">{c.run}</Button>
        )}
      </form>
      {confirm && (
        <AlertDialog open onOpenChange={(open) => !open && dismiss(id)}>
          <AlertDialogContent>
            <AlertDialogHeader>
              <AlertDialogTitle>{c.confirmTitle}</AlertDialogTitle>
            </AlertDialogHeader>
            <ConnectionMark id={id} />
            <AlertDialogDescription>{c.confirmBody}</AlertDialogDescription>
            <pre className="max-h-40 overflow-auto rounded-lg bg-muted p-2 text-xs whitespace-pre-wrap select-text">
              {confirm.line}
            </pre>
            <AlertDialogFooter>
              <AlertDialogCancel>{t.common.cancel}</AlertDialogCancel>
              <AlertDialogAction
                variant="destructive"
                onClick={() => void run(id, confirm.line, true)}
              >
                {c.run}
              </AlertDialogAction>
            </AlertDialogFooter>
          </AlertDialogContent>
        </AlertDialog>
      )}
    </div>
  );
}
