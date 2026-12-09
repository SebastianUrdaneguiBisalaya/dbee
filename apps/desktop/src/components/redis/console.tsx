import { useState } from "react";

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
import { useRedis, type Browser } from "../../stores/redis";

const reveal = (node: HTMLDivElement | null) => node?.scrollIntoView({ block: "nearest" });

/** Runs commands typed one at a time. */
export function RedisConsole({ id, browser }: { id: ConnectionId; browser: Browser }) {
  const run = useRedis((state) => state.run);
  const dismiss = useRedis((state) => state.dismiss);
  const [line, setLine] = useState("");
  const { log, running, confirm } = browser;

  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <div className="min-h-0 flex-1 overflow-auto p-3 font-mono text-xs select-text">
        {log.map((entry) => (
          <div key={entry.id} className="mb-3">
            <p className="text-muted-foreground">&gt; {entry.line}</p>
            <pre className={entry.failed ? "text-destructive" : undefined}>{entry.output}</pre>
            {entry.truncated && <p className="text-muted-foreground">The reply was cut short.</p>}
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
          aria-label="Command"
          placeholder="Command, like GET key"
          autoComplete="off"
          spellCheck={false}
          className="font-mono"
          value={line}
          onChange={(event) => setLine(event.target.value)}
        />
        {running ? (
          <Button type="button" variant="outline" onClick={() => void cancelOperation(running)}>
            <Spinner data-icon="inline-start" />
            Cancel
          </Button>
        ) : (
          <Button type="submit">Run</Button>
        )}
      </form>
      {confirm && (
        <AlertDialog open onOpenChange={(open) => !open && dismiss(id)}>
          <AlertDialogContent>
            <AlertDialogHeader>
              <AlertDialogTitle>Run this command?</AlertDialogTitle>
            </AlertDialogHeader>
            <AlertDialogDescription>It removes or replaces data.</AlertDialogDescription>
            <pre className="max-h-40 overflow-auto rounded-lg bg-muted p-2 text-xs whitespace-pre-wrap select-text">
              {confirm.line}
            </pre>
            <AlertDialogFooter>
              <AlertDialogCancel>Cancel</AlertDialogCancel>
              <AlertDialogAction
                variant="destructive"
                onClick={() => void run(id, confirm.line, true)}
              >
                Run
              </AlertDialogAction>
            </AlertDialogFooter>
          </AlertDialogContent>
        </AlertDialog>
      )}
    </div>
  );
}
