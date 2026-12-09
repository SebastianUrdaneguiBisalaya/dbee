import { Lock } from "lucide-react";

import { useConnections } from "../stores/connections";

export function StatusBar() {
  const connection = useConnections((state) =>
    state.connections.find(({ id }) => id === state.selected),
  );
  const params = connection?.params;
  // "Prefer" may end up unencrypted, so it is not claimed.
  const encrypted =
    (params?.kind === "postgres" && (params.tls === "require" || params.tls === "verify-full")) ||
    (params?.kind === "redis" && params.tls);

  return (
    <footer className="flex h-9 shrink-0 items-center gap-4 border-t bg-sidebar px-3 text-xs text-muted-foreground">
      {encrypted && (
        <span className="flex items-center gap-1">
          <Lock className="size-3" />
          TLS
        </span>
      )}
      {connection?.ssh && <span>SSH {connection.ssh.host}</span>}
    </footer>
  );
}
