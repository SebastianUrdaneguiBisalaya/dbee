import { Check, Minus } from "lucide-react";

import type { Messages } from "@dbee/i18n";

type Copy = Messages["landing"]["support"];

/** What works on each engine, as a table. */
export function Support({ support }: { support: Copy }) {
  return (
    <section id="support" className="mx-auto max-w-6xl scroll-mt-20 px-6 pt-24">
      <h2 className="font-heading text-2xl font-bold tracking-tight">{support.title}</h2>
      <p className="mt-1 mb-5 text-sm text-muted-foreground">{support.note}</p>
      {/* Relative, so that its hidden texts scroll with it and do not widen the page. */}
      <div className="relative overflow-x-auto rounded-lg border">
        <table className="w-full min-w-[760px] text-sm">
          <thead className="border-b bg-muted/40 text-left text-xs text-muted-foreground">
            <tr>
              <th className="px-4 py-2.5 font-medium">{support.feature}</th>
              <th className="px-4 py-2.5 font-medium">PostgreSQL</th>
              <th className="px-4 py-2.5 font-medium">MySQL</th>
              <th className="px-4 py-2.5 font-medium">SQLite</th>
              <th className="px-4 py-2.5 font-medium">Redis</th>
            </tr>
          </thead>
          <tbody>
            {support.rows.map((row) => (
              <tr key={row.feature} className="border-b last:border-0">
                <td className="px-4 py-2.5">{row.feature}</td>
                <Cell value={row.postgres} copy={support} />
                <Cell value={row.mysql} copy={support} />
                <Cell value={row.sqlite} copy={support} />
                <Cell value={row.redis} copy={support} />
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      <p className="mt-3 text-xs text-muted-foreground">{support.redisTypes}</p>
    </section>
  );
}

/** One cell: a check, a dash for no, a long dash when it does not apply, or a short note. */
function Cell({ value, copy }: { value: boolean | string | null; copy: Copy }) {
  const cell = "px-4 py-2.5";
  if (value === true) {
    return (
      <td className={cell}>
        <Check aria-label={copy.yes} className="size-4 text-primary" />
      </td>
    );
  }
  if (value === false) {
    return (
      <td className={cell}>
        <Minus aria-label={copy.no} className="size-4 text-muted-foreground/60" />
      </td>
    );
  }
  if (value === null) {
    return (
      <td className={`${cell} text-muted-foreground/60`}>
        <span aria-hidden>—</span>
        <span className="sr-only">{copy.notApplicable}</span>
      </td>
    );
  }
  return <td className={`${cell} text-xs text-muted-foreground`}>{value}</td>;
}
