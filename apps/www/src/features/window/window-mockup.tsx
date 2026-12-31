import {
  ArrowDown,
  Ban,
  Bookmark,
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
  DatabaseZap,
  Download,
  Eye,
  History,
  KeyRound,
  Languages,
  Layers,
  Link,
  ListFilter,
  Lock,
  MessageSquareText,
  MessagesSquare,
  Network,
  PanelBottom,
  PanelTop,
  Play,
  Plus,
  RefreshCw,
  RotateCcw,
  Rows2,
  Search,
  Server,
  Sparkles,
  Sun,
  Table2,
  Timer,
  Trash2,
  Upload,
  X,
  type LucideIcon,
} from "lucide-react";
import type { ReactNode } from "react";

import { getMessages, type Locale, type Messages } from "@dbee/i18n";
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

import { ChatMockup, ChatSidebarMockup, customers, customersSql } from "./chat-mockup";
import { DiagramMockup } from "./diagram-mockup";
import { Sql } from "./sql";

const COLUMN_WIDTH = 180;

/**
 * The size the window is drawn at, before it is scaled to the page. Wide enough
 * for the whole editor toolbar in every language; the height keeps the ratio.
 */
export const WINDOW_WIDTH = 1340;
export const WINDOW_HEIGHT = 864;

/** What the window shows: a table, the page of the chat, a query next to the chat, or a diagram. */
export type View = "table" | "chat" | "editor" | "diagram";

/** The copy of the app, in the language of the page. */
type Copy = { t: Messages["desktop"] };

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

function Header({ t, view }: Copy & { view: View }) {
  const { header } = t.app;
  return (
    <header className="flex h-11 shrink-0 items-center gap-2 border-b pr-2.5 pl-4">
      {/* The window buttons of macOS, where the app leaves room for them. */}
      <div className="flex w-20 shrink-0 items-center gap-2">
        <span className="size-3 rounded-full bg-[#ff5f57]" />
        <span className="size-3 rounded-full bg-[#febc2e]" />
        <span className="size-3 rounded-full bg-[#28c840]" />
      </div>
      <img src="/dbee-logo.png" alt="" className="size-5" />
      <span className="font-heading text-sm font-semibold">dbee</span>
      <div className="flex-1" />
      {/* A conversation is about a connection of its own. */}
      {view !== "chat" && (
        <Button variant="ghost" size="sm" className="min-w-0">
          <span className="size-2 shrink-0 rounded-full bg-green-500" />
          <span className="truncate">shop_staging · PostgreSQL</span>
          <ChevronDown data-icon="inline-end" />
        </Button>
      )}
      <div className="flex-1" />
      <Button
        variant="secondary"
        size="sm"
        className="w-44 justify-start text-muted-foreground"
        aria-label={header.search}
      >
        <Search data-icon="inline-start" />
        <Kbd>⌘K</Kbd>
      </Button>
      <Button variant="ghost" size="icon-sm" aria-label={header.history}>
        <History />
      </Button>
      <Button
        variant="ghost"
        size="icon-sm"
        aria-label={header.assistant}
        aria-pressed={view === "editor"}
      >
        <MessageSquareText />
      </Button>
      <Button variant="ghost" size="icon-sm" aria-label={header.theme}>
        <Sun />
      </Button>
      <Button variant="ghost" size="icon-sm" aria-label={header.language}>
        <Languages />
      </Button>
      <Button variant="ghost" size="icon-sm" aria-label={header.updates}>
        <CircleArrowUp />
      </Button>
      <Button variant="ghost" size="icon-sm" aria-label={header.shortcuts}>
        <CircleQuestionMark />
      </Button>
      <Button variant="ghost" size="icon-sm" aria-label={header.ai}>
        <Sparkles />
      </Button>
    </header>
  );
}

