"use client";

import {
  ArrowDown,
  Ban,
  Check,
  ChevronDown,
  ChevronLeft,
  ChevronRight,
  ChevronsLeft,
  ChevronsRight,
  ChevronsUpDown,
  CircleArrowUp,
  CircleQuestionMark,
  Database,
  Download,
  Eye,
  History,
  KeyRound,
  Layers,
  Link,
  ListFilter,
  Lock,
  PanelBottom,
  PanelTop,
  Play,
  Plus,
  RefreshCw,
  RotateCcw,
  Rows2,
  Search,
  Settings,
  Sun,
  Table2,
  Timer,
  Trash2,
  Upload,
  X,
  type LucideIcon,
} from "lucide-react";
import type { ReactNode } from "react";

import { Badge } from "@dbee/ui/components/badge";
import { Button } from "@dbee/ui/components/button";
import { Input } from "@dbee/ui/components/input";
import { Kbd } from "@dbee/ui/components/kbd";
import { Label } from "@dbee/ui/components/label";
import { Separator } from "@dbee/ui/components/separator";
import { Postgresql } from "@dbee/ui/components/svgs/postgresql";
import { Redis } from "@dbee/ui/components/svgs/redis";
import { Switch } from "@dbee/ui/components/switch";
import { ToggleGroup, ToggleGroupItem } from "@dbee/ui/components/toggle-group";
import { cn } from "@dbee/ui/lib/utils";

const COLUMN_WIDTH = 180;

const columns = ["id", "customer", "email", "status", "total", "created_at"];

type Row = {
  cells: string[];
  state?: "inserted" | "deleted";
  changed?: number;
};

/** Sample data. Row states follow the pending changes bar: one insert, one update, one delete. */
const rows: Row[] = [
  { cells: ["", "Mia King", "mia@acme.com", "pending", "99.00", ""], state: "inserted" },
  { cells: ["10001", "Alice Johnson", "alice@acme.com", "paid", "129.00", "2026-11-20 14:32:17"] },
  { cells: ["10002", "Bob Smith", "bob@company.com", "paid", "249.00", "2026-11-20 13:50:12"] },
  { cells: ["10003", "Carol Davis", "carol@techco.com", "paid", "199.00", "2026-11-20 12:12:08"] },
  {
    cells: [
      "10004",
      "David Wilson",
      "david@startup.com",
      "pending",
      "89.00",
      "2026-11-20 11:47:33",
    ],
  },
  { cells: ["10005", "Emily Brown", "emily@acme.com", "paid", "499.00", "2026-11-20 10:21:05"] },
  {
    cells: ["10006", "Frank Miller", "frank@company.com", "paid", "159.00", "2026-11-20 09:33:21"],
    changed: 4,
  },
  {
    cells: ["10007", "Grace Lee", "grace@techco.com", "refunded", "229.00", "2026-11-20 08:17:42"],
    state: "deleted",
  },
  { cells: ["10008", "Henry Clark", "henry@startup.com", "paid", "119.00", "2026-11-20 07:55:12"] },
  { cells: ["10009", "Iris Lewis", "iris@acme.com", "paid", "349.00", "2026-11-19 20:44:11"] },
  { cells: ["10010", "Jack Walker", "jack@company.com", "paid", "279.00", "2026-11-19 19:38:27"] },
];

const focus =
  "outline-none focus-visible:ring-2 focus-visible:ring-ring/50 focus-visible:ring-inset";

function Header() {
  return (
    <header className="flex h-11 shrink-0 items-center gap-2 border-b pr-2.5 pl-4">
      <img src="/dbee-logo.png" alt="" className="size-5" />
      <span className="font-heading text-sm font-semibold">dbee</span>
      <div className="flex-1" />
      <Button variant="ghost" size="sm" className="min-w-0">
        <span className="size-2 shrink-0 rounded-full bg-green-500" />
        <span className="truncate">shop_staging · PostgreSQL</span>
        <ChevronDown data-icon="inline-end" />
      </Button>
      <div className="flex-1" />
      <Button
        variant="secondary"
        size="sm"
        className="w-44 justify-start text-muted-foreground"
        aria-label="Search"
      >
        <Search data-icon="inline-start" />
        <Kbd>⌘K</Kbd>
      </Button>
      <Button variant="ghost" size="icon-sm" aria-label="History">
        <History />
      </Button>
      <Button variant="ghost" size="icon-sm" aria-label="Switch theme">
        <Sun />
      </Button>
      <Button variant="ghost" size="icon-sm" aria-label="Check for updates">
        <CircleArrowUp />
      </Button>
      <Button variant="ghost" size="icon-sm" aria-label="Keyboard shortcuts">
        <CircleQuestionMark />
      </Button>
      <Button variant="ghost" size="icon-sm" aria-label="Settings" disabled>
        <Settings />
      </Button>
    </header>
  );
}

