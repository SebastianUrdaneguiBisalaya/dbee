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

import { useMessages } from "../stores/locale";
import { useTabs } from "../stores/tabs";
import { useUpdates } from "../stores/updates";

/** Reports whether there is a new version and installs it on request. */
export function UpdatesDialog() {
  const { status, busy, progress, error, check, install, cancel } = useUpdates();
  const installing = progress !== null;
  const t = useMessages();

  const close = () => {
    cancel();
    useUpdates.setState({ open: false });
  };

  let message = "";
  if (installing) {
    message = progress === 100 ? t.app.updates.installing : t.app.updates.downloading(progress);
  } else if (busy) {
    message = t.app.updates.checking;
  } else if (status) {
    message = status.available
      ? t.app.updates.available(status.available, status.current)
      : t.app.updates.latest(status.current);
  }

  return (
    <Dialog open disablePointerDismissal onOpenChange={(open) => !open && !installing && close()}>
      <DialogContent closeLabel={t.common.close} className="flex max-h-[80vh] flex-col sm:max-w-md">
        <DialogHeader>
          <DialogTitle>{t.app.updates.title}</DialogTitle>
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
              {t.common.cancel}
            </Button>
          ) : (
            <>
              <Button variant="outline" onClick={close}>
                {t.common.close}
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
                  {t.app.updates.install}
                </Button>
              ) : (
                <Button disabled={busy !== null} onClick={() => void check()}>
                  {t.app.updates.checkAgain}
                </Button>
              )}
            </>
          )}
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
