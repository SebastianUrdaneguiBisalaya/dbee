import { Eye, Network, Play, Plus, Table2, X } from "lucide-react";

import { fullName } from "#components/schema/structure";
import { cn } from "@dbee/ui/lib/utils";

import type { ConnectionId } from "../../ipc";
import { useMessages } from "../../stores/locale";
import { hasUnsaved, tabTitle, useTabs, type Tab } from "../../stores/tabs";

// The same icons as the sidebar, so a tab is easy to match with its table.
const iconOf = ({ table, kind, diagram }: Tab) =>
  diagram ? Network : table ? (kind === "view" ? Eye : Table2) : Play;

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
  const t = useMessages();

  return (
    <nav
      aria-label={t.tabs.bar.label}
      className="flex shrink-0 overflow-x-auto border-b bg-sidebar"
    >
      {tabs
        .filter((tab) => tab.connection === connection)
        .map((tab) => {
          const { id, table } = tab;
          const title = tabTitle(tab, t.tabs.queryTitle);
          const name = table ? fullName(table) : title;
          const Icon = iconOf(tab);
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
                className={cn("flex max-w-56 items-center gap-1.5 px-3 py-1.5 text-sm", focus)}
              >
                <Icon aria-hidden className="size-3.5 shrink-0 text-muted-foreground" />
                <span className="truncate">{title}</span>
                {hasUnsaved(tab) && (
                  <span className="size-1.5 shrink-0 rounded-full bg-primary">
                    <span className="sr-only">{t.tabs.bar.unsaved}</span>
                  </span>
                )}
              </button>
              <button
                type="button"
                aria-label={t.tabs.bar.close(name)}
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
        aria-label={t.common.newQuery}
        title={t.common.newQuery}
        onClick={() => void newQuery(connection)}
        className={cn("shrink-0 px-2 text-muted-foreground hover:text-foreground", focus)}
      >
        <Plus className="size-4" />
      </button>
    </nav>
  );
}