function Rail() {
  const item =
    "relative flex size-10 shrink-0 items-center justify-center rounded-lg border border-transparent";
  return (
    <nav
      aria-label="Connections"
      className="flex w-14 shrink-0 flex-col items-center gap-2 border-r bg-sidebar py-2"
    >
      <div className={cn(item, "border-border bg-muted")}>
        <Postgresql className="size-5" aria-hidden />
        <span className="absolute right-1 bottom-1 size-2 rounded-full bg-green-500" />
      </div>
      <div className={item}>
        <Database className="size-5 opacity-50 grayscale" aria-hidden />
        <span className="absolute right-1 bottom-1 size-2 rounded-full bg-blue-500" />
      </div>
      <div className={item}>
        <Redis className="size-5 opacity-50 grayscale" aria-hidden />
      </div>
      <Button variant="outline" size="icon-lg" aria-label="New connection">
        <Plus />
      </Button>
    </nav>
  );
}

type Entry = { name: string; kind: "schema" | "table" | "view"; open?: boolean; active?: boolean };

/** Schemas with their tables and views, as the app tree lists them. */
const tree: Entry[] = [
  { name: "public", kind: "schema", open: true },
  { name: "customers", kind: "table" },
  { name: "order_items", kind: "table" },
  { name: "orders", kind: "table", active: true },
  { name: "products", kind: "table" },
  { name: "reviews", kind: "table" },
  { name: "monthly_revenue", kind: "view" },
  { name: "top_customers", kind: "view" },
  { name: "billing", kind: "schema", open: true },
  { name: "invoices", kind: "table" },
  { name: "payments", kind: "table" },
  { name: "subscriptions", kind: "table" },
  { name: "analytics", kind: "schema" },
  { name: "information_schema", kind: "schema" },
  { name: "pg_catalog", kind: "schema" },
  { name: "pg_toast", kind: "schema" },
];

function Tree() {
  return (
    <ul className="min-h-0 flex-1 overflow-hidden px-1">
      {tree.map(({ name, kind, open, active }) => {
        const Icon = kind === "schema" ? ChevronRight : kind === "view" ? Eye : Table2;
        return (
          <li
            key={name}
            className={cn(
              "flex h-7 items-center gap-1.5 rounded-md px-2 text-sm",
              kind !== "schema" && "pl-7",
              active && "bg-muted font-medium",
            )}
          >
            <Icon
              className={cn(
                "size-3.5 shrink-0 text-muted-foreground",
                kind === "schema" && open && "rotate-90",
              )}
            />
            <span className="truncate">{name}</span>
          </li>
        );
      })}
    </ul>
  );
}

type Column = { name: string; type: string; key?: "primary" | "foreign" };

/** The columns of `orders`, as the structure panel lists them. */
const structure: Column[] = [
  { name: "id", type: "bigint not null", key: "primary" },
  { name: "customer_id", type: "bigint not null", key: "foreign" },
  { name: "email", type: "text" },
  { name: "status", type: "text not null" },
  { name: "total", type: "numeric(10,2)" },
  { name: "created_at", type: "timestamptz" },
];

function Section({ title, children }: { title: string; children?: ReactNode }) {
  return (
    <div>
      <div className="flex items-center gap-1 px-3 py-1 text-xs font-medium text-muted-foreground">
        <ChevronRight className={cn("size-3.5", children && "rotate-90")} />
        {title}
      </div>
      {children}
    </div>
  );
}

