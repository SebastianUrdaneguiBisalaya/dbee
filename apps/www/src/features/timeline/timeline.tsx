"use client";

import { ScaleToFit } from "@/features/window/scale-to-fit";
import { Sql } from "@/features/window/sql";
import {
  ArrowDown,
  Ban,
  Bookmark,
  Check,
  ChevronDown,
  Clock,
  Download,
  FileJson,
  FileSpreadsheet,
  KeyRound,
  ListFilter,
  PenLine,
  Play,
  Plus,
  Search,
  ShieldAlert,
  Square,
  Table2,
  Timer,
  Trash2,
  X,
} from "lucide-react";
import type { ReactNode } from "react";

import { getMessages, type Locale, type Messages } from "@dbee/i18n";
import { Badge } from "@dbee/ui/components/badge";
import { Button } from "@dbee/ui/components/button";
import { Input } from "@dbee/ui/components/input";
import { Kbd } from "@dbee/ui/components/kbd";
import { Label } from "@dbee/ui/components/label";
import { Separator } from "@dbee/ui/components/separator";
import { MysqlIconDark } from "@dbee/ui/components/svgs/mysqlIconDark";
import { MysqlIconLight } from "@dbee/ui/components/svgs/mysqlIconLight";
import { Postgresql } from "@dbee/ui/components/svgs/postgresql";
import { Redis } from "@dbee/ui/components/svgs/redis";
import { Sqlite } from "@dbee/ui/components/svgs/sqlite";
import { Switch } from "@dbee/ui/components/switch";
import { cn } from "@dbee/ui/lib/utils";

type T = Messages["desktop"];
type Sample = Messages["landing"]["showcase"]["sample"];

/** The size each frame is drawn at, before it is scaled to its column. */
const FRAME_WIDTH = 560;
const FRAME_HEIGHT = 376;

/** A window of the app cropped to one feature, with the title bar it would have. */
function Frame({ context, children }: { context: ReactNode; children: ReactNode }) {
  return (
    <ScaleToFit width={FRAME_WIDTH} height={FRAME_HEIGHT}>
      <div
        aria-hidden
        inert
        className="flex size-full flex-col overflow-hidden rounded-xl border bg-background"
      >
        <div className="flex h-9 items-center gap-2 border-b bg-sidebar px-3">
          <span className="size-2.5 rounded-full bg-[#ff5f57]" />
          <span className="size-2.5 rounded-full bg-[#febc2e]" />
          <span className="size-2.5 rounded-full bg-[#28c840]" />
          <span className="flex flex-1 items-center justify-center gap-1.5 truncate text-xs text-muted-foreground">
            {context}
          </span>
          <span className="w-12" />
        </div>
        <div className="relative min-h-0 flex-1 overflow-hidden">{children}</div>
      </div>
    </ScaleToFit>
  );
}

/** A dialog drawn over a dimmed window, the way the app shows one. */
function Overlay({ children, className }: { children: ReactNode; className?: string }) {
  return (
    <div className="absolute inset-0 flex items-center justify-center bg-black/40 p-6">
      <div className={cn("w-full rounded-xl border bg-popover p-4 shadow-2xl", className)}>
        {children}
      </div>
    </div>
  );
}

function Field({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="flex flex-col gap-1">
      <span className="text-xs text-muted-foreground">{label}</span>
      {children}
    </div>
  );
}

function FakeInput({ children, muted }: { children: ReactNode; muted?: boolean }) {
  return (
    <div
      className={cn(
        "flex h-8 items-center truncate rounded-lg border bg-input/30 px-2.5 text-sm",
        muted && "text-muted-foreground",
      )}
    >
      {children}
    </div>
  );
}

