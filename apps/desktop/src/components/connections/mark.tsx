import { EnvironmentBadge } from "#components/connections/environment-badge";
import { colorClasses, tintClasses } from "#lib/colors";
import { cn } from "@dbee/ui/lib/utils";

import type { ConnectionId } from "../../ipc";
import { useConnections } from "../../stores/connections";

/** Names a marked connection where a change is confirmed, so its environment is not missed. */
export function ConnectionMark({ id }: { id: ConnectionId }) {
  const connection = useConnections((state) => state.connections.find((item) => item.id === id));
  if (!connection || (!connection.color && !connection.environment)) return null;
  const { name, color, environment } = connection;

  return (
    <p
      className={cn(
        "flex items-center gap-2 rounded-lg px-2 py-1.5 font-medium",
        color ? tintClasses[color] : "bg-muted",
      )}
    >
      {color && (
        <span aria-hidden className={cn("size-2.5 shrink-0 rounded-full", colorClasses[color])} />
      )}
      <span className="truncate">{name}</span>
      {environment && <EnvironmentBadge environment={environment} color={color} />}
    </p>
  );
}
