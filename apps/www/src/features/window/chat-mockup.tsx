import {
  ArrowUp,
  ChartColumn,
  Check,
  ChevronDown,
  Copy,
  Download,
  Eye,
  EyeOff,
  Maximize2,
  Palette,
  Paperclip,
  RotateCcw,
  SquarePen,
  Table2,
  TextCursorInput,
  Trash2,
  SquareTerminal,
  X,
  type LucideIcon,
} from "lucide-react";
import type { ReactNode } from "react";

import type { Locale, Messages } from "@dbee/i18n";
import { Button } from "@dbee/ui/components/button";
import { Input } from "@dbee/ui/components/input";
import {
  InputGroup,
  InputGroupAddon,
  InputGroupButton,
  InputGroupTextarea,
} from "@dbee/ui/components/input-group";
import { Postgresql } from "@dbee/ui/components/svgs/postgresql";
import { ToggleGroup, ToggleGroupItem } from "@dbee/ui/components/toggle-group";
import { cn } from "@dbee/ui/lib/utils";

import { CustomersChart, RevenueChart } from "./charts";
import { Sql } from "./sql";

type Props = {
  t: Messages["desktop"];
  /** The invented conversation, in the language of the page. */
  sample: Messages["landing"]["showcase"]["sample"];
  locale: Locale;
};

const MODEL = "Claude Sonnet 5.6";

const revenueSql = [
  "SELECT date_trunc('month', o.created_at)::date AS month,",
  "       c.name AS category, sum(i.quantity * i.price) AS revenue",
  "FROM public.orders o JOIN public.order_items i ON i.order_id = o.id",
  "JOIN public.products p ON p.id = i.product_id",
  "JOIN public.categories c ON c.id = p.category_id",
  "WHERE o.created_at >= '2026-01-01'",
  "GROUP BY 1, 2 ORDER BY 1",
];

/** The query of the sidebar, which is also the one in the editor. */
export const customersSql = [
  "SELECT c.name, count(*) AS orders,",
  "       sum(o.total) AS spent",
  "FROM public.orders o",
  "JOIN public.customers c",
  "  ON c.id = o.customer_id",
  "WHERE o.status = 'paid'",
  "GROUP BY c.name",
  "ORDER BY spent DESC LIMIT 6",
];

export const customers = [
  { name: "Emily Brown", orders: 14, spent: 4980 },
  { name: "Carol Davis", orders: 11, spent: 4310 },
  { name: "Henry Clark", orders: 12, spent: 3870 },
  { name: "Alice Johnson", orders: 9, spent: 3240 },
  { name: "Grace Lee", orders: 8, spent: 2760 },
  { name: "Jack Walker", orders: 6, spent: 2150 },
];

function Action({ icon: Icon }: { icon: LucideIcon }) {
  return (
    <Button variant="ghost" size="icon-xs" className="text-muted-foreground">
      <Icon />
    </Button>
  );
}

function Question({ children }: { children: ReactNode }) {
  return (
    <p className="max-w-[80%] self-end rounded-2xl bg-muted px-3.5 py-2 text-sm leading-relaxed">
      {children}
    </p>
  );
}

/** A query of an answer, with its result as a chart. */
function Query({
  t,
  sql,
  title,
  count,
  beside = false,
  children,
}: {
  t: Messages["desktop"];
  sql: string[];
  title: string;
  /** Rows and time, as the app writes them. */
  count: string;
  /** Whether it is next to the tabs, in analysis mode. */
  beside?: boolean;
  children: ReactNode;
}) {
  return (
    <section className="overflow-hidden rounded-lg border">
      <header className="flex h-8 items-center gap-1.5 border-b bg-muted/40 pr-1.5 pl-3 text-xs text-muted-foreground">
        <Check className="size-3.5" />
        <span className="mr-auto">{t.chat.query}</span>
        {beside && (
          <span className="flex items-center gap-1 text-foreground">
            <Eye className="size-3.5" />
            {t.chat.analysis.rowsSent}
          </span>
        )}
        {beside && <Action icon={TextCursorInput} />}
        <Action icon={SquareTerminal} />
        <Action icon={Copy} />
      </header>
      <div className="px-3 py-2 font-mono text-xs leading-5">
        <Sql lines={sql} />
      </div>
      <div className="flex min-h-9 items-center gap-2 border-t py-1 pr-1.5 pl-3">
        <h4 className="mr-auto truncate font-heading text-sm font-medium">{title}</h4>
        <Action icon={Palette} />
        <ToggleGroup size="sm" variant="outline" value={["chart"]}>
          <ToggleGroupItem value="chart">
            <ChartColumn />
          </ToggleGroupItem>
          <ToggleGroupItem value="table">
            <Table2 />
          </ToggleGroupItem>
        </ToggleGroup>
        <Action icon={Download} />
      </div>
      <div className="border-t p-4">{children}</div>
      <p className="border-t bg-muted/40 px-3 py-1 text-xs text-muted-foreground tabular-nums">
        {count}
      </p>
    </section>
  );
}

function AnswerFooter({ children }: { children: ReactNode }) {
  return (
    <footer className="-ml-1.5 flex items-center gap-0.5 text-xs text-muted-foreground tabular-nums">
      <Action icon={Copy} />
      <Action icon={RotateCcw} />
      <span className="ml-1.5">{children}</span>
    </footer>
  );
}