function Connect({ t }: { t: T }) {
  const f = t.connections.form;
  return (
    <Frame context={f.newTitle}>
      <div className="flex flex-col gap-3 p-4">
        <div className="flex gap-2">
          <Input readOnly value="postgres://app@db.internal:5432/shop" aria-label={f.importUrl} />
          <Button variant="outline">{f.import}</Button>
        </div>
        <Separator />
        <div className="grid grid-cols-[1fr_5rem] gap-3">
          <Field label={f.host}>
            <FakeInput>db.internal</FakeInput>
          </Field>
          <Field label={f.port}>
            <FakeInput>5432</FakeInput>
          </Field>
          <Field label={f.password}>
            <FakeInput muted>
              <KeyRound className="mr-1.5 size-3.5" />
              {f.savedSecret}
            </FakeInput>
          </Field>
          <Field label={f.tls}>
            <FakeInput>{f.tlsModes["verify-full"]}</FakeInput>
          </Field>
        </div>
        <Label className="text-sm font-normal">
          <Switch size="sm" checked />
          {f.useSsh}
          <span className="ml-auto font-mono text-xs text-muted-foreground">bastion:22</span>
        </Label>
        <Label className="text-sm font-normal">
          <Switch size="sm" checked />
          {t.common.readOnly}
        </Label>
        <div className="mt-1 flex items-center gap-2">
          <span className="flex items-center gap-1.5 text-xs text-green-500">
            <Check className="size-3.5" />
            {f.works}
          </span>
          <Button variant="outline" size="sm" className="ml-auto">
            {f.test}
          </Button>
          <Button size="sm">{t.common.save}</Button>
        </div>
      </div>
    </Frame>
  );
}

// The dark blue of the logo is lost on a dark background.
function Mysql({ className }: { className: string }) {
  return (
    <>
      <MysqlIconLight className={cn(className, "dark:hidden")} />
      <MysqlIconDark className={cn(className, "hidden dark:block")} />
    </>
  );
}

function NewDatabase({ t }: { t: T }) {
  const d = t.docker;
  const engines = [
    ["PostgreSQL", <Postgresql key="pg" className="size-4" />],
    ["MySQL", <Mysql key="my" className="size-4" />],
    ["Redis", <Redis key="r" className="size-4" />],
    ["SQLite", <Sqlite key="sq" className="h-3 w-auto" />],
  ] as const;
  return (
    <Frame context={d.title}>
      <div className="flex flex-col gap-3 p-4">
        <div className="grid grid-cols-4 gap-2 text-sm">
          {engines.map(([name, icon], index) => (
            <span
              key={name}
              className={cn(
                "flex h-8 items-center justify-center gap-1.5 rounded-lg border",
                index === 0 && "bg-muted font-medium",
              )}
            >
              {icon}
              {name}
            </span>
          ))}
        </div>
        <Field label={d.password}>
          <FakeInput>{d.generate}</FakeInput>
        </Field>
        <Label className="text-sm font-normal">
          <Switch size="sm" checked />
          {d.keepData}
        </Label>
      </div>
      <Overlay>
        <div className="font-heading font-medium">{d.pull.title}</div>
        <p className="mt-2 text-sm text-muted-foreground">{d.pull.body("postgres:18")}</p>
        <div className="mt-4 flex justify-end gap-2">
          <Button variant="outline" size="sm">
            {t.common.cancel}
          </Button>
          <Button size="sm">{d.pull.download}</Button>
        </div>
      </Overlay>
    </Frame>
  );
}