function StructurePanel() {
  const line = "flex items-center gap-2 px-3 py-0.5 text-xs";
  return (
    <section aria-label="Structure" className="flex flex-col border-t pb-2">
      <h2 className="px-3 pt-2 text-sm font-medium">Structure</h2>
      <p className="px-3 pb-1 text-xs text-muted-foreground">orders</p>
      <Section title={`Columns (${structure.length})`}>
        {structure.map(({ name, type, key }) => {
          const Icon = key === "primary" ? KeyRound : key === "foreign" ? Link : null;
          return (
            <div key={name} className={line}>
              <span className="flex size-3.5 shrink-0 items-center text-muted-foreground">
                {Icon && <Icon className="size-3.5" />}
              </span>
              <span className="truncate">{name}</span>
              <span className="ml-auto shrink-0 truncate text-muted-foreground">{type}</span>
            </div>
          );
        })}
      </Section>
      <Section title="Indexes (2)" />
      <Section title="Relations (2)" />
    </section>
  );
}

function Sidebar() {
  return (
    <aside aria-label="Database" className="flex w-64 shrink-0 flex-col border-r bg-sidebar">
      <div className="flex flex-col gap-2 px-2 pt-3">
        <h2 className="px-1 text-sm font-medium">Database</h2>
        <Button variant="outline" size="sm" className="w-full justify-start">
          <Layers data-icon="inline-start" />
          <span className="truncate">public</span>
          <ChevronsUpDown data-icon="inline-end" className="ml-auto" />
        </Button>
      </div>
      <div className="flex gap-1 border-b p-2">
        <Input type="search" aria-label="Search tables and views" placeholder="Search…" />
        <Button variant="ghost" size="icon" aria-label="Refresh">
          <RefreshCw />
        </Button>
      </div>
      <Tree />
      <Label className="border-t p-3">
        <Switch size="sm" checked />
        System schemas
      </Label>
      <StructurePanel />
    </aside>
  );
}

function Tab({
  icon: Icon,
  title,
  active,
  unsaved,
}: {
  icon: LucideIcon;
  title: string;
  active?: boolean;
  unsaved?: boolean;
}) {
  return (
    <div className={cn("flex shrink-0 items-center border-r pr-1", active && "bg-muted")}>
      <span className="flex items-center gap-1.5 px-3 py-1.5 text-sm">
        <Icon className="size-3.5 shrink-0 text-muted-foreground" />
        {title}
        {unsaved && <span className="size-1.5 shrink-0 rounded-full bg-primary" />}
      </span>
      <X className="mr-1 size-3.5 text-muted-foreground" />
    </div>
  );
}

function Tabs() {
  return (
    <nav aria-label="Tabs" className="flex shrink-0 overflow-x-auto border-b bg-sidebar">
      <Tab icon={Table2} title="orders" active unsaved />
      <Tab icon={Play} title="Query 1" />
      <Tab icon={Eye} title="monthly_revenue" />
      <span className={cn("shrink-0 px-2 py-1.5 text-muted-foreground", focus)}>
        <Plus className="size-4" />
      </span>
    </nav>
  );
}

function QueryToolbar() {
  return (
    <div className="flex shrink-0 items-center gap-2 border-b px-3 py-1.5">
      <Button size="sm">
        <Play data-icon="inline-start" />
        Run
        <Kbd className="bg-transparent text-current">⌘↵</Kbd>
      </Button>
      <Button variant="outline" size="sm" disabled>
        <Ban data-icon="inline-start" />
        Cancel
      </Button>
      <Separator orientation="vertical" className="h-4" />
      <Button variant="ghost" size="sm" disabled>
        <Lock data-icon="inline-start" />
        Begin
      </Button>
      <Button variant="ghost" size="sm">
        <Check data-icon="inline-start" />
        Commit
      </Button>
      <Button variant="ghost" size="sm">
        <RotateCcw data-icon="inline-start" />
        Rollback
      </Button>
      <Badge variant="secondary">
        <span className="size-1.5 rounded-full bg-primary" />
        In transaction
      </Badge>
      <Button variant="outline" size="sm">
        <Timer data-icon="inline-start" />
        30s (connection)
        <ChevronDown data-icon="inline-end" />
      </Button>
      <ToggleGroup
        size="sm"
        variant="outline"
        aria-label="Layout"
        value={["both"]}
        className="ml-auto"
      >
        <ToggleGroupItem value="editor" aria-label="Editor only">
          <PanelTop />
        </ToggleGroupItem>
        <ToggleGroupItem value="both" aria-label="Editor and rows">
          <Rows2 />
        </ToggleGroupItem>
        <ToggleGroupItem value="results" aria-label="Rows only">
          <PanelBottom />
        </ToggleGroupItem>
      </ToggleGroup>
    </div>
  );
}

