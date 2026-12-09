import {
  ChevronDown,
  Download,
  Eye,
  KeyRound,
  LayoutGrid,
  Link2,
  Maximize,
  Minus,
  Plus,
  RefreshCw,
  Table2,
} from "lucide-react";

import type { Messages } from "@dbee/i18n";
import { Button } from "@dbee/ui/components/button";
import { cn } from "@dbee/ui/lib/utils";

/** The sizes of a table in the app's diagram, so edges meet the same rows. */
const NODE_WIDTH = 228;
const HEADER_HEIGHT = 34;
const ROW_HEIGHT = 24;

type Column = { name: string; type: string; key?: "primary" | "foreign"; nullable?: boolean };
type Table = { name: string; view?: boolean; x: number; y: number; columns: Column[] };
type Relation = { from: string; column: string; to: string; target: string };

/** Sample schema of a shop, laid out as dagre does: each key points to the right. */
const tables: Table[] = [
  {
    name: "payments",
    x: 40,
    y: 40,
    columns: [
      { name: "id", type: "bigint", key: "primary" },
      { name: "order_id", type: "bigint", key: "foreign" },
      { name: "amount", type: "numeric(10,2)" },
      { name: "method", type: "text" },
      { name: "paid_at", type: "timestamptz", nullable: true },
    ],
  },
  {
    name: "shipments",
    x: 40,
    y: 236,
    columns: [
      { name: "id", type: "bigint", key: "primary" },
      { name: "order_id", type: "bigint", key: "foreign" },
      { name: "carrier", type: "text" },
      { name: "tracking", type: "text", nullable: true },
      { name: "shipped_at", type: "timestamptz", nullable: true },
    ],
  },
  {
    name: "reviews",
    x: 40,
    y: 432,
    columns: [
      { name: "id", type: "bigint", key: "primary" },
      { name: "product_id", type: "bigint", key: "foreign" },
      { name: "customer_id", type: "bigint", key: "foreign" },
      { name: "rating", type: "smallint" },
      { name: "body", type: "text", nullable: true },
    ],
  },
  {
    name: "order_items",
    x: 340,
    y: 150,
    columns: [
      { name: "id", type: "bigint", key: "primary" },
      { name: "order_id", type: "bigint", key: "foreign" },
      { name: "product_id", type: "bigint", key: "foreign" },
      { name: "quantity", type: "integer" },
      { name: "price", type: "numeric(10,2)" },
    ],
  },
  {
    name: "orders",
    x: 640,
    y: 60,
    columns: [
      { name: "id", type: "bigint", key: "primary" },
      { name: "customer_id", type: "bigint", key: "foreign" },
      { name: "status", type: "text" },
      { name: "total", type: "numeric(10,2)" },
      { name: "created_at", type: "timestamptz" },
    ],
  },
  {
    name: "products",
    x: 640,
    y: 330,
    columns: [
      { name: "id", type: "bigint", key: "primary" },
      { name: "category_id", type: "bigint", key: "foreign", nullable: true },
      { name: "name", type: "text" },
      { name: "sku", type: "varchar(32)" },
      { name: "price", type: "numeric(10,2)" },
    ],
  },
  {
    name: "customers",
    x: 960,
    y: 40,
    columns: [
      { name: "id", type: "bigint", key: "primary" },
      { name: "name", type: "text" },
      { name: "email", type: "text" },
      { name: "created_at", type: "timestamptz" },
    ],
  },
  {
    name: "categories",
    x: 960,
    y: 330,
    columns: [
      { name: "id", type: "bigint", key: "primary" },
      { name: "parent_id", type: "bigint", key: "foreign", nullable: true },
      { name: "name", type: "text" },
    ],
  },
  {
    name: "monthly_revenue",
    view: true,
    x: 960,
    y: 506,
    columns: [
      { name: "month", type: "date", nullable: true },
      { name: "revenue", type: "numeric", nullable: true },
    ],
  },
];

const relations: Relation[] = [
  { from: "payments", column: "order_id", to: "orders", target: "id" },
  { from: "shipments", column: "order_id", to: "orders", target: "id" },
  { from: "order_items", column: "order_id", to: "orders", target: "id" },
  { from: "order_items", column: "product_id", to: "products", target: "id" },
  { from: "reviews", column: "product_id", to: "products", target: "id" },
  { from: "reviews", column: "customer_id", to: "customers", target: "id" },
  { from: "orders", column: "customer_id", to: "customers", target: "id" },
  { from: "products", column: "category_id", to: "categories", target: "id" },
  { from: "categories", column: "parent_id", to: "categories", target: "id" },
];

/** The table the user clicked: its relations stand out, as in the app. */
const SELECTED = "orders";

const byName = new Map(tables.map((table) => [table.name, table]));

const rowY = (table: Table, column: string) =>
  table.y +
  HEADER_HEIGHT +
  table.columns.findIndex(({ name }) => name === column) * ROW_HEIGHT +
  ROW_HEIGHT / 2;

