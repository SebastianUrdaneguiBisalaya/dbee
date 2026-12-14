import { useVirtualizer } from "@tanstack/react-virtual";
import { ChevronRight, Eye, Table2 } from "lucide-react";
import { useMemo, useRef } from "react";

import { cn } from "@dbee/ui/lib/utils";

import type { ConnectionId, TableSummary } from "../../ipc";
import { useConnections } from "../../stores/connections";
import { useMessages } from "../../stores/locale";
import { useSchema, type Explorer } from "../../stores/schema";
import { activeTab, sameTable, useTabs } from "../../stores/tabs";

type Row =
  | { type: "schema"; schema: string; expanded: boolean }
  | { type: "table"; summary: TableSummary };

const ROW_HEIGHT = 28;

/**
 * The tree as a flat list. A search opens every schema that has a match;
 * `home`, the database of a MySQL connection, starts open.
 */
const toRows = ({ objects, search, expanded }: Explorer, home: string | null): Row[] => {
  if (objects.status !== "ready") return [];
  const { schemas, tables } = objects.data;
  const groups = new Map<string, TableSummary[]>(schemas.map((schema) => [schema, []]));
  const needle = search.trim().toLowerCase();
  for (const summary of tables) {
    const { schema, name } = summary.table;
    const group = groups.get(schema ?? "") ?? [];
    groups.set(schema ?? "", group);
    if (`${schema ?? ""}.${name}`.toLowerCase().includes(needle)) group.push(summary);
  }

  const rows: Row[] = [];
  for (const [schema, group] of groups) {
    if (needle && group.length === 0) continue;
    const open =
      needle !== "" ||
      (expanded[schema] ??
        (schema === "public" || schema === "main" || schema === home || groups.size === 1));
    rows.push({ type: "schema", schema, expanded: open });
    if (!open) continue;
    for (const summary of group) rows.push({ type: "table", summary });
  }
  return rows;
};

/** Schemas with their tables and views. */
export function SchemaTree({ id, explorer }: { id: ConnectionId; explorer: Explorer }) {
  const openTab = useTabs((state) => state.open);
  const selected = useTabs((state) => activeTab(state, id)?.table ?? undefined);
  const toggle = useSchema((state) => state.toggle);
  const scroller = useRef<HTMLDivElement>(null);
  const home = useConnections((state) => {
    const params = state.connections.find((connection) => connection.id === id)?.params;
    return params?.kind === "mysql" ? params.database : null;
  });
  const rows = useMemo(() => toRows(explorer, home), [explorer, home]);
  const t = useMessages().schema.tree;
  // The React Compiler is not used, so nothing memoizes what it returns.
  // oxlint-disable-next-line react/incompatible-library
  const virtualizer = useVirtualizer({
    count: rows.length,
    getScrollElement: () => scroller.current,
    estimateSize: () => ROW_HEIGHT,
    overscan: 10,
  });

  if (rows.length === 0) {
    return (
      <p className="p-3 text-sm text-muted-foreground">{explorer.search ? t.notFound : t.empty}</p>
    );
  }

  return (
    <div ref={scroller} className="min-h-0 flex-1 overflow-auto">
      <ul className="relative" style={{ height: virtualizer.getTotalSize() }}>
        {virtualizer.getVirtualItems().map(({ index, start }) => {
          const row = rows[index];
          if (!row) return null;
          const schema = row.type === "schema";
          const label = schema ? row.schema : row.summary.table.name;
          const Icon = schema ? ChevronRight : row.summary.kind === "view" ? Eye : Table2;
          return (
            <li
              key={schema ? row.schema : JSON.stringify(row.summary.table)}
              className="absolute inset-x-0 top-0 px-1"
              style={{ height: ROW_HEIGHT, transform: `translateY(${start}px)` }}
            >
              <button
                type="button"
                title={schema || row.summary.kind === "table" ? label : t.view(label)}
                aria-expanded={schema ? row.expanded : undefined}
                aria-current={!schema && selected && sameTable(selected, row.summary.table)}
                onClick={() =>
                  schema
                    ? toggle(id, row.schema, !row.expanded)
                    : openTab(id, row.summary.table, row.summary.kind)
                }
                className={cn(
                  "flex size-full items-center gap-1.5 rounded-md px-2 text-left text-sm outline-none hover:bg-muted focus-visible:ring-3 focus-visible:ring-ring/50 aria-current:bg-muted aria-current:font-medium",
                  !schema && "pl-7",
                )}
              >
                <Icon
                  className={cn(
                    "size-3.5 shrink-0 text-muted-foreground",
                    schema && row.expanded && "rotate-90",
                  )}
                />
                <span className="truncate">{label}</span>
              </button>
            </li>
          );
        })}
      </ul>
    </div>
  );
}