/** SQL lines, with keywords tinted like the editor's highlighting. */
const sql = [
  ["SELECT", " o.id, c.name, o.status, o.total, o.created_at"],
  ["FROM", " orders o"],
  ["JOIN", " customers c ON c.id = o.customer_id"],
  ["WHERE", " o.status = 'paid' AND o.total > 100"],
];

function Editor() {
  return (
    <div className="flex h-32 shrink-0 font-mono text-xs leading-6">
      <div className="w-10 shrink-0 bg-muted/40 pt-1 pr-3 text-right text-muted-foreground">
        {sql.map(([keyword], index) => (
          <div key={keyword}>{index + 1}</div>
        ))}
      </div>
      <div className="pt-1 pl-3">
        {sql.map(([keyword, rest]) => (
          <div key={keyword}>
            <span className="text-primary">{keyword}</span>
            {rest}
          </div>
        ))}
      </div>
    </div>
  );
}

function TableHeader() {
  return (
    <div className="flex shrink-0 items-center gap-2 border-b px-3 py-1">
      <h1 className="mr-auto truncate text-sm font-medium">public.orders</h1>
      <ToggleGroup size="sm" aria-label="View" value={["data"]}>
        <ToggleGroupItem value="data">Data</ToggleGroupItem>
        <ToggleGroupItem value="structure">Structure</ToggleGroupItem>
      </ToggleGroup>
      <Button variant="ghost" size="sm">
        <Plus data-icon="inline-start" />
        Add row
      </Button>
      <Button variant="ghost" size="icon-sm" aria-label="Refresh">
        <RefreshCw />
      </Button>
    </div>
  );
}

function Chip({ label }: { label: string }) {
  return (
    <Badge variant="outline" className="h-7 max-w-64">
      <span className="truncate">{label}</span>
      <X className="size-3" />
    </Badge>
  );
}

function Filters() {
  return (
    <div className="flex shrink-0 flex-wrap items-center gap-2 border-b px-3 py-1.5">
      <ListFilter className="size-4 text-muted-foreground" />
      <Chip label="status ≠ void" />
      <Chip label="total > 50" />
      <ToggleGroup size="sm" variant="outline" aria-label="Match" value={["all"]}>
        <ToggleGroupItem value="all">Match all</ToggleGroupItem>
        <ToggleGroupItem value="any">any</ToggleGroupItem>
      </ToggleGroup>
      <Button variant="outline" size="sm">
        <Plus data-icon="inline-start" />
        Add filter
      </Button>
      <Separator orientation="vertical" className="h-4" />
      <Button variant="outline" size="sm">
        <ArrowDown data-icon="inline-start" />
        created_at
        <ChevronDown data-icon="inline-end" />
      </Button>
      <div className="ml-auto flex items-center gap-2">
        <Button variant="outline" size="sm">
          <Download data-icon="inline-start" />
          Export
          <ChevronDown data-icon="inline-end" />
        </Button>
        <Button variant="outline" size="sm">
          <Upload data-icon="inline-start" />
          Import CSV
        </Button>
      </div>
    </div>
  );
}