function Rail({ t, view }: Copy & { view: View }) {
  const item =
    "relative flex size-10 shrink-0 items-center justify-center rounded-lg border border-transparent";
  return (
    <nav
      aria-label={t.connections.rail}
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
      <Button variant="outline" size="icon-lg" aria-label={t.common.newConnection}>
        <Plus />
      </Button>
      <Button variant="outline" size="icon-lg" aria-label={t.app.palette.newDatabase}>
        <DatabaseZap />
      </Button>
      <Button variant="outline" size="icon-lg" aria-label={t.app.palette.localDatabases}>
        <Server />
      </Button>
      <div className="mt-auto flex w-full justify-center border-t pt-2">
        <Button
          variant={view === "chat" ? "default" : "ghost"}
          size="icon-lg"
          aria-label={t.chat.title}
        >
          <MessagesSquare />
        </Button>
      </div>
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

function Tree({ view }: { view: View }) {
  return (
    <ul className="min-h-0 flex-1 overflow-hidden px-1">
      {tree.map(({ name, kind, open, active: selected }) => {
        // Only the tab of a table selects it.
        const active = selected && view === "table";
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

function StructurePanel({ t }: Copy) {
  const line = "flex items-center gap-2 px-3 py-0.5 text-xs";
  const copy = t.schema.structure;
  return (
    <section aria-label={copy.title} className="flex flex-col border-t pb-2">
      <h2 className="px-3 pt-2 text-sm font-medium">{copy.title}</h2>
      <p className="px-3 pb-1 text-xs text-muted-foreground">orders</p>
      <Section title={copy.columns(structure.length)}>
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
      <Section title={copy.indexes(2)} />
      <Section title={copy.relations(2)} />
    </section>
  );
}

function Sidebar({ t, view }: Copy & { view: View }) {
  const { sidebar } = t.schema;
  return (
    <aside aria-label={sidebar.title} className="flex w-64 shrink-0 flex-col border-r bg-sidebar">
      <div className="flex flex-col gap-2 px-2 pt-3">
        <div className="flex items-center justify-between gap-2">
          <h2 className="px-1 text-sm font-medium">{sidebar.title}</h2>
          <Button variant="ghost" size="sm">
            <Network data-icon="inline-start" />
            {t.diagram.open}
          </Button>
        </div>
        <Button variant="outline" size="sm" className="w-full justify-start">
          <Layers data-icon="inline-start" />
          <span className="truncate">public</span>
          <ChevronsUpDown data-icon="inline-end" className="ml-auto" />
        </Button>
      </div>
      <div className="flex gap-1 border-b p-2">
        <Input type="search" aria-label={sidebar.searchLabel} placeholder={sidebar.search} />
        <Button variant="ghost" size="icon" aria-label={sidebar.refresh}>
          <RefreshCw />
        </Button>
      </div>
      <Tree view={view} />
      <Label className="border-t p-3">
        <Switch size="sm" checked />
        {sidebar.system}
      </Label>
      {view === "table" && <StructurePanel t={t} />}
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

function Tabs({ t, view }: Copy & { view: View }) {
  return (
    <nav
      aria-label={t.tabs.bar.label}
      className="flex shrink-0 overflow-x-auto border-b bg-sidebar"
    >
      <Tab icon={Table2} title="orders" active={view === "table"} unsaved />
      <Tab icon={Play} title={t.tabs.queryTitle(1)} active={view === "editor"} />
      <Tab icon={Eye} title="monthly_revenue" />
      <Tab icon={Network} title="public" active={view === "diagram"} />
      <span className={cn("shrink-0 px-2 py-1.5 text-muted-foreground", focus)}>
        <Plus className="size-4" />
      </span>
    </nav>
  );
}

function QueryToolbar({ t }: Copy) {
  const { query } = t;
  return (
    <div className="flex shrink-0 flex-wrap items-center gap-2 border-b px-3 py-1.5">
      <Button size="sm">
        <Play data-icon="inline-start" />
        {query.run}
        <Kbd className="bg-transparent text-current">⌘↵</Kbd>
      </Button>
      <Button variant="outline" size="sm" disabled>
        <Ban data-icon="inline-start" />
        {t.common.cancel}
      </Button>
      <Separator orientation="vertical" className="h-4" />
      <Button variant="ghost" size="sm" disabled>
        <Lock data-icon="inline-start" />
        {query.begin}
      </Button>
      <Button variant="ghost" size="sm">
        <Check data-icon="inline-start" />
        {query.commit}
      </Button>
      <Button variant="ghost" size="sm">
        <RotateCcw data-icon="inline-start" />
        {query.rollback}
      </Button>
      <Badge variant="secondary">
        <span className="size-1.5 rounded-full bg-primary" />
        {query.transaction.active}
      </Badge>
      <Button variant="outline" size="sm">
        <Timer data-icon="inline-start" />
        {query.connectionTimeout("30s")}
        <ChevronDown data-icon="inline-end" />
      </Button>
      <Button variant="ghost" size="sm">
        <Bookmark data-icon="inline-start" />
        {query.save.label}
      </Button>
      <ToggleGroup
        size="sm"
        variant="outline"
        aria-label={query.split.label}
        value={["both"]}
        className="ml-auto"
      >
        <ToggleGroupItem value="editor" aria-label={query.split.editor}>
          <PanelTop />
        </ToggleGroupItem>
        <ToggleGroupItem value="both" aria-label={query.split.both}>
          <Rows2 />
        </ToggleGroupItem>
        <ToggleGroupItem value="results" aria-label={query.split.results}>
          <PanelBottom />
        </ToggleGroupItem>
      </ToggleGroup>
    </div>
  );
}

const ordersSql = [
  "SELECT o.id, c.name, o.status, o.total, o.created_at",
  "FROM orders o",
  "JOIN customers c ON c.id = o.customer_id",
  "WHERE o.status = 'paid' AND o.total > 100",
];

function Editor({ lines, className }: { lines: string[]; className: string }) {
  return (
    <div className={cn("flex shrink-0 font-mono text-xs leading-6", className)}>
      <div className="w-10 shrink-0 bg-muted/40 pt-1 pr-3 text-right text-muted-foreground">
        {lines.map((line, index) => (
          <div key={line}>{index + 1}</div>
        ))}
      </div>
      <div className="pt-1 pl-3">
        <Sql lines={lines} />
      </div>
    </div>
  );
}

/** The handle between the editor and the rows, with its grip. */
function Handle() {
  return (
    <div className="relative flex h-px shrink-0 items-center justify-center bg-border">
      <div className="z-10 h-1 w-6 rounded-lg bg-border" />
    </div>
  );
}

/** The rows of the query that the chat inserted in the editor. */
function Results() {
  const cell = "block h-full w-44 shrink-0 truncate border-r px-2 leading-7";
  const number = "h-full w-10 shrink-0 border-r px-2 text-right leading-7 text-muted-foreground";
  return (
    <div className="min-h-0 flex-1 overflow-hidden font-mono text-xs">
      <div className="flex h-7 border-b bg-muted font-medium">
        <span className={number} />
        {["name", "orders", "spent"].map((name) => (
          <span key={name} className={cell}>
            {name}
          </span>
        ))}
      </div>
      {customers.map(({ name, orders, spent }, index) => (
        <div key={name} className="flex h-7 border-b">
          <span className={number}>{index + 1}</span>
          <span className={cell}>{name}</span>
          <span className={cell}>{orders}</span>
          <span className={cell}>{spent.toFixed(2)}</span>
        </div>
      ))}
    </div>
  );
}

function TableHeader({ t }: Copy) {
  const { view } = t.tabs;
  return (
    <div className="flex shrink-0 items-center gap-2 border-b px-3 py-1">
      <h1 className="mr-auto truncate text-sm font-medium">public.orders</h1>
      <ToggleGroup size="sm" aria-label={view.label} value={["data"]}>
        <ToggleGroupItem value="data">{view.data}</ToggleGroupItem>
        <ToggleGroupItem value="structure">{view.structure}</ToggleGroupItem>
      </ToggleGroup>
      <Button variant="ghost" size="sm">
        <Plus data-icon="inline-start" />
        {view.addRow}
      </Button>
      <Button variant="ghost" size="icon-sm" aria-label={view.refresh}>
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

function Filters({ t }: Copy) {
  const { filters } = t.tabs;
  return (
    <div className="flex shrink-0 flex-wrap items-center gap-2 border-b px-3 py-1.5">
      <ListFilter className="size-4 text-muted-foreground" />
      <Chip label="status ≠ void" />
      <Chip label="total > 50" />
      <ToggleGroup size="sm" variant="outline" aria-label={filters.match} value={["all"]}>
        <ToggleGroupItem value="all">{filters.matchAll}</ToggleGroupItem>
        <ToggleGroupItem value="any">{filters.matchAny}</ToggleGroupItem>
      </ToggleGroup>
      <Button variant="outline" size="sm">
        <Plus data-icon="inline-start" />
        {filters.add}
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
          {t.tabs.export.label}
          <ChevronDown data-icon="inline-end" />
        </Button>
        <Button variant="outline" size="sm">
          <Upload data-icon="inline-start" />
          {t.tabs.import.button}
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

function Pending({ t }: Copy) {
  const { changes } = t.tabs;
  return (
    <div className="flex shrink-0 items-center gap-2 border-t bg-primary/10 px-3 py-1 text-xs">
      <span className="size-2 shrink-0 rounded-full bg-primary" />
      <span>{changes.pending(3)}</span>
      <Button variant="ghost" size="xs" className="ml-auto">
        {changes.preview}
      </Button>
      <Button variant="ghost" size="xs">
        {changes.discard}
      </Button>
      <Button size="xs">{changes.commit}</Button>
    </div>
  );
}

function StatusBar({ t, view }: Copy & { view: View }) {
  const { status } = t.app;
  return (
    <footer className="flex h-9 shrink-0 items-center gap-3 border-t bg-sidebar px-3 text-xs text-muted-foreground">
      <span className="flex items-center gap-1">
        <Lock className="size-3" />
        TLS
      </span>
      <Separator orientation="vertical" className="h-4" />
      {view === "table" && <span className="tabular-nums">{status.rows(500, "500")} · 24 ms</span>}
      {view === "editor" && <span className="tabular-nums">{status.rows(6, "6")} · 18 ms</span>}
      <div className={cn("flex flex-1 justify-center", view !== "table" && "invisible")}>
        <div className="flex items-center gap-1">
          <Button variant="ghost" size="icon-xs" aria-label={status.first} disabled>
            <ChevronsLeft />
          </Button>
          <Button variant="ghost" size="icon-xs" aria-label={status.previous} disabled>
            <ChevronLeft />
          </Button>
          <span className="min-w-12 text-center tabular-nums">1 / 25</span>
          <Button variant="ghost" size="icon-xs" aria-label={status.next}>
            <ChevronRight />
          </Button>
          <Button variant="ghost" size="icon-xs" aria-label={status.last}>
            <ChevronsRight />
          </Button>
        </div>
      </div>
      <Button variant="ghost" size="xs" className="text-muted-foreground">
        {t.schema.picker.label} <span className="text-foreground">public</span>
        <ChevronsUpDown data-icon="inline-end" />
      </Button>
      <Label className="gap-1.5 text-xs font-normal text-muted-foreground">
        <History className="size-3.5" />
        {status.history}
        <Switch size="sm" />
      </Label>
    </footer>
  );
}

/**
 * The app window, composed from the same UI components and classes as `apps/desktop`, with fixed
 * sample data and the app's own copy in `locale`. It is a picture: not focusable and hidden from
 * assistive technology.
 */
export function WindowMockup({ locale, view }: { locale: Locale; view: View }) {
  const { desktop: t, landing } = getMessages(locale);
  const { sample } = landing.showcase;
  return (
    <div
      aria-hidden
      inert
      className="flex size-full flex-col overflow-hidden rounded-xl border bg-background"
    >
      <Header t={t} view={view} />
      <div className="flex min-h-0 flex-1">
        <Rail t={t} view={view} />
        {view === "chat" ? (
          <ChatMockup t={t} sample={sample} locale={locale} />
        ) : (
          <>
            <Sidebar t={t} view={view} />
            <main className="flex min-w-0 flex-1 flex-col">
              <Tabs t={t} view={view} />
              {view === "diagram" && <DiagramMockup t={t} />}
              {view === "table" && (
                <section className="flex min-h-0 flex-1 flex-col">
                  <QueryToolbar t={t} />
                  <Editor lines={ordersSql} className="h-32" />
                  <Handle />
                  <TableHeader t={t} />
                  <Filters t={t} />
                  <Grid />
                  <Pending t={t} />
                </section>
              )}
              {view === "editor" && (
                <section className="flex min-h-0 flex-1 flex-col">
                  <QueryToolbar t={t} />
                  <Editor lines={customersSql} className="h-72" />
                  <Handle />
                  <Results />
                </section>
              )}
              <StatusBar t={t} view={view} />
            </main>
            {view === "editor" && <ChatSidebarMockup t={t} sample={sample} locale={locale} />}
          </>
        )}
      </div>
    </div>
  );
}
