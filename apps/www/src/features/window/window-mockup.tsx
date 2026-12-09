"use client";

import {
  ArrowDown,
  ChevronDown,
  ChevronLeft,
  ChevronRight,
  CircleArrowUp,
  CircleQuestionMark,
  Download,
  History,
  ListFilter,
  Lock,
  Plus,
  RefreshCw,
  Search,
  Settings,
  Sun,
  Table2,
  Trash2,
  Eye,
  Upload,
  X,
  Database,
} from "lucide-react";

import { Badge } from "@dbee/ui/components/badge";
import { Button } from "@dbee/ui/components/button";
import { Input } from "@dbee/ui/components/input";
import { Kbd } from "@dbee/ui/components/kbd";
import { Label } from "@dbee/ui/components/label";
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

function Sidebar() {
  return (
    <aside aria-label="Database" className="flex w-64 shrink-0 flex-col border-r bg-sidebar">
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
    </aside>
  );
}

function Tabs() {
  return (
    <nav aria-label="Tabs" className="flex shrink-0 overflow-x-auto border-b bg-sidebar">
      <div className="flex shrink-0 items-center border-r bg-muted pr-1">
        <span className="px-3 py-1.5 text-sm">orders</span>
        <X className="mr-1 size-3.5 text-muted-foreground" />
      </div>
      <div className="flex shrink-0 items-center border-r pr-1">
        <span className="px-3 py-1.5 text-sm">customers</span>
        <X className="mr-1 size-3.5 text-muted-foreground" />
      </div>
      <span className={cn("shrink-0 px-2 py-1.5 text-muted-foreground", focus)}>
        <Plus className="size-4" />
      </span>
    </nav>
  );
}

function Toolbar() {
  return (
    <div className="flex shrink-0 items-center gap-2 border-b px-3 py-1">
      <h1 className="mr-auto truncate text-sm font-medium">public.orders</h1>
      <ToggleGroup size="sm" aria-label="View" value={["data"]}>
        <ToggleGroupItem value="data">Data</ToggleGroupItem>
        <ToggleGroupItem value="structure">Structure</ToggleGroupItem>
      </ToggleGroup>
      <Button variant="ghost" size="sm">
        <Download data-icon="inline-start" />
        Export
      </Button>
      <Button variant="ghost" size="sm">
        <Upload data-icon="inline-start" />
        Import
      </Button>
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
    <Badge variant="secondary" className="max-w-64">
      <span className="truncate">{label}</span>
      <X className="size-3" />
    </Badge>
  );
}

function Filters() {
  return (
    <div className="flex shrink-0 flex-wrap items-center gap-2 border-b px-3 py-1">
      <Button variant="ghost" size="xs">
        <ListFilter data-icon="inline-start" />
        Filter
      </Button>
      <ToggleGroup size="sm" aria-label="Match" value={["all"]}>
        <ToggleGroupItem value="all">Match all</ToggleGroupItem>
        <ToggleGroupItem value="any">Match any</ToggleGroupItem>
      </ToggleGroup>
      <Chip label="status ≠ void" />
      <Chip label="total > 50" />
    </div>
  );
}

function Grid() {
  const cell = "block h-full shrink-0 truncate border-r px-2 leading-7";
  const gutter = "flex h-full w-9 shrink-0 items-center justify-center border-r bg-background";
  return (
    <div className="min-h-0 flex-1 overflow-hidden font-mono text-xs">
      <div className="flex h-7 border-b bg-muted font-medium">
        <span className={cn(gutter, "bg-muted")} />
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
      {rows.map((row) => (
        <div
          key={row.cells[0] || "new"}
          className={cn(
            "flex h-7 border-b hover:bg-muted/50",
            row.state === "inserted" && "bg-primary/10",
            row.state === "deleted" && "bg-destructive/15 line-through",
          )}
        >
          <span className={gutter}>
            <Trash2 className="size-3 text-muted-foreground" />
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
      ))}
    </div>
  );
}

function Pending() {
  return (
    <div className="flex shrink-0 items-center gap-2 border-t bg-primary/10 px-3 py-1 text-xs">
      <span>3 pending changes</span>
      <Button variant="ghost" size="xs" className="ml-auto">
        Discard
      </Button>
      <Button size="xs">Review SQL…</Button>
    </div>
  );
}

function Pagination() {
  return (
    <footer className="flex shrink-0 items-center gap-2 border-t px-3 py-1 text-xs text-muted-foreground">
      <span>Rows 1–10</span>
      <Button
        variant="ghost"
        size="icon-xs"
        className="ml-auto"
        aria-label="Previous page"
        disabled
      >
        <ChevronLeft />
      </Button>
      <Button variant="ghost" size="icon-xs" aria-label="Next page">
        <ChevronRight />
      </Button>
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
      <div aria-hidden inert className="flex h-[680px] min-w-[1100px] flex-col overflow-hidden">
        <Header />
        <div className="flex min-h-0 flex-1">
          <Rail />
          <Sidebar />
          <main className="flex min-w-0 flex-1 flex-col">
            <Tabs />
            <section className="flex min-h-0 flex-1 flex-col">
              <Toolbar />
              <Filters />
              <Grid />
              <Pending />
              <Pagination />
            </section>
          </main>
        </div>
        <footer className="flex h-9 shrink-0 items-center gap-4 border-t bg-sidebar px-3 text-xs text-muted-foreground">
          <span className="flex items-center gap-1">
            <Lock className="size-3" />
            TLS
          </span>
        </footer>
      </div>
    </div>
  );
}
