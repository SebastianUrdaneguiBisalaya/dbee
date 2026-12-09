import { useState } from "react";

import { errorMessage } from "#lib/errors";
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

import { useConnections } from "../../stores/connections";
import { useHostKey } from "../../stores/host-key";
import { useMessages } from "../../stores/locale";
import { hasUnsaved, useTabs } from "../../stores/tabs";

export function HostKeyDialog() {
  const prompt = useHostKey((state) => state.prompt);
  const t = useMessages();
  if (!prompt) return null;
  const { error, answer } = prompt;
  const changed = error.kind === "hostKeyChanged";
  const host = `${error.host}:${error.port}`;
  const h = t.connections.hostKey;

  return (
    <AlertDialog open onOpenChange={(open) => !open && answer(false)}>
      <AlertDialogContent>
        <AlertDialogHeader>
          <AlertDialogTitle>{changed ? h.changedTitle : h.unknownTitle}</AlertDialogTitle>
        </AlertDialogHeader>
        <AlertDialogDescription>
          {changed ? h.changedBody(host) : h.unknownBody(host)}
        </AlertDialogDescription>
        <code className="rounded-lg bg-muted p-2 text-xs break-all select-text">
          {error.fingerprint}
        </code>
        <AlertDialogFooter>
          <AlertDialogCancel>{changed ? t.common.close : t.common.cancel}</AlertDialogCancel>
          {!changed && (
            <AlertDialogAction onClick={() => answer(true)}>{h.trust}</AlertDialogAction>
          )}
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  );
}

export function DeleteConnectionDialog() {
  const deleting = useConnections((state) => state.deleting);
  const remove = useConnections((state) => state.remove);
  const [error, setError] = useState<string | null>(null);
  const t = useMessages();
  const dirty = useTabs((state) =>
    state.tabs.some((tab) => tab.connection === deleting?.id && hasUnsaved(tab)),
  );
  if (!deleting) return null;

  const close = () => {
    setError(null);
    useConnections.setState({ deleting: null });
  };
  const confirm = async () => {
    try {
      await remove(deleting.id);
      close();
    } catch (failure) {
      setError(errorMessage(failure));
    }
  };

  return (
    <AlertDialog open onOpenChange={(open) => !open && close()}>
      <AlertDialogContent>
        <AlertDialogHeader>
          <AlertDialogTitle>{t.connections.remove.title(deleting.name)}</AlertDialogTitle>
        </AlertDialogHeader>
        <AlertDialogDescription>
          {t.connections.remove.body}
          {dirty && ` ${t.connections.remove.unsaved}`}
        </AlertDialogDescription>
        {error && <p className="text-sm text-destructive">{error}</p>}
        <AlertDialogFooter>
          <AlertDialogCancel>{t.common.cancel}</AlertDialogCancel>
          <AlertDialogAction variant="destructive" onClick={() => void confirm()}>
            {t.common.delete}
          </AlertDialogAction>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  );
}
