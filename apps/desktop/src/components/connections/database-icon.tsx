import { Database } from "lucide-react";

import { MysqlIconDark } from "@dbee/ui/components/svgs/mysqlIconDark";
import { MysqlIconLight } from "@dbee/ui/components/svgs/mysqlIconLight";
import { Postgresql } from "@dbee/ui/components/svgs/postgresql";
import { Redis } from "@dbee/ui/components/svgs/redis";
import { cn } from "@dbee/ui/lib/utils";

import type { ConnectionParams } from "../../ipc";

export const databaseNames: Record<ConnectionParams["kind"], string> = {
  postgres: "PostgreSQL",
  mysql: "MySQL",
  sqlite: "SQLite",
  duckdb: "DuckDB",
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
  // The dark blue of the logo is lost on a dark background.
  if (kind === "mysql") {
    return (
      <>
        <MysqlIconLight className={cn(className, "dark:hidden")} aria-hidden />
        <MysqlIconDark className={cn(className, "hidden dark:block")} aria-hidden />
      </>
    );
  }
  return <Database className={className} aria-hidden />;
}