// The same sides the app picks: out of the side that faces the other table.
const pathOf = ({ from, column, to, target }: Relation) => {
  const source = byName.get(from);
  const end = byName.get(to);
  if (!source || !end) return null;
  const y1 = rowY(source, column);
  const y2 = rowY(end, target);
  if (source === end) {
    const x = source.x + NODE_WIDTH;
    return `M${x},${y1} C${x + 48},${y1} ${x + 48},${y2} ${x},${y2}`;
  }
  const x1 = source.x + NODE_WIDTH;
  const x2 = end.x;
  const bend = Math.max(40, (x2 - x1) / 2);
  return `M${x1},${y1} C${x1 + bend},${y1} ${x2 - bend},${y2} ${x2},${y2}`;
};

function Node({ table, t }: { table: Table; t: Messages["desktop"]["diagram"] }) {
  const Icon = table.view ? Eye : Table2;
  return (
    <div
      style={{ left: table.x, top: table.y, width: NODE_WIDTH }}
      className={cn(
        "absolute overflow-hidden rounded-md border bg-card text-card-foreground shadow-sm",
        table.name === SELECTED && "border-primary ring-2 ring-primary/30",
      )}
    >
      <div
        style={{ height: HEADER_HEIGHT }}
        className="flex items-center gap-1.5 border-b bg-muted px-2.5 text-sm font-medium"
      >
        <Icon className="size-3.5 shrink-0 text-muted-foreground" />
        <span className="truncate">{table.name}</span>
        {table.view && (
          <span className="ml-auto shrink-0 text-xs font-normal text-muted-foreground">
            {t.view}
          </span>
        )}
      </div>
      {table.columns.map(({ name, type, key, nullable }) => (
        <div
          key={name}
          style={{ height: ROW_HEIGHT }}
          className="flex items-center gap-1.5 border-b border-border/50 px-2.5 text-xs last:border-b-0"
        >
          <span className="flex w-3.5 shrink-0 justify-center text-primary">
            {key === "primary" && <KeyRound className="size-3" />}
            {key === "foreign" && <Link2 className="size-3" />}
          </span>
          <span className={cn("truncate", key === "primary" && "font-medium")}>{name}</span>
          <span className="ml-auto shrink-0 truncate font-mono text-[11px] text-muted-foreground">
            {type}
            {nullable ? "?" : ""}
          </span>
        </div>
      ))}
    </div>
  );
}

/** The overview in the corner: each table as a block, with the visible area. */
function MiniMap() {
  const scale = 0.14;
  return (
    <div className="absolute right-4 bottom-4 h-[104px] w-[196px] overflow-hidden rounded-md border bg-card">
      {tables.map((table) => (
        <span
          key={table.name}
          className="absolute rounded-[2px] bg-border"
          style={{
            left: 12 + table.x * scale,
            top: 10 + table.y * scale,
            width: NODE_WIDTH * scale,
            height: (HEADER_HEIGHT + table.columns.length * ROW_HEIGHT) * scale,
          }}
        />
      ))}
    </div>
  );
}

function Controls() {
  return (
    <div className="absolute bottom-4 left-4 flex flex-col overflow-hidden rounded-md border bg-card shadow-sm">
      {[Plus, Minus, Maximize].map((Icon, index) => (
        <span
          key={Icon.displayName ?? index}
          className="flex size-7 items-center justify-center border-b last:border-b-0"
        >
          <Icon className="size-3.5" />
        </span>
      ))}
    </div>
  );
}

/** The diagram tab of the app, with a sample schema instead of React Flow. */
export function DiagramMockup({ t }: { t: Messages["desktop"] }) {
  const d = t.diagram;
  return (
    <section className="flex min-h-0 flex-1 flex-col">
      <div className="flex shrink-0 items-center gap-2 border-b px-3 py-1">
        <h1 className="truncate text-sm font-medium">{d.label("public")}</h1>
        <span className="truncate text-xs text-muted-foreground">
          {d.tables(tables.length)} · {d.relations(relations.length)}
        </span>
        <span className="mr-auto" />
        <Button variant="ghost" size="sm">
          <LayoutGrid data-icon="inline-start" />
          {d.resetLayout}
        </Button>
        <Button variant="ghost" size="sm">
          <Download data-icon="inline-start" />
          {d.export}
          <ChevronDown data-icon="inline-end" />
        </Button>
        <Button variant="ghost" size="icon-sm" aria-label={d.refresh}>
          <RefreshCw />
        </Button>
      </div>
      <div
        className="relative min-h-0 flex-1 overflow-hidden"
        style={{
          backgroundImage:
            "radial-gradient(color-mix(in oklch, var(--muted-foreground) 35%, transparent) 1px, transparent 1px)",
          backgroundSize: "20px 20px",
        }}
      >
        <svg className="absolute inset-0 size-full overflow-visible" aria-hidden>
          {relations.map((relation) => {
            const path = pathOf(relation);
            if (!path) return null;
            const highlighted = relation.from === SELECTED || relation.to === SELECTED;
            return (
              <path
                key={`${relation.from}.${relation.column}`}
                d={path}
                fill="none"
                className={highlighted ? "stroke-primary" : "stroke-muted-foreground/60"}
                strokeWidth={highlighted ? 2 : 1.25}
              />
            );
          })}
        </svg>
        {tables.map((table) => (
          <Node key={table.name} table={table} t={d} />
        ))}
        <Controls />
        <MiniMap />
      </div>
    </section>
  );
}
