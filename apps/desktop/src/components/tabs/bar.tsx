import { X } from "lucide-react";

import { fullName } from "#components/schema/structure";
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
import { cn } from "@dbee/ui/lib/utils";

import type { ConnectionId } from "../../ipc";
import { isDirty, useTabs } from "../../stores/tabs";

const focus =
  "outline-none focus-visible:ring-2 focus-visible:ring-ring/50 focus-visible:ring-inset";

/** The open tabs of a connection. */
export function TabBar({ connection }: { connection: ConnectionId }) {
  const tabs = useTabs((state) => state.tabs);
  const active = useTabs((state) => state.active[connection]);
  const activate = useTabs((state) => state.activate);
  const close = useTabs((state) => state.close);
  const closing = useTabs((state) => state.closing);

  return (
    <nav aria-label="Tabs" className="flex shrink-0 overflow-x-auto border-b bg-sidebar">
      {tabs
        .filter((tab) => tab.connection === connection)
        .map((tab) => {
          const { id, table } = tab;
          return (
            <div
              key={id}
              className={cn(
                "flex shrink-0 items-center border-r pr-1",
                id === active && "bg-muted",
              )}
            >
              <button
                type="button"
                title={fullName(table)}
                aria-current={id === active}
                onClick={() => activate(id)}
                className={cn("max-w-48 truncate px-3 py-1.5 text-sm", focus)}
              >
                {table.name}
                {isDirty(tab) && <span aria-label="has pending changes"> •</span>}
              </button>
              <button
                type="button"
                aria-label={`Close ${fullName(table)}`}
                onClick={() => (isDirty(tab) ? useTabs.setState({ closing: id }) : close(id))}
                className={cn("rounded p-0.5 text-muted-foreground hover:text-foreground", focus)}
              >
                <X className="size-3.5" />
              </button>
            </div>
          );
        })}
      <AlertDialog
        open={closing !== null}
        onOpenChange={(open) => !open && useTabs.setState({ closing: null })}
      >
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>Discard pending changes?</AlertDialogTitle>
          </AlertDialogHeader>
          <AlertDialogDescription>
            The changes of this tab were not applied to the database.
          </AlertDialogDescription>
          <AlertDialogFooter>
            <AlertDialogCancel>Cancel</AlertDialogCancel>
            <AlertDialogAction
              variant="destructive"
              onClick={() => {
                if (closing) close(closing);
                useTabs.setState({ closing: null });
              }}
            >
              Discard and close
            </AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </nav>
  );
}
