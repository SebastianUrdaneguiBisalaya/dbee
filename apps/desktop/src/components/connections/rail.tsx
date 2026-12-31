import { DatabaseZap, MessagesSquare, Plus, Server } from "lucide-react";

import { DatabaseIcon, databaseNames } from "#components/connections/database-icon";
import { colorClasses } from "#lib/colors";
import { keysOf } from "#lib/shortcuts";
import { Button } from "@dbee/ui/components/button";
import {
  ContextMenu,
  ContextMenuContent,
  ContextMenuItem,
  ContextMenuTrigger,
} from "@dbee/ui/components/context-menu";
import { cn } from "@dbee/ui/lib/utils";

import { useConnections } from "../../stores/connections";
import { useDocker, useLocalDatabases } from "../../stores/docker";
import { useMessages } from "../../stores/locale";
import { toggleChat, usePanels } from "../../stores/panels";
import { useTabs } from "../../stores/tabs";

/** One button per saved connection. Right click for more actions. */
export function ConnectionRail() {
  const { connections, links, selected, open, disconnect } = useConnections();

  const chat = usePanels((state) => state.chat);
  const guard = useTabs((state) => state.guard);
  const t = useMessages();

  return (
    <nav
      aria-label={t.connections.rail}
      className="flex w-14 shrink-0 flex-col border-r bg-sidebar"
    >
      <div className="flex min-h-0 flex-1 flex-col items-center gap-2 overflow-y-auto py-2">
        {connections.map((connection) => {
          const { id, name, color, params } = connection;
          const connected = links[id]?.status === "connected";
          const label = `${name} · ${databaseNames[params.kind]}`;
          return (
            <ContextMenu key={id}>
              <ContextMenuTrigger
                render={
                  <button
                    type="button"
                    title={label}
                    aria-label={connected ? t.connections.connected(label) : label}
                    aria-current={!chat && selected === id}
                    onClick={() => void open(id)}
                  />
                }
                className="relative flex size-10 shrink-0 items-center justify-center rounded-lg border border-transparent outline-none hover:bg-muted focus-visible:ring-3 focus-visible:ring-ring/50 aria-current:border-border aria-current:bg-muted"
              >
                <DatabaseIcon
                  kind={params.kind}
                  className={cn("size-5", !connected && "opacity-50 grayscale")}
                />
                {color && (
                  <span
                    className={cn(
                      "absolute right-1 bottom-1 size-2 rounded-full",
                      colorClasses[color],
                    )}
                  />
                )}
              </ContextMenuTrigger>
              <ContextMenuContent>
                {links[id] && (
                  <ContextMenuItem
                    onClick={() =>
                      guard(
                        (tab) => tab.connection === id,
                        () => void disconnect(id),
                      )
                    }
                  >
                    {t.common.disconnect}
                  </ContextMenuItem>
                )}
                <ContextMenuItem onClick={() => useConnections.setState({ editing: connection })}>
                  {t.common.edit}
                </ContextMenuItem>
                <ContextMenuItem
                  variant="destructive"
                  onClick={() => useConnections.setState({ deleting: connection })}
                >
                  {t.common.delete}
                </ContextMenuItem>
              </ContextMenuContent>
            </ContextMenu>
          );
        })}
        <Button
          variant="outline"
          size="icon-lg"
          aria-label={t.common.newConnection}
          title={t.common.newConnection}
          onClick={() => useConnections.setState({ editing: "new" })}
        >
          <Plus />
        </Button>
        <Button
          variant="outline"
          size="icon-lg"
          aria-label={t.common.newDatabase}
          title={t.common.newDatabase}
          onClick={() => void useDocker.getState().show()}
        >
          <DatabaseZap />
        </Button>
        <Button
          variant="outline"
          size="icon-lg"
          aria-label={t.common.localDatabases}
          title={t.common.localDatabases}
          onClick={() => void useLocalDatabases.getState().show()}
        >
          <Server />
        </Button>
      </div>
      <div className="flex shrink-0 justify-center border-t py-2">
        <Button
          variant={chat ? "default" : "ghost"}
          size="icon-lg"
          aria-label={t.chat.title}
          aria-pressed={chat}
          title={`${t.chat.title} (${keysOf("chat")})`}
          onClick={toggleChat}
        >
          <MessagesSquare />
        </Button>
      </div>
    </nav>
  );
}
