import { Play, Square, Trash2 } from "lucide-react";
import { type ReactNode, useRef } from "react";

import { DatabaseIcon, databaseNames } from "#components/connections/database-icon";
import { Spinner } from "#components/spinner";
import { errorMessage } from "#lib/errors";
import {
  AlertDialog,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from "@dbee/ui/components/alert-dialog";
import { Badge } from "@dbee/ui/components/badge";
import { Button } from "@dbee/ui/components/button";
import {
  Dialog,
  DialogBody,
  DialogContent,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@dbee/ui/components/dialog";

import type { ConnectionId, DockerEntry, RemovalPlan } from "../../ipc";
import { useConnections } from "../../stores/connections";
import { useLocalDatabases } from "../../stores/docker";
import { useMessages } from "../../stores/locale";
import { hasUnsaved, useTabs } from "../../stores/tabs";

/** The databases dbee created, to start, stop or remove them. */
export function LocalDatabasesDialog() {
  const { list, loading, error, load, close } = useLocalDatabases();
  const t = useMessages();
  const m = t.docker.manage;
  const dockerError = list?.dockerError ? errorMessage(list.dockerError) : null;
  const empty = list !== null && list.docker.length === 0 && list.files.length === 0;

  return (
    <Dialog open onOpenChange={(open) => !open && close()}>
      <DialogContent closeLabel={t.common.close} className="flex max-h-[90vh] flex-col sm:max-w-xl">
        <DialogHeader>
          <DialogTitle>{m.title}</DialogTitle>
        </DialogHeader>
        <DialogBody className="flex flex-col gap-4">
          {!list && loading && (
            <output className="flex items-center gap-2">
              <Spinner />
              {m.loading}
            </output>
          )}
          {/* A failed start or stop fails the listing too: said once, below. */}
          {error && error !== dockerError && (
            <p className="text-destructive select-text">{error}</p>
          )}
          {empty && <p className="text-muted-foreground">{m.empty}</p>}
          {list && list.docker.length > 0 && (
            <Section title={m.docker}>
              {dockerError && <p className="text-destructive select-text">{dockerError}</p>}
              {list.docker.map((entry) => (
                <DockerRow key={entry.connection} entry={entry} />
              ))}
            </Section>
          )}
          {list && list.files.length > 0 && (
            <Section title={m.files}>
              {list.files.map(({ connection, name, path, missing }) => (
                <Row
                  key={connection}
                  id={connection}
                  name={name}
                  icon={<DatabaseIcon kind="sqlite" className="size-4 shrink-0" />}
                  detail={path}
                  badge={missing ? m.status.missing : null}
                />
              ))}
            </Section>
          )}
        </DialogBody>
        <DialogFooter>
          <Button variant="outline" onClick={close}>
            {t.common.close}
          </Button>
          <Button
            variant="outline"
            disabled={loading !== null}
            focusableWhenDisabled
            onClick={() => {
              // What failed before says nothing about what is read now.
              useLocalDatabases.setState({ error: null });
              void load();
            }}
          >
            {t.common.reload}
          </Button>
        </DialogFooter>
        <RemovalDialog />
      </DialogContent>
    </Dialog>
  );
}

function Section({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section aria-label={title} className="flex flex-col gap-2">
      <h3 className="text-xs font-medium text-muted-foreground">{title}</h3>
      {children}
    </section>
  );
}

function DockerRow({ entry }: { entry: DockerEntry }) {
  const acting = useLocalDatabases((state) => state.acting);
  const toggle = useLocalDatabases((state) => state.toggle);
  const m = useMessages().docker.manage;
  const { connection, name, engine, status } = entry;
  const running = status === "running";
  const label = running ? m.stop : m.start;

  return (
    <Row
      id={connection}
      name={name}
      icon={engine && <DatabaseIcon kind={engine} className="size-4 shrink-0" />}
      detail={engine ? databaseNames[engine] : ""}
      badge={m.status[status]}
    >
      {(running || status === "stopped") && (
        <Button
          variant="ghost"
          size="icon-sm"
          aria-label={`${label} ${name}`}
          title={label}
          disabled={acting !== null}
          // Or the focus would leave the row while the action runs.
          focusableWhenDisabled
          onClick={() => void toggle(entry)}
        >
          {acting === connection ? <Spinner /> : running ? <Square /> : <Play />}
        </Button>
      )}
    </Row>
  );
}

function Row({
  id,
  name,
  icon,
  detail,
  badge,
  children,
}: {
  id: ConnectionId;
  name: string;
  icon: ReactNode;
  detail: string;
  badge: string | null;
  children?: ReactNode;
}) {
  const askRemoval = useLocalDatabases((state) => state.askRemoval);
  const acting = useLocalDatabases((state) => state.acting);
  const m = useMessages().docker.manage;

  return (
    <div className="flex items-center gap-2 rounded-lg border p-2">
      {icon}
      <div className="min-w-0 flex-1">
        <p className="truncate">{name}</p>
        <p className="truncate text-xs text-muted-foreground select-text" title={detail}>
          {detail}
        </p>
      </div>
      {badge && <Badge variant="outline">{badge}</Badge>}
      {children}
      <Button
        variant="ghost"
        size="icon-sm"
        aria-label={`${m.remove} ${name}`}
        title={m.remove}
        disabled={acting === id}
        onClick={() => void askRemoval(id, name)}
      >
        <Trash2 />
      </Button>
    </div>
  );
}

function Items({ items }: { items: RemovalPlan["items"] }) {
  const m = useMessages().docker.manage;
  return (
    <ul className="max-h-48 overflow-y-auto rounded-lg bg-muted p-2 text-xs select-text">
      {items.map(({ kind, name }) => (
        <li key={`${kind}:${name}`} className="break-all">
          {m.kinds[kind]}: {name}
        </li>
      ))}
    </ul>
  );
}

function RemovalDialog() {
  const removal = useLocalDatabases((state) => state.removal);
  const { askRemoval, disconnectRemoval, confirmRemoval, cancelRemoval, closeRemoval } =
    useLocalDatabases();
  const connections = useConnections((state) => state.connections);
  const open = removal?.plan?.open ?? [];
  // Said here, because the usual question would open behind or over this one.
  const unsaved = useTabs(({ tabs }) =>
    tabs.some((tab) => open.includes(tab.connection) && hasUnsaved(tab)),
  );
  const cancel = useRef<HTMLButtonElement>(null);
  const t = useMessages();
  const m = t.docker.manage;
  if (!removal) return null;
  const { id, name, plan, report, operation, removing, error } = removal;
  const names = connections.filter((saved) => open.includes(saved.id)).map((saved) => saved.name);
  // After a failure or an open connection, what there is has to be read again.
  const stale = report !== null || open.length > 0 || (error !== null && !operation);

  // For the buttons that disappear once used. Focus moves while they still have
  // it, so it stays visible, and never to the one that deletes.
  const leave = (action: () => Promise<void>) => {
    cancel.current?.focus();
    void action();
  };

  return (
    // Stopped only with its button, so a stray key cannot leave it half done.
    <AlertDialog open onOpenChange={(shown) => !shown && !removing && closeRemoval()}>
      <AlertDialogContent>
        <AlertDialogHeader>
          <AlertDialogTitle>{m.removeTitle(name)}</AlertDialogTitle>
        </AlertDialogHeader>
        <AlertDialogDescription>
          {open.length > 0 && m.open(names)}
          {!stale && plan && (plan.items.length > 0 ? m.willDelete : m.nothingLeft)}
          {report && m.remaining}
        </AlertDialogDescription>
        {unsaved && <p className="text-sm text-destructive">{t.tabs.discard.body}</p>}
        {!stale && plan && plan.orphaned.length > 0 && (
          <p className="text-sm text-destructive select-text">{m.orphaned(plan.orphaned)}</p>
        )}
        {report && <Items items={report.remaining} />}
        {!stale && plan && plan.items.length > 0 && <Items items={plan.items} />}
        {(removing || (operation && !plan)) && (
          <output className="flex items-center gap-2">
            <Spinner />
            {removing ? m.removing : m.loading}
          </output>
        )}
        {error && <p className="text-sm text-destructive select-text">{error}</p>}
        <AlertDialogFooter>
          {removing ? (
            <Button variant="outline" onClick={cancelRemoval}>
              {t.common.cancel}
            </Button>
          ) : (
            <AlertDialogCancel ref={cancel}>{t.common.cancel}</AlertDialogCancel>
          )}
          {open.length > 0 && !removing && (
            <Button
              variant={unsaved ? "destructive" : "default"}
              onClick={() => leave(disconnectRemoval)}
            >
              {t.common.disconnect}
            </Button>
          )}
          {stale && open.length === 0 && !removing && (
            <Button onClick={() => leave(() => askRemoval(id, name))}>
              {report ? t.common.retry : m.checkAgain}
            </Button>
          )}
          {!stale && plan && !removing && (
            <Button variant="destructive" onClick={() => void confirmRemoval()}>
              {m.remove}
            </Button>
          )}
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  );
}