function LocalDatabases({ t }: { t: T }) {
  const m = t.docker.manage;
  const rows = [
    ["shop_local", <Postgresql key="pg" className="size-4" />, m.status.running],
    ["blog_local", <Mysql key="my" className="size-4" />, m.status.stopped],
    ["cache_local", <Redis key="r" className="size-4" />, m.status.running],
  ] as const;
  return (
    <Frame context={m.title}>
      <div className="flex flex-col gap-2 p-4">
        {rows.map(([name, icon, status]) => (
          <div key={name} className="flex h-10 items-center gap-2 rounded-lg border px-2 text-sm">
            {icon}
            <span className="flex-1">{name}</span>
            <Badge variant="outline">{status}</Badge>
            {status === m.status.running ? (
              <Square className="size-3.5" />
            ) : (
              <Play className="size-3.5" />
            )}
            <Trash2 className="size-3.5" />
          </div>
        ))}
      </div>
      <Overlay>
        <div className="font-heading font-medium">{m.removeTitle("blog_local")}</div>
        <p className="mt-1 text-sm text-muted-foreground">{m.willDelete}</p>
        <ul className="mt-3 rounded-lg bg-muted p-2 text-xs">
          <li>{m.kinds.connection}: blog_local</li>
          <li>{m.kinds.container}: dbee-4f2a</li>
          <li>{m.kinds.volume}: dbee-4f2a</li>
        </ul>
        <div className="mt-4 flex justify-end gap-2">
          <Button variant="outline" size="sm">
            {t.common.cancel}
          </Button>
          <Button variant="destructive" size="sm">
            {m.remove}
          </Button>
        </div>
      </Overlay>
    </Frame>
  );
}

function HostKey({ t }: { t: T }) {
  const h = t.connections.hostKey;
  return (
    <Frame
      context={
        <>
          <Postgresql className="size-3.5" /> shop_production
        </>
      }
    >
      <div className="p-4 font-mono text-xs leading-6 text-muted-foreground/40">
        {Array.from({ length: 12 }, (_, index) => (
          <div key={index}>{"█".repeat(10 + ((index * 7) % 30))}</div>
        ))}
      </div>
      <Overlay>
        <div className="flex items-center gap-2 font-heading font-medium">
          <ShieldAlert className="size-4 text-destructive" />
          {h.changedTitle}
        </div>
        <p className="mt-2 text-sm text-muted-foreground">{h.changedBody("bastion.example.com")}</p>
        <pre className="mt-3 rounded-lg bg-muted p-2 font-mono text-[11px] break-all whitespace-pre-wrap">
          SHA256:pX3c9Wq1Lk0vR8mZ2yTnB4hJ6sFeD7gA5uCiO0wKxYs
        </pre>
        <div className="mt-3 flex justify-end">
          <Button variant="outline" size="sm">
            {t.common.close}
          </Button>
        </div>
      </Overlay>
    </Frame>
  );
}

const keyword = "text-primary";

function Query({ t }: { t: T }) {
  const q = t.query;
  return (
    <Frame
      context={
        <>
          <Play className="size-3" /> {t.tabs.queryTitle(1)}
        </>
      }
    >
      <div className="flex items-center gap-2 border-b px-3 py-1.5">
        <Button size="sm">
          <Play data-icon="inline-start" />
          {q.run}
          <Kbd className="bg-transparent text-current">⌘↵</Kbd>
        </Button>
        <Button variant="outline" size="sm">
          <Ban data-icon="inline-start" />
          {t.common.cancel}
        </Button>
        <Separator orientation="vertical" className="h-4" />
        <Badge variant="secondary">
          <span className="size-1.5 rounded-full bg-primary" />
          {q.transaction.active}
        </Badge>
        <Button variant="ghost" size="sm" className="ml-auto">
          <Bookmark data-icon="inline-start" />
          {q.save.label}
        </Button>
        <Button variant="outline" size="sm">
          <Timer data-icon="inline-start" />
          30s
        </Button>
      </div>
      <div className="flex font-mono text-xs leading-6">
        <div className="w-9 shrink-0 bg-muted/40 pt-2 pr-2 text-right text-muted-foreground">
          {[1, 2, 3, 4].map((line) => (
            <div key={line}>{line}</div>
          ))}
        </div>
        <div className="relative pt-2 pl-3">
          <div>
            <span className={keyword}>SELECT</span> c.name, <span className={keyword}>sum</span>
            (o.total)
          </div>
          <div>
            <span className={keyword}>FROM</span> orders o
          </div>
          <div>
            <span className={keyword}>JOIN</span> customers c <span className={keyword}>ON</span>{" "}
            c.id = o.cu
            <span className="animate-pulse">▍</span>
          </div>
          <ul className="absolute top-[4.6rem] left-[9.5rem] w-56 rounded-lg border bg-popover p-1 font-sans text-popover-foreground shadow-lg">
            {[
              ["customer_id", "bigint"],
              ["currency", "text"],
              ["customers", "table"],
            ].map(([name, kind], index) => (
              <li
                key={name}
                className={cn(
                  "flex justify-between rounded-md px-2 py-1",
                  index === 0 && "bg-muted",
                )}
              >
                <span className="font-mono">{name}</span>
                <span className="text-muted-foreground">{kind}</span>
              </li>
            ))}
          </ul>
        </div>
      </div>
      <div className="absolute inset-x-0 bottom-0 flex h-8 items-center gap-2 border-t bg-sidebar px-3 text-xs text-muted-foreground">
        <span className="size-3 animate-spin rounded-full border-2 border-primary border-t-transparent" />
        4.2 s
      </div>
    </Frame>
  );
}

