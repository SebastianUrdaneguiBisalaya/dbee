import type { Locale } from "@dbee/i18n";

const label = "fill-muted-foreground text-[11px] tabular-nums";

/** Revenue of each month of 2026, one number for each category. */
const revenue = [
  [18, 11, 6],
  [21, 12, 7],
  [19, 14, 9],
  [25, 15, 8],
  [28, 17, 11],
  [26, 19, 12],
  [31, 18, 14],
  [34, 21, 13],
  [32, 24, 16],
  [38, 25, 17],
  [44, 29, 21],
];

const colors = ["var(--chart-1)", "var(--chart-2)", "var(--chart-3)"];

/** Stacked bars, as the app draws the revenue of each category by month. */
export function RevenueChart({ categories, locale }: { categories: string[]; locale: Locale }) {
  const width = 734;
  const height = 220;
  const [left, top, bottom] = [44, 30, 22];
  const plot = height - top - bottom;
  const step = (width - left) / revenue.length;
  const y = (value: number) => top + plot - (value / 100) * plot;
  const month = new Intl.DateTimeFormat(locale, { month: "short", timeZone: "UTC" });
  return (
    <svg viewBox={`0 0 ${width} ${height}`} className="block w-full">
      {categories.map((name, index) => (
        <g key={name} transform={`translate(${left + index * 120} 6)`}>
          <rect width={10} height={10} rx={2} fill={colors[index]} />
          <text x={16} y={9} className={label}>
            {name}
          </text>
        </g>
      ))}
      {[0, 25, 50, 75, 100].map((value) => (
        <g key={value}>
          <line x1={left} x2={width} y1={y(value)} y2={y(value)} className="stroke-border" />
          <text x={left - 8} y={y(value) + 4} textAnchor="end" className={label}>
            {value}k
          </text>
        </g>
      ))}
      {revenue.map((parts, index) => {
        const x = left + index * step;
        const name = month.format(Date.UTC(2026, index, 1));
        return (
          <g key={name}>
            {parts.map((value, part) => {
              const under = parts.slice(0, part).reduce((sum, more) => sum + more, 0);
              return (
                <rect
                  key={categories[part]}
                  x={x + step * 0.18}
                  y={y(under + value)}
                  width={step * 0.64}
                  // A line between them, as the app leaves.
                  height={(value / 100) * plot - 1}
                  rx={1.5}
                  fill={colors[part]}
                />
              );
            })}
            <text x={x + step / 2} y={height - 6} textAnchor="middle" className={label}>
              {name}
            </text>
          </g>
        );
      })}
    </svg>
  );
}

/** One bar for each customer, in the width of the chat sidebar. */
export function CustomersChart({
  customers,
  format,
}: {
  customers: { name: string; spent: number }[];
  format: (value: number) => string;
}) {
  const row = 24;
  const left = 92;
  const longest = 170;
  const most = Math.max(...customers.map(({ spent }) => spent));
  return (
    <svg viewBox={`0 0 304 ${customers.length * row}`} className="block w-full">
      {customers.map(({ name, spent }, index) => {
        const bar = (spent / most) * longest;
        return (
          <g key={name} transform={`translate(0 ${index * row})`}>
            <text x={left - 8} y={16} textAnchor="end" className={label}>
              {name}
            </text>
            <rect x={left} y={4} width={bar} height={row - 8} rx={2} fill={colors[0]} />
            <text x={left + bar + 6} y={16} className={label}>
              {format(spent)}
            </text>
          </g>
        );
      })}
    </svg>
  );
}
