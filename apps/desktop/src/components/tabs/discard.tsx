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

import { useMessages } from "../../stores/locale";
import { useTabs } from "../../stores/tabs";

const close = () => useTabs.setState({ discarding: null });

/** Asks before an action that would lose pending changes. */
export function DiscardDialog() {
  const discarding = useTabs((state) => state.discarding);
  const t = useMessages();

  return (
    <AlertDialog open={discarding !== null} onOpenChange={(open) => !open && close()}>
      <AlertDialogContent>
        <AlertDialogHeader>
          <AlertDialogTitle>{t.tabs.discard.title}</AlertDialogTitle>
        </AlertDialogHeader>
        <AlertDialogDescription>{t.tabs.discard.body}</AlertDialogDescription>
        <AlertDialogFooter>
          <AlertDialogCancel>{t.common.cancel}</AlertDialogCancel>
          <AlertDialogAction
            variant="destructive"
            onClick={() => {
              close();
              discarding?.();
            }}
          >
            {t.tabs.discard.confirm}
          </AlertDialogAction>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  );
}