function Filters({ t }: { t: T }) {
  const f = t.tabs.filters;
  const rows = [
    ["10002", "Bob Smith", "paid", "249.00"],
    ["10005", "Emma Brown", "paid", "189.00"],
    ["10007", "Grace Lee", "paid", "319.00"],
    ["10009", "Iris Lewis", "paid", "349.00"],
    ["10010", "Jack Walker", "paid", "279.00"],
  ];
  return (
    <Frame
      context={
        <>
          <Table2 className="size-3" /> public.orders
        </>
      }
    >
      <div className="flex items-center gap-2 border-b px-3 py-1.5">
        <ListFilter className="size-4 text-muted-foreground" />
        <Badge variant="outline" className="h-7">
          status = paid <X className="size-3" />
        </Badge>
        <Badge variant="outline" className="h-7">
          total &gt; 150 <X className="size-3" />
        </Badge>
        <Button variant="outline" size="sm">
          <ArrowDown data-icon="inline-start" />
          total
        </Button>
        <Button variant="outline" size="sm" className="ml-auto">
          <Download data-icon="inline-start" />
          {t.tabs.export.label}
          <ChevronDown data-icon="inline-end" />
        </Button>
      </div>
      <div className="font-mono text-xs">
        <div className="flex h-7 items-center border-b bg-muted px-3 font-medium">
          <span className="w-16">id</span>
          <span className="flex-1">customer</span>
          <span className="w-16">status</span>
          <span className="w-16 text-right">total</span>
        </div>
        {rows.map((row) => (
          <div key={row[0]} className="flex h-7 items-center border-b px-3">
            <span className="w-16 text-muted-foreground">{row[0]}</span>
            <span className="flex-1">{row[1]}</span>
            <span className="w-16">{row[2]}</span>
            <span className="w-16 text-right">{row[3]}</span>
          </div>
        ))}
      </div>
      <div className="absolute top-11 right-3 w-52 rounded-lg bg-popover p-1 text-sm shadow-lg ring-1 ring-foreground/10">
        <div className="flex items-center gap-2 rounded-md bg-accent px-2 py-1">
          <FileSpreadsheet className="size-4 text-muted-foreground" />
          {t.tabs.export.download("CSV")}
        </div>
        <div className="flex items-center gap-2 px-2 py-1">
          <FileJson className="size-4 text-muted-foreground" />
          {t.tabs.export.download("JSON")}
        </div>
      </div>
      <div className="absolute inset-x-0 bottom-0 flex h-8 items-center justify-between border-t bg-sidebar px-3 text-xs text-muted-foreground">
        <span className="tabular-nums">{t.app.status.rows(500, "500")} · 18 ms</span>
        <span className="tabular-nums">1 / 84</span>
        <span>{f.matchAll}</span>
      </div>
    </Frame>
  );
}