function Composer({ t, beside = false }: { t: Messages["desktop"]; beside?: boolean }) {
  const { chat } = t;
  return (
    <InputGroup className="rounded-2xl bg-background shadow-xs">
      <InputGroupTextarea
        readOnly
        placeholder={chat.placeholder}
        className="min-h-12 px-3.5 pt-3"
      />
      <InputGroupAddon align="block-end" className="gap-1 px-2 pb-2">
        {beside ? (
          <InputGroupButton size="icon-xs">
            <Paperclip />
          </InputGroupButton>
        ) : (
          <span className="flex items-center gap-1.5 px-1.5 text-sm font-normal">
            <Postgresql className="size-3.5" />
            shop_staging
            <span className="size-2 rounded-full bg-green-500" />
          </span>
        )}
        <InputGroupButton className="font-normal">
          {MODEL}
          <ChevronDown />
        </InputGroupButton>
        <InputGroupButton className="font-normal" variant={beside ? "secondary" : "ghost"}>
          {beside ? <Eye /> : <EyeOff />}
          {beside ? chat.analysis.on : chat.analysis.off}
        </InputGroupButton>
        <Button size="icon" className="ml-auto rounded-full">
          <ArrowUp />
        </Button>
      </InputGroupAddon>
    </InputGroup>
  );
}

/** The page of the chat, with its history. */
export function ChatMockup({ t, sample, locale }: Props) {
  const { chat } = t;
  const format = new Intl.NumberFormat(locale).format;
  const used = chat.tokens.counted(format(12480), format(612));
  return (
    <>
      <aside className="flex w-64 shrink-0 flex-col border-r bg-sidebar">
        <div className="flex items-center gap-1 px-3 pt-3">
          <h2 className="mr-auto text-sm font-medium">{chat.history}</h2>
          <Button variant="ghost" size="icon-sm">
            <Trash2 />
          </Button>
          <Button variant="ghost" size="icon-sm">
            <SquarePen />
          </Button>
        </div>
        <div className="border-b p-2">
          <Input type="search" placeholder={chat.search} />
        </div>
        <ul className="py-1">
          {sample.conversations.map(({ title, about }, index) => (
            <li key={title} className="px-1.5 py-0.5">
              <div
                className={cn(
                  "flex h-11 flex-col justify-center rounded-lg pr-8 pl-2",
                  index === 0 && "bg-muted",
                )}
              >
                <span className="truncate text-sm">{title}</span>
                <span className="truncate text-xs text-muted-foreground">{about}</span>
              </div>
            </li>
          ))}
        </ul>
      </aside>
      <main className="flex min-w-0 flex-1 flex-col">
        <div className="mx-auto flex min-h-0 w-full max-w-3xl flex-1 flex-col gap-5 overflow-hidden px-4 pt-5">
          <Question>{sample.revenue.question}</Question>
          <div className="flex flex-col gap-3">
            <p className="text-sm">{sample.revenue.answer}</p>
            <Query
              t={t}
              sql={revenueSql}
              title={sample.revenue.title}
              count={`${t.app.status.rows(33, "33")} · 41 ms`}
            >
              <RevenueChart categories={sample.revenue.categories} locale={locale} />
            </Query>
            <AnswerFooter>{used}</AnswerFooter>
          </div>
        </div>
        <div className="mx-auto flex w-full max-w-3xl shrink-0 flex-col gap-2 px-4 pt-2 pb-4">
          <Composer t={t} />
          <p className="text-center text-xs text-muted-foreground tabular-nums">
            {chat.tokens.total(used)}
          </p>
          <p className="text-center text-xs text-muted-foreground">{chat.mistakes}</p>
        </div>
      </main>
    </>
  );
}

/** The chat next to the tabs of an open database, in analysis mode. */
export function ChatSidebarMockup({ t, sample, locale }: Props) {
  const { chat } = t;
  const format = new Intl.NumberFormat(locale).format;
  const used = chat.tokens.counted(format(9310), format(428));
  return (
    <aside className="flex w-[380px] shrink-0 flex-col border-l">
      <div className="flex shrink-0 items-center gap-0.5 border-b p-1.5">
        <Button variant="ghost" size="sm" className="mr-auto min-w-0 shrink justify-start">
          <span className="truncate">{sample.customers.name}</span>
          <ChevronDown data-icon="inline-end" />
        </Button>
        {[SquarePen, Maximize2, X].map((Icon, index) => (
          <Button key={Icon.displayName ?? index} variant="ghost" size="icon-sm">
            <Icon />
          </Button>
        ))}
      </div>
      <div className="flex min-h-0 flex-1 flex-col gap-4 overflow-hidden px-4 pt-4">
        <Question>{sample.customers.question}</Question>
        <div className="flex flex-col gap-3">
          <Query
            t={t}
            beside
            sql={customersSql}
            title={sample.customers.title}
            count={`${t.app.status.rows(customers.length, format(customers.length))} · 18 ms`}
          >
            <CustomersChart customers={customers} format={format} />
          </Query>
          <p className="text-sm leading-relaxed">{sample.customers.answer}</p>
          <AnswerFooter>{used}</AnswerFooter>
        </div>
      </div>
      <div className="flex shrink-0 flex-col gap-2 px-4 pt-2 pb-4">
        <Composer t={t} beside />
        <p className="text-center text-xs text-muted-foreground">{chat.mistakes}</p>
      </div>
    </aside>
  );
}
