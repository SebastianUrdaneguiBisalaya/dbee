import { Database } from "lucide-react";

import { Postgresql } from "@dbee/ui/components/svgs/postgresql";
import { Redis } from "@dbee/ui/components/svgs/redis";

import type { ConnectionParams } from "../../ipc";

export const databaseNames: Record<ConnectionParams["kind"], string> = {
  postgres: "PostgreSQL",
  mysql: "MySQL",
  sqlite: "SQLite",
  redis: "Redis",
};

export function DatabaseIcon({
  kind,
  className,
}: {
  kind: ConnectionParams["kind"];
  className?: string;
}) {
  if (kind === "postgres") return <Postgresql className={className} aria-hidden />;
  if (kind === "redis") return <Redis className={className} aria-hidden />;
  return <Database className={className} aria-hidden />;
}
