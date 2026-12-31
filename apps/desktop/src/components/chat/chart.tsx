import { useId } from "react";
import {
  Area,
  Bar,
  CartesianGrid,
  ComposedChart,
  Line,
  Pie,
  PieChart,
  ResponsiveContainer,
  Tooltip,
  XAxis,
  YAxis,
} from "recharts";

import type { ChartData, ChartView, Point } from "#lib/chart";

const HEIGHT = 260;
// With more, the dots would hide the line.
const MAX_DOTS = 30;
const MAX_TICK = 16;

const color = (index: number) => `var(--chart-${index + 1})`;

// Each series has its own pattern or dashes too, so that color is not needed.
const PATTERNS = [
  null,
  "M-2 2L2 -2M0 8L8 0M6 10L10 6",
  "M-2 6L2 10M0 0L8 8M6 -2L10 2",
  "M0 4H8",
  "M4 0V8",
  "M0 0L8 8M0 8L8 0",
  "M0 4H8M4 0V8",
  "M3 4H5",
];
const DASHES = ["", "7 4", "2 4", "10 4 2 4", "14 5", "5 2", "10 3 2 3 2 3", "1 5"];

const compact = new Intl.NumberFormat(undefined, {
  notation: "compact",
  maximumSignificantDigits: 4,
});
const precise = new Intl.NumberFormat(undefined, { maximumFractionDigits: 20 });
const share = new Intl.NumberFormat(undefined, { style: "percent", maximumFractionDigits: 1 });

// It takes text too, though its type does not say so, and a number would lose
// the last digits of a large decimal.
const written = (exact: string) =>
  exact === "NULL" ? exact : precise.format(exact as unknown as number);

const short = (label: string) =>
  label.length > MAX_TICK ? `${label.slice(0, MAX_TICK - 1)}…` : label;

const tick = { fill: "var(--muted-foreground)", fontSize: 11 };

function Patterns({ id, count }: { id: string; count: number }) {
  return (
    <defs>
      {PATTERNS.slice(0, count).map((path, index) => (
        <pattern
          key={path}
          id={`${id}-${index}`}
          width={8}
          height={8}
          patternUnits="userSpaceOnUse"
        >
          <rect width={8} height={8} fill={color(index)} />
          {path && <path d={path} stroke="var(--background)" strokeWidth={1.5} opacity={0.6} />}
        </pattern>
      ))}
    </defs>
  );
}

function Key({ index, line, id }: { index: number; line: boolean; id: string }) {
  return (
    <svg aria-hidden width={line ? 24 : 12} height={12} className="shrink-0">
      {line ? (
        <path
          d="M0 6H24"
          stroke={color(index)}
          strokeWidth={2}
          strokeDasharray={DASHES[index] ?? ""}
        />
      ) : (
        <rect width={12} height={12} rx={2} fill={`url(#${id}-${index})`} />
      )}
    </svg>
  );
}

type Row = { index: number; name: string; value: string };

function Readout({
  title,
  rows,
  line,
  id,
}: {
  title: string;
  rows: Row[];
  line: boolean;
  id: string;
}) {
  return (
    <div className="max-w-72 rounded-lg border bg-popover px-2.5 py-1.5 text-xs text-popover-foreground shadow-md">
      <p className="truncate text-muted-foreground">{title}</p>
      {rows.map(({ index, name, value }) => (
        <p key={index} className="flex items-center gap-2">
          <Key index={index} line={line} id={id} />
          <span className="font-medium tabular-nums">{value}</span>
          <span className="truncate text-muted-foreground">{name}</span>
        </p>
      ))}
    </div>
  );
}

// What the library gives back of what is under the pointer.
type Hovered = { active?: boolean; payload?: readonly { payload?: unknown }[] };

const hovered = ({ active, payload }: Hovered) =>
  active ? (payload?.[0]?.payload as { index: number } | undefined)?.index : undefined;

function Slices({ points, id }: { points: Point[]; id: string }) {
  const total = points.reduce((sum, { values }) => sum + (values[0] ?? 0), 0);
  const slices = points.map(({ label, values }, index) => ({
    index,
    name: label,
    value: values[0] ?? 0,
    fill: `url(#${id}-${index})`,
  }));
  const describe = (index: number) => share.format((points[index]?.values[0] ?? 0) / total);
  const readout = (state: Hovered) => {
    const index = hovered(state);
    const point = index === undefined ? undefined : points[index];
    if (index === undefined || !point) return null;
    const rows = [{ index, name: describe(index), value: written(point.exact[0] ?? "NULL") }];
    return <Readout title={point.label} rows={rows} line={false} id={id} />;
  };
  return (
    <>
      <ResponsiveContainer width="100%" height={HEIGHT}>
        <PieChart>
          <Patterns id={id} count={points.length} />
          <Pie
            data={slices}
            dataKey="value"
            nameKey="name"
            outerRadius="90%"
            stroke="var(--background)"
            strokeWidth={2}
            isAnimationActive={false}
          />
          <Tooltip isAnimationActive={false} content={readout} />
        </PieChart>
      </ResponsiveContainer>
      <Legend
        names={points.map(({ label }, index) => `${label} · ${describe(index)}`)}
        line={false}
        id={id}
      />
    </>
  );
}

