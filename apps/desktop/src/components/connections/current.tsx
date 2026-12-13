import { ChevronDown, Lock } from "lucide-react";

import { databaseNames } from "#components/connections/database-icon";
import { EnvironmentBadge } from "#components/connections/environment-badge";
import { colorClasses, tintClasses } from "#lib/colors";
import { Badge } from "@dbee/ui/components/badge";
import { Button } from "@dbee/ui/components/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@dbee/ui/components/dropdown-menu";
import { cn } from "@dbee/ui/lib/utils";

import { useConnections } from "../../stores/connections";
import { useMessages } from "../../stores/locale";
import { useTabs } from "../../stores/tabs";

/** The selected connection in the header, with the actions reachable by keyboard. */
export function CurrentConnection() {
  const connection = useConnections((state) =>
    state.connections.find(({ id }) => id === state.selected),
  );
  const open = useConnections((state) => connection && state.links[connection.id] !== undefined);
  const disconnect = useConnections((state) => state.disconnect);
  const guard = useTabs((state) => state.guard);
  const t = useMessages().common;
  if (!connection) return null;
  const { id, name, color, environment, params, readOnly } = connection;

  return (
    <div className="flex min-w-0 items-center gap-2">
      {/* Across the whole header, which is its positioned parent. */}
      {color && (
        <span
          aria-hidden
          className={cn("pointer-events-none absolute inset-x-0 top-0 h-1", colorClasses[color])}
        />
      )}
      <DropdownMenu>
        <DropdownMenuTrigger
          render={
            <Button
              variant="ghost"
              size="sm"
              className={cn("min-w-0", color && tintClasses[color])}
            />
          }
        >
          {color && <span className={cn("size-2 shrink-0 rounded-full", colorClasses[color])} />}
          <span className="truncate">
            {name} · {databaseNames[params.kind]}
          </span>
          <ChevronDown data-icon="inline-end" />
        </DropdownMenuTrigger>
        <DropdownMenuContent>
          {open && (
            <DropdownMenuItem
              onClick={() =>
                guard(
                  (tab) => tab.connection === id,
                  () => void disconnect(id),
                )
              }
            >
              {t.disconnect}
            </DropdownMenuItem>
          )}
          <DropdownMenuItem onClick={() => useConnections.setState({ editing: connection })}>
            {t.edit}
          </DropdownMenuItem>
          <DropdownMenuItem
            variant="destructive"
            onClick={() => useConnections.setState({ deleting: connection })}
          >
            {t.delete}
          </DropdownMenuItem>
        </DropdownMenuContent>
      </DropdownMenu>
      {environment && <EnvironmentBadge environment={environment} color={color} />}
      {readOnly && (
        <Badge variant="outline" className="rounded-[min(var(--radius-md),12px)]">
          <Lock data-icon="inline-start" />
          {t.readOnly}
        </Badge>
      )}
    </div>
  );
}
