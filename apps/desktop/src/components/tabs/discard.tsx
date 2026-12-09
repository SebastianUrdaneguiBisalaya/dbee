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

import { useTabs } from "../../stores/tabs";

const close = () => useTabs.setState({ discarding: null });

/** Asks before an action that would lose pending changes. */
export function DiscardDialog() {
  const discarding = useTabs((state) => state.discarding);

  return (
    <AlertDialog open={discarding !== null} onOpenChange={(open) => !open && close()}>
      <AlertDialogContent>
        <AlertDialogHeader>
          <AlertDialogTitle>Discard unsaved work?</AlertDialogTitle>
        </AlertDialogHeader>
        <AlertDialogDescription>
          Pending changes and open transactions are not saved in the database and will be lost.
        </AlertDialogDescription>
        <AlertDialogFooter>
          <AlertDialogCancel>Cancel</AlertDialogCancel>
          <AlertDialogAction
            variant="destructive"
            onClick={() => {
              close();
              discarding?.();
            }}
          >
            Discard
          </AlertDialogAction>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  );
}
