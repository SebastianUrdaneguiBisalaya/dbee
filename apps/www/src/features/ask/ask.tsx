import {
  ChartColumn,
  Download,
  EyeOff,
  KeyRound,
  PenLine,
  SquareTerminal,
  type LucideIcon,
} from "lucide-react";

import type { Messages } from "@dbee/i18n";

/** One icon per item of the copy, in the same order. */
const icons: LucideIcon[] = [ChartColumn, Download, SquareTerminal, PenLine, EyeOff, KeyRound];

/** What the AI chat does, and what it sends. Its mockups are in the showcase. */
export function Ask({ ask }: { ask: Messages["landing"]["ask"] }) {
  return (
    <section id="ai" className="mx-auto max-w-6xl scroll-mt-20 px-6 pt-32">
      <div className="mb-10 max-w-2xl">
        <h2 className="font-heading text-4xl font-bold tracking-tight text-balance">{ask.title}</h2>
        <p className="mt-3 text-muted-foreground">{ask.lead}</p>
      </div>
      <ul className="grid gap-px overflow-hidden rounded-xl border bg-border sm:grid-cols-2 lg:grid-cols-3">
        {ask.items.map(({ title, body }, index) => {
          const Icon = icons[index] ?? ChartColumn;
          return (
            <li key={title} className="bg-background p-6">
              <Icon aria-hidden className="size-5 text-primary" />
              <h3 className="mt-4 font-heading text-lg font-bold">{title}</h3>
              <p className="mt-1.5 text-sm text-pretty text-muted-foreground">{body}</p>
            </li>
          );
        })}
      </ul>
    </section>
  );
}