function Changes({ t }: { t: T }) {
  const c = t.tabs.changes;
  return (
    <Frame
      context={
        <>
          <Table2 className="size-3" /> public.orders
        </>
      }
    >
      <div className="font-mono text-xs">
        {[
          { cells: ["+", "Mia King", "pending"], state: "inserted" },
          { cells: ["10003", "Carol Davis", "refunded"], changed: 2 },
          { cells: ["10006", "Frank Moore", "void"], state: "deleted" },
          { cells: ["10007", "Grace Lee", "paid"] },
        ].map((row) => (
          <div
            key={row.cells[0]}
            className={cn(
              "flex h-7 items-center border-b px-3",
              row.state === "inserted" && "bg-primary/10",
              row.state === "deleted" && "bg-destructive/15 line-through",
            )}
          >
            <span className="w-16 text-muted-foreground">{row.cells[0]}</span>
            <span className="flex-1">{row.cells[1]}</span>
            <span className={cn("w-24 px-1", row.changed === 2 && "bg-primary/20")}>
              {row.cells[2]}
            </span>
          </div>
        ))}
      </div>
      <Overlay className="p-0">
        <div className="border-b px-4 py-3 font-heading font-medium">{c.preview}</div>
        <pre className="px-4 py-3 font-mono text-[11px] leading-5 whitespace-pre-wrap">
          <span className={keyword}>BEGIN</span>;{"\n"}
          <span className={keyword}>INSERT INTO</span> "public"."orders" ("customer", "status")
          {"\n"}
          {"  "}
          <span className={keyword}>VALUES</span> ($1, $2);{"\n"}
          <span className={keyword}>UPDATE</span> "public"."orders"{" "}
          <span className={keyword}>SET</span> "status" = $1 <span className={keyword}>WHERE</span>{" "}
          "id" = $2 <span className={keyword}>AND</span> "status" = $3;{"\n"}
          <span className={keyword}>DELETE FROM</span> "public"."orders"{" "}
          <span className={keyword}>WHERE</span> "id" = $1;{"\n"}
          <span className={keyword}>COMMIT</span>;
        </pre>
        <div className="flex justify-end gap-2 border-t px-4 py-3">
          <Button variant="outline" size="sm">
            {t.common.cancel}
          </Button>
          <Button size="sm">{c.commit}</Button>
        </div>
      </Overlay>
      <div className="absolute inset-x-0 bottom-0 flex items-center gap-2 border-t bg-primary/10 px-3 py-1 text-xs">
        <span className="size-2 rounded-full bg-primary" />
        {c.pending(3)}
      </div>
    </Frame>
  );
}

function Confirm({ t }: { t: T }) {
  return (
    <Frame
      context={
        <>
          <span className="size-2 rounded-full bg-red-500" /> shop_production · PostgreSQL
        </>
      }
    >
      <div className="flex flex-col gap-1 p-4 font-mono text-xs leading-6">
        <div>
          <span className={keyword}>UPDATE</span> orders
        </div>
        <div>
          <span className={keyword}>SET</span> status = 'void';
        </div>
      </div>
      <Overlay>
        <div className="font-heading font-medium">{t.query.confirmTitle}</div>
        <p className="mt-1 text-sm text-muted-foreground">{t.query.destroys.updateAll}</p>
        <pre className="mt-3 rounded-lg bg-muted p-2 font-mono text-xs">
          UPDATE orders SET status = 'void'
        </pre>
        <div className="mt-4 flex justify-end gap-2">
          <Button variant="outline" size="sm">
            {t.common.cancel}
          </Button>
          <Button variant="destructive" size="sm">
            {t.query.run}
          </Button>
        </div>
      </Overlay>
    </Frame>
  );
}

const discountSql = ["UPDATE public.products", "SET price = price * 0.9", "WHERE category_id = 3"];

