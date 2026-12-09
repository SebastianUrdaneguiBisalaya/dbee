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

import { useTabs } from "../stores/tabs";
import { useUpdates } from "../stores/updates";

/** Reports whether there is a new version and installs it on request. */
export function UpdatesDialog() {
  const { status, busy, progress, error, check, install, cancel } = useUpdates();
  const installing = progress !== null;

  const close = () => {
    cancel();
    useUpdates.setState({ open: false });
  };

  let message = "";
  if (installing) {
    message = progress === 100 ? "Installing…" : `Downloading… ${progress}%`;
  } else if (busy) {
    message = "Checking for updates…";
  } else if (status) {
    message = status.available
      ? `Version ${status.available} is available. You have ${status.current}.`
      : `You have the latest version, ${status.current}.`;
  }

  return (
    <Dialog open disablePointerDismissal onOpenChange={(open) => !open && !installing && close()}>
      <DialogContent className="flex max-h-[80vh] flex-col sm:max-w-md">
        <DialogHeader>
          <DialogTitle>Updates</DialogTitle>
        </DialogHeader>
        <DialogBody className="flex flex-col gap-3 text-sm">
          <output className="flex items-center gap-2">
            {busy && <Spinner />}
            {message}
          </output>
          {status?.available && status.notes && (
            <pre className="max-h-60 overflow-auto rounded-lg bg-muted p-2 text-xs whitespace-pre-wrap select-text">
              {status.notes}
            </pre>
          )}
          {error && <p className="text-destructive select-text">{error}</p>}
        </DialogBody>
        <DialogFooter>
          {installing ? (
            // The installation itself cannot be stopped.
            <Button variant="outline" disabled={progress === 100} onClick={cancel}>
              Cancel
            </Button>
          ) : (
            <>
              <Button variant="outline" onClick={close}>
                Close
              </Button>
              {status?.available ? (
                <Button
                  // Restarting loses whatever was not saved.
                  onClick={() =>
                    useTabs.getState().guard(
                      () => true,
                      () => void install(),
                    )
                  }
                >
                  Install and restart
                </Button>
              ) : (
                <Button disabled={busy !== null} onClick={() => void check()}>
                  Check again
                </Button>
              )}
            </>
          )}
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
