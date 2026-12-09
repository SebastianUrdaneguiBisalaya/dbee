import { Handle, Position, type Node, type NodeProps } from "@xyflow/react";
import { Eye, KeyRound, Link2, Table2 } from "lucide-react";
import { memo } from "react";

import { HEADER_HEIGHT, NODE_WIDTH, ROW_HEIGHT } from "#lib/diagram";
import { cn } from "@dbee/ui/lib/utils";

import type { DiagramTable } from "../../ipc";
import { useMessages } from "../../stores/locale";

export type TableNodeData = {
  table: DiagramTable;
  /** Columns that are part of a foreign key. */
  foreign: ReadonlySet<string>;
};
export type TableNode = Node<TableNodeData, "table">;

/** Where an edge meets a column: `side` is where it leaves or enters. */
export const handleId = (kind: "source" | "target", side: "left" | "right", column: string) =>
  `${kind}:${side}:${column}`;

// Edges only attach; they are never drawn by hand.
const hidden = "!size-1.5 !min-w-0 !min-h-0 !border-0 !bg-transparent";

function Handles({ column }: { column: string }) {
  return (
    <>
      {(["left", "right"] as const).map((side) => (
        <Handle
          key={`source-${side}`}
          type="source"
          id={handleId("source", side, column)}
          position={side === "left" ? Position.Left : Position.Right}
          isConnectable={false}
          className={hidden}
        />
      ))}
      {(["left", "right"] as const).map((side) => (
        <Handle
          key={`target-${side}`}
          type="target"
          id={handleId("target", side, column)}
          position={side === "left" ? Position.Left : Position.Right}
          isConnectable={false}
          className={hidden}
        />
      ))}
    </>
  );
}

/** A table with its columns. Its size is fixed, so the layout needs no measuring. */
export const TableNodeView = memo(function TableNodeView({ data, selected }: NodeProps<TableNode>) {
  const { table, foreign } = data;
  const t = useMessages().diagram;
  const Icon = table.kind === "view" ? Eye : Table2;

  return (
    <div
      style={{ width: NODE_WIDTH }}
      className={cn(
        "overflow-hidden rounded-md border bg-card text-card-foreground shadow-sm transition-shadow",
        selected && "border-primary ring-2 ring-primary/30",
      )}
    >
      <div
        style={{ height: HEADER_HEIGHT }}
        className="relative flex items-center gap-1.5 border-b bg-muted px-2.5 text-sm font-medium"
      >
        <Icon aria-hidden className="size-3.5 shrink-0 text-muted-foreground" />
        <span className="truncate" title={table.table.name}>
          {table.table.name}
        </span>
        {table.kind === "view" && (
          <span className="ml-auto shrink-0 text-xs font-normal text-muted-foreground">
            {t.view}
          </span>
        )}
        {table.columns.length === 0 && <Handles column="" />}
      </div>
      {table.columns.map((column) => {
        const key = column.primaryKey;
        const link = !key && foreign.has(column.name);
        return (
          <div
            key={column.name}
            style={{ height: ROW_HEIGHT }}
            className="relative flex items-center gap-1.5 border-b border-border/50 px-2.5 text-xs last:border-b-0"
          >
            <span className="flex w-3.5 shrink-0 justify-center text-primary">
              {key && <KeyRound aria-label={t.primaryKey} className="size-3" />}
              {link && <Link2 aria-label={t.foreignKey} className="size-3" />}
            </span>
            <span className={cn("truncate", key && "font-medium")} title={column.name}>
              {column.name}
            </span>
            <span
              className="ml-auto max-w-[45%] shrink-0 truncate font-mono text-[11px] text-muted-foreground"
              title={column.typeName}
            >
              {column.typeName}
              {column.nullable ? "?" : ""}
            </span>
            <Handles column={column.name} />
          </div>
        );
      })}
    </div>
  );
});