function Propose({ t, question }: { t: T; question: string }) {
  const { change } = t.chat;
  const { affects } = t.query;
  return (
    <Frame context={t.chat.title}>
      <div className="flex flex-col gap-4 p-5">
        <p className="max-w-[80%] self-end rounded-2xl bg-muted px-3.5 py-2 text-sm">{question}</p>
        <section className="overflow-hidden rounded-lg border">
          <header className="flex h-8 items-center gap-1.5 border-b bg-muted/40 px-3 text-xs text-muted-foreground">
            <PenLine className="size-3.5" />
            {change.states.pending}
          </header>
          <p className="flex items-center gap-2 border-b px-3 py-1.5 text-xs font-medium">
            <span className="size-2 rounded-full bg-green-500" /> shop_staging
          </p>
          <div className="px-3 py-2 font-mono text-xs leading-5">
            <Sql lines={discountSql} />
          </div>
          <div className="flex items-center gap-2 border-t px-3 py-2.5 text-sm">
            <p className="mr-auto font-medium">{affects.rows(42, "42")}</p>
            <Button variant="ghost" size="sm">
              {change.reject}
            </Button>
            <Button size="sm">{change.apply}</Button>
          </div>
        </section>
      </div>
    </Frame>
  );
}

function RedisKeys({ t }: { t: T }) {
  const r = t.redis;
  const keys = [
    ["user:1042", "hash"],
    ["user:1043", "hash"],
    ["user:1044:sessions", "set"],
    ["user:1045", "hash"],
    ["user:1046:feed", "list"],
    ["user:1047", "hash"],
  ];
  return (
    <Frame
      context={
        <>
          <Redis className="size-3.5" /> cache · Redis
        </>
      }
    >
      <div className="flex h-full">
        <div className="flex w-48 shrink-0 flex-col border-r bg-sidebar">
          <div className="flex gap-1 border-b p-2">
            <Input readOnly value="user:*" aria-label={r.keys.patternLabel} />
          </div>
          <ul className="p-1 text-xs">
            {keys.map(([name, kind], index) => (
              <li
                key={name}
                className={cn(
                  "flex h-7 items-center justify-between rounded-md px-2",
                  index === 1 && "bg-muted font-medium",
                )}
              >
                <span className="truncate font-mono">{name}</span>
                <span className="text-muted-foreground">{kind}</span>
              </li>
            ))}
          </ul>
          <span className="mt-auto border-t p-2 text-xs text-muted-foreground">
            {r.keys.count(2814)}
          </span>
        </div>
        <div className="flex min-w-0 flex-1 flex-col">
          <div className="flex items-center gap-2 border-b px-3 py-2">
            <span className="truncate font-mono text-sm">user:1043</span>
            <Badge variant="secondary">{r.kinds.hash}</Badge>
            <Badge variant="outline" className="ml-auto">
              <Clock data-icon="inline-start" />
              {r.value.expiresIn(3600)}
            </Badge>
          </div>
          <div className="font-mono text-xs">
            {[
              ["name", "Bob Smith"],
              ["email", "bob@company.com"],
              ["plan", "pro"],
              ["seats", "12"],
            ].map(([field, value]) => (
              <div key={field} className="flex h-7 items-center border-b px-3">
                <span className="w-20 text-muted-foreground">{field}</span>
                <span className="truncate">{value}</span>
              </div>
            ))}
          </div>
          <div className="mt-auto flex gap-2 border-t p-2">
            <Button variant="outline" size="sm">
              <Plus data-icon="inline-start" />
              {r.value.addField}
            </Button>
            <Button variant="ghost" size="sm" className="ml-auto text-destructive">
              <Trash2 data-icon="inline-start" />
              {r.value.deleteKey}
            </Button>
          </div>
        </div>
      </div>
    </Frame>
  );
}