function Grid() {
  const cell = "block h-full shrink-0 truncate border-r px-2 leading-7";
  const number = "flex h-full w-10 shrink-0 items-center justify-end px-2 text-muted-foreground";
  const gutter = "flex h-full w-9 shrink-0 items-center justify-center border-l";
  return (
    <div className="min-h-0 flex-1 overflow-hidden font-mono text-xs">
      <div className="flex h-7 border-b bg-muted font-medium">
        <span className="w-[76px] shrink-0 border-r" />
        {columns.map((name) => (
          <span
            key={name}
            className={cn(cell, "flex items-center gap-1")}
            style={{ width: COLUMN_WIDTH }}
          >
            {name}
            {name === "created_at" && <ArrowDown className="size-3 shrink-0" />}
          </span>
        ))}
      </div>
      {rows.map((row) => {
        // The new row comes first, so loaded rows count from the second.
        const loaded = rows.indexOf(row) + (rows[0]?.state === "inserted" ? 0 : 1);
        return (
          <div
            key={row.cells[0] || "new"}
            className={cn(
              "flex h-7 border-b hover:bg-muted/50",
              row.state === "inserted" && "bg-primary/10",
              row.state === "deleted" && "bg-destructive/15 line-through",
            )}
          >
            <span className="flex h-full shrink-0 border-r bg-background">
              <span className={number}>{row.state === "inserted" ? "+" : loaded}</span>
              <span className={gutter}>
                <Trash2 className="size-3 text-muted-foreground" />
              </span>
            </span>
            {row.cells.map((value, index) => (
              <span
                key={columns[index]}
                className={cn(
                  cell,
                  !value && "text-muted-foreground italic",
                  row.changed === index && "bg-primary/20",
                )}
                style={{ width: COLUMN_WIDTH }}
              >
                {value || "NULL"}
              </span>
            ))}
          </div>
        );
      })}
    </div>
  );
}

function Pending() {
  return (
    <div className="flex shrink-0 items-center gap-2 border-t bg-primary/10 px-3 py-1 text-xs">
      <span className="size-2 shrink-0 rounded-full bg-primary" />
      <span>3 pending changes</span>
      <Button variant="ghost" size="xs" className="ml-auto">
        Preview SQL
      </Button>
      <Button variant="ghost" size="xs">
        Discard
      </Button>
      <Button size="xs">Commit</Button>
    </div>
  );
}

function StatusBar() {
  return (
    <footer className="flex h-9 shrink-0 items-center gap-3 border-t bg-sidebar px-3 text-xs text-muted-foreground">
      <span className="flex items-center gap-1">
        <Lock className="size-3" />
        TLS
      </span>
      <Separator orientation="vertical" className="h-4" />
      <span className="tabular-nums">500 rows · 24 ms</span>
      <div className="flex flex-1 justify-center">
        <div className="flex items-center gap-1">
          <Button variant="ghost" size="icon-xs" aria-label="First page" disabled>
            <ChevronsLeft />
          </Button>
          <Button variant="ghost" size="icon-xs" aria-label="Previous page" disabled>
            <ChevronLeft />
          </Button>
          <span className="min-w-12 text-center tabular-nums">1 / 25</span>
          <Button variant="ghost" size="icon-xs" aria-label="Next page">
            <ChevronRight />
          </Button>
          <Button variant="ghost" size="icon-xs" aria-label="Last page">
            <ChevronsRight />
          </Button>
        </div>
      </div>
      <Button variant="ghost" size="xs" className="text-muted-foreground">
        Schema: <span className="text-foreground">public</span>
        <ChevronsUpDown data-icon="inline-end" />
      </Button>
      <Label className="gap-1.5 text-xs font-normal text-muted-foreground">
        <History className="size-3.5" />
        History
        <Switch size="sm" />
      </Label>
    </footer>
  );
}

/**
 * The app window, composed from the same UI components and classes as `apps/desktop`, with fixed
 * sample data. It is a picture: not focusable and hidden from assistive technology.
 */
export function WindowMockup() {
  return (
    <div className="overflow-x-auto rounded-xl border bg-background shadow-2xl">
      <div aria-hidden inert className="flex h-[760px] min-w-[1180px] flex-col overflow-hidden">
        <Header />
        <div className="flex min-h-0 flex-1">
          <Rail />
          <Sidebar />
          <main className="flex min-w-0 flex-1 flex-col">
            <Tabs />
            <section className="flex min-h-0 flex-1 flex-col">
              <QueryToolbar />
              <Editor />
              {/* The handle between the editor and the rows, with its grip. */}
              <div className="relative flex h-px shrink-0 items-center justify-center bg-border">
                <div className="z-10 h-1 w-6 rounded-lg bg-border" />
              </div>
              <TableHeader />
              <Filters />
              <Grid />
              <Pending />
            </section>
            <StatusBar />
          </main>
        </div>
      </div>
    </div>
  );
}
