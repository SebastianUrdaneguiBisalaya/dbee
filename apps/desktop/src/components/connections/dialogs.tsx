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
import { hasUnsaved, useTabs } from "../../stores/tabs";

export function HostKeyDialog() {
  const prompt = useHostKey((state) => state.prompt);
  if (!prompt) return null;
  const { error, answer } = prompt;
  const changed = error.kind === "hostKeyChanged";

  return (
    <AlertDialog open onOpenChange={(open) => !open && answer(false)}>
      <AlertDialogContent>
        <AlertDialogHeader>
          <AlertDialogTitle>
            {changed ? "The SSH host key changed" : "Unknown SSH host"}
          </AlertDialogTitle>
        </AlertDialogHeader>
        <AlertDialogDescription>
          {changed
            ? `${error.host}:${error.port} presented a different key than before. Someone may be intercepting the connection, so dbee will not connect.`
            : `${error.host}:${error.port} is new. Trust it only if this fingerprint matches the server's.`}
        </AlertDialogDescription>
        <code className="rounded-lg bg-muted p-2 text-xs break-all select-text">
          {error.fingerprint}
        </code>
        <AlertDialogFooter>
          <AlertDialogCancel>{changed ? "Close" : "Cancel"}</AlertDialogCancel>
          {!changed && (
            <AlertDialogAction onClick={() => answer(true)}>Trust and connect</AlertDialogAction>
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
          <AlertDialogTitle>Delete “{deleting.name}”?</AlertDialogTitle>
        </AlertDialogHeader>
        <AlertDialogDescription>
          Its saved settings and secrets are removed. The database is not touched.
          {dirty && " Unsaved work in its tabs is lost."}
        </AlertDialogDescription>
        {error && <p className="text-sm text-destructive">{error}</p>}
        <AlertDialogFooter>
          <AlertDialogCancel>Cancel</AlertDialogCancel>
          <AlertDialogAction variant="destructive" onClick={() => void confirm()}>
            Delete
          </AlertDialogAction>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  );
}