function Palette({ t }: { t: T }) {
  const p = t.app.palette;
  return (
    <Frame
      context={
        <>
          <Sqlite className="h-3 w-auto" /> analytics.db · SQLite
        </>
      }
    >
      <div className="absolute inset-0 bg-black/40" />
      <div className="absolute inset-x-8 top-6 rounded-xl border bg-popover shadow-2xl">
        <div className="flex items-center gap-2 border-b px-3 py-2.5 text-sm">
          <Search className="size-4 text-muted-foreground" />
          <span>
            new
            <span className="animate-pulse">▍</span>
          </span>
          <Kbd className="ml-auto">esc</Kbd>
        </div>
        <div className="p-1 text-sm">
          <div className="px-2 py-1 text-xs text-muted-foreground">{p.actions}</div>
          <div className="flex items-center gap-2 rounded-md bg-accent px-2 py-1.5">
            <Plus className="size-4 text-muted-foreground" />
            {p.newConnection}
            <Kbd className="ml-auto">⌘N</Kbd>
          </div>
          <div className="flex items-center gap-2 rounded-md px-2 py-1.5">
            <Play className="size-4 text-muted-foreground" />
            {p.newQuery}
            <Kbd className="ml-auto">⌘T</Kbd>
          </div>
          <div className="px-2 pt-2 pb-1 text-xs text-muted-foreground">{p.connections}</div>
          {[
            ["shop_staging", <Postgresql key="pg" className="size-4" />],
            ["shop_production", <Postgresql key="pg2" className="size-4" />],
            ["cache", <Redis key="r" className="size-4" />],
          ].map(([name, icon]) => (
            <div key={name as string} className="flex items-center gap-2 rounded-md px-2 py-1.5">
              {icon}
              {name}
            </div>
          ))}
        </div>
      </div>
    </Frame>
  );
}

/** One frame per item of the timeline copy, in the same order. */
const frames: ((t: T, sample: Sample) => ReactNode)[] = [
  (t) => <Connect t={t} />,
  (t) => <NewDatabase t={t} />,
  (t) => <LocalDatabases t={t} />,
  (t) => <HostKey t={t} />,
  (t) => <Query t={t} />,
  (t) => <Filters t={t} />,
  (t) => <Changes t={t} />,
  (t) => <Confirm t={t} />,
  (t, sample) => <Propose t={t} question={sample.change} />,
  (t) => <RedisKeys t={t} />,
  (t) => <Palette t={t} />,
];

/** The features of the app, one cropped window each, along a line. */
export function Timeline({
  items,
  locale,
}: {
  items: Messages["landing"]["timeline"]["items"];
  locale: Locale;
}) {
  // Resolved here: the copy has functions, which cannot be passed from the server.
  const { desktop: t, landing } = getMessages(locale);
  return (
    <ol className="relative">
      {/* The line only on large screens: on small ones it takes width the frames need. */}
      <span
        aria-hidden
        className="absolute top-2 bottom-2 left-1/2 hidden w-px bg-gradient-to-b from-border via-border to-transparent lg:block"
      />
      {items.map((item, index) => {
        const flip = index % 2 === 1;
        return (
          <li
            key={item.title}
            className="relative grid grid-cols-1 gap-6 pb-16 last:pb-0 lg:grid-cols-2 lg:gap-20 lg:pb-24"
          >
            <span
              aria-hidden
              className="absolute top-1.5 left-1/2 hidden size-[15px] -translate-x-1/2 items-center justify-center rounded-full border bg-background lg:flex"
            >
              <span className="size-[7px] rounded-full bg-primary" />
            </span>
            <div className={cn("min-w-0", flip ? "lg:order-2" : "lg:text-right")}>
              <p className="text-xs text-muted-foreground">{String(index + 1).padStart(2, "0")}</p>
              <h3 className="mt-2 font-heading text-3xl font-bold tracking-tight">{item.title}</h3>
              <p className="mt-3 text-muted-foreground lg:text-lg">{item.body}</p>
              <ul
                className={cn(
                  "mt-5 flex flex-wrap gap-2 text-xs text-muted-foreground",
                  !flip && "lg:justify-end",
                )}
              >
                {item.facts.map((fact) => (
                  <li key={fact} className="flex items-center rounded-md border px-2 py-1">
                    {fact.startsWith("⌘") ? <Kbd>{fact}</Kbd> : fact}
                  </li>
                ))}
              </ul>
            </div>
            {/* min-w-0: a grid column must not grow to the frame's design width. */}
            <div className={cn("min-w-0", flip && "lg:order-1")}>
              {frames[index]?.(t, landing.showcase.sample)}
            </div>
          </li>
        );
      })}
    </ol>
  );
}