function Legend({ names, line, id }: { names: string[]; line: boolean; id: string }) {
  return (
    <ul className="flex flex-wrap justify-center gap-x-4 gap-y-1 text-xs text-muted-foreground">
      {names.map((name, index) => (
        // Two columns can have the same header.
        // oxlint-disable-next-line react/no-array-index-key
        <li key={index} className="flex max-w-full min-w-0 items-center gap-1.5">
          <Key index={index} line={line} id={id} />
          <span className="truncate" title={name}>
            {name}
          </span>
        </li>
      ))}
    </ul>
  );
}

function Series({
  kind,
  data: { points, series },
  id,
}: {
  kind: Exclude<ChartView["kind"], "pie">;
  data: ChartData;
  id: string;
}) {
  const rows = points.map(({ label, values }, index) => ({ index, label, values }));
  const line = kind !== "bar";
  // A value between two gaps is only seen with its dot.
  const dots =
    points.length <= MAX_DOTS ||
    points.some(({ values }) => values.some((value) => value === null));
  const readout = (state: Hovered) => {
    const place = hovered(state);
    const point = place === undefined ? undefined : points[place];
    if (!point) return null;
    const read = series.map((name, index) => ({
      index,
      name,
      value: written(point.exact[index] ?? "NULL"),
    }));
    return <Readout title={point.label} rows={read} line={line} id={id} />;
  };
  const marks = series.map((name, index) => {
    const dataKey = (row: (typeof rows)[number]) => row.values[index] ?? null;
    if (kind === "bar") {
      return (
        <Bar
          // The order of the series does not change.
          // oxlint-disable-next-line react/no-array-index-key
          key={index}
          dataKey={dataKey}
          name={name}
          fill={`url(#${id}-${index})`}
          maxBarSize={24}
          radius={[4, 4, 0, 0]}
          isAnimationActive={false}
        />
      );
    }
    const shared = {
      dataKey,
      name,
      stroke: color(index),
      strokeWidth: 2,
      strokeDasharray: DASHES[index] ?? "",
      dot: dots && { r: 3, fill: color(index), stroke: "none" },
      activeDot: { r: 4, fill: color(index), stroke: "var(--background)", strokeWidth: 2 },
      isAnimationActive: false,
    };
    return kind === "line" ? (
      // oxlint-disable-next-line react/no-array-index-key
      <Line key={index} {...shared} />
    ) : (
      // oxlint-disable-next-line react/no-array-index-key
      <Area key={index} {...shared} fill={color(index)} fillOpacity={0.12} />
    );
  });
  return (
    <>
      <ResponsiveContainer width="100%" height={HEIGHT}>
        <ComposedChart data={rows} barGap={2} margin={{ top: 8, right: 12, bottom: 0, left: 0 }}>
          <Patterns id={id} count={series.length} />
          <CartesianGrid vertical={false} stroke="var(--border)" />
          <XAxis
            dataKey="label"
            tick={tick}
            tickFormatter={short}
            tickLine={false}
            axisLine={{ stroke: "var(--border)" }}
            minTickGap={16}
          />
          <YAxis
            width="auto"
            tick={tick}
            tickFormatter={(value: number) => compact.format(value)}
            tickLine={false}
            axisLine={false}
          />
          <Tooltip
            isAnimationActive={false}
            cursor={line ? { stroke: "var(--muted-foreground)" } : { fill: "var(--muted)" }}
            content={readout}
          />
          {marks}
        </ComposedChart>
      </ResponsiveContainer>
      <Legend names={series} line={line} id={id} />
    </>
  );
}

/** Draws a result. Its rows never leave the interface. */
export function Chart({
  kind,
  data,
  label,
}: {
  kind: ChartView["kind"];
  data: ChartData;
  label: string;
}) {
  // Its other characters are not valid in a reference to a pattern.
  const id = `chart${useId().replaceAll(/\W/g, "")}`;
  return (
    <figure aria-label={label} className="flex min-w-0 flex-col gap-2">
      {kind === "pie" ? (
        <Slices points={data.points} id={id} />
      ) : (
        <Series kind={kind} data={data} id={id} />
      )}
    </figure>
  );
}
