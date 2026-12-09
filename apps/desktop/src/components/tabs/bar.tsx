import { Plus, X } from "lucide-react";

import { fullName } from "#components/schema/structure";
import { cn } from "@dbee/ui/lib/utils";

import type { ConnectionId } from "../../ipc";
import { hasUnsaved, tabTitle, useTabs } from "../../stores/tabs";

const focus =
  "outline-none focus-visible:ring-2 focus-visible:ring-ring/50 focus-visible:ring-inset";

/** The open tabs of a connection. */
export function TabBar({ connection }: { connection: ConnectionId }) {
  const tabs = useTabs((state) => state.tabs);
  const active = useTabs((state) => state.active[connection]);
  const activate = useTabs((state) => state.activate);
  const close = useTabs((state) => state.close);
  const guard = useTabs((state) => state.guard);
  const newQuery = useTabs((state) => state.newQuery);

  return (
    <nav aria-label="Tabs" className="flex shrink-0 overflow-x-auto border-b bg-sidebar">
      {tabs
        .filter((tab) => tab.connection === connection)
        .map((tab) => {
          const { id, table } = tab;
          const title = tabTitle(tab);
          const name = table ? fullName(table) : title;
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
                title={name}
                aria-current={id === active}
                onClick={() => activate(id)}
                className={cn("max-w-48 truncate px-3 py-1.5 text-sm", focus)}
              >
                {title}
                {hasUnsaved(tab) && <span aria-label="has unsaved changes"> •</span>}
              </button>
              <button
                type="button"
                aria-label={`Close ${name}`}
                onClick={() =>
                  guard(
                    (other) => other.id === id,
                    () => close(id),
                  )
                }
                className={cn("rounded p-0.5 text-muted-foreground hover:text-foreground", focus)}
              >
                <X className="size-3.5" />
              </button>
            </div>
          );
        })}
      <button
        type="button"
        aria-label="New query"
        title="New query"
        onClick={() => void newQuery(connection)}
        className={cn("shrink-0 px-2 text-muted-foreground hover:text-foreground", focus)}
      >
        <Plus className="size-4" />
      </button>
    </nav>
  );
}
