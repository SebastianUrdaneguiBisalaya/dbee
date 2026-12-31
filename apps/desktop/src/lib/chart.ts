import type { ChartKind, ResultView, Value } from "../ipc";
import type { Page } from "../stores/tabs";

export type ChartView = Extract<ResultView, { type: "chart" }>;

/** What a chart draws for each row: its place, its numbers and its series. */
export type ChartRow = { x: string | number } & Partial<
  Record<"y" | "low" | "high" | "open" | "close", number | null>
> & { series?: string };

/** What the values of the horizontal axis are. */
export type Scale = "number" | "month" | "day" | "moment" | "text";

export type ChartData = {
  rows: ChartRow[];
  scale: Scale;
  /** Whether the rows belong to series, which need a color each. */
  several: boolean;
  names: { x: string; y: string; series: string };
};

/** Why a result is shown as a table instead. */
export type Misfit =
  | "columns"
  | "empty"
  | "tooMany"
  | "tooManySeries"
  | "notNumbers"
  | "notDates"
  | "repeated"
  | "negative"
  | "twoGroups"
  | "failed";

// As many as there are colors that can be told apart.
const MAX_SERIES = 8;
// Marks or places that can still be read in the width of the chat.
const MAX_ROWS: Partial<Record<ChartKind, number>> = {
  bar: 60,
  groupedBar: 60,
  stackedBar: 200,
  waterfall: 40,
  candlestick: 200,
  radar: 100,
  pyramid: 80,
};
const MAX_PLACES: Partial<Record<ChartKind, number>> = {
  pie: MAX_SERIES,
  donut: MAX_SERIES,
  stackedBar: 60,
  boxPlot: 30,
  radar: 16,
  heatmap: 60,
};

const text = (value: Value | undefined) =>
  !value || value.type === "null" ? "NULL" : String(value.value);

/** Null for no value, and undefined for something that is not a number. */
const numeric = (value: Value | undefined) => {
  if (!value || value.type === "null") return null;
  if (value.type !== "int" && value.type !== "float" && value.type !== "decimal") return undefined;
  const number = Number(value.value);
  return Number.isFinite(number) ? number : undefined;
};

const MONTH = /^\d{4}-\d{2}$/;
const DAY = /^\d{4}-\d{2}-\d{2}$/;
const MOMENT =
  /^(\d{4}-\d{2}-\d{2})[ T](\d{2}:\d{2}(?::\d{2}(?:\.\d+)?)?)(?:Z|[+-]\d{2}(?::?\d{2})?)?$/;

type Places = { scale: Scale; read: (value: Value | undefined) => string | number };

/** Reads the values of the horizontal axis as what all of them are. */
const placesOf = (values: (Value | undefined)[]): Places => {
  if (values.every((value) => typeof numeric(value) === "number")) {
    return { scale: "number", read: (value) => numeric(value) ?? 0 };
  }
  const written = values.map(text);
  if (written.every((value) => MONTH.test(value))) return { scale: "month", read: text };
  if (written.every((value) => DAY.test(value))) return { scale: "day", read: text };
  const moments = written.map((value) => MOMENT.exec(value));
  if (moments.every((moment) => moment !== null)) {
    // Truncating to a day or a month gives midnights.
    if (moments.every((moment) => /^[0:.]+$/.test(moment[2] ?? ""))) {
      return { scale: "day", read: (value) => text(value).slice(0, 10) };
    }
    return {
      scale: "moment",
      // Without its zone, so that it is shown as the database wrote it.
      read: (value) => text(value).replace(MOMENT, "$1T$2"),
    };
  }
  return { scale: "text", read: text };
};

// The numbers of each kind that has more than one in a mark.
const FIELDS = {
  rangeArea: ["low", "high"],
  candlestick: ["open", "high", "low", "close"],
} as const;

// Without its number or date, their marks have no place. For the others, NULL is
// one more category.
const PLACED = new Set<ChartKind>(["scatter", "calendar", "histogram", "candlestick"]);
// Those that leave the place of a missing value empty.
const GAPS = new Set<ChartKind>(["bar", "groupedBar", "stackedBar", "line", "area"]);

const isDated = (scale: Scale) => scale === "month" || scale === "day" || scale === "moment";

const named = ({ name, header }: { name: string; header: string | null }) => header ?? name;

/** What a chart draws of a result, or why it cannot. */
export const chartData = (view: ChartView, page: Page): ChartData | Misfit => {
  const { kind } = view;
  const find = (name: string) => page.columns.findIndex((column) => column.name === name);
  const x = find(view.x.name);
  const columns = view.series.map(({ name }) => find(name));
  const split = view.split && find(view.split.name);
  // A saved query can return other columns when it runs again.
  if (x < 0 || columns.includes(-1) || split === -1) return "columns";
  // Part of the rows would be read as all of them.
  if (page.hasMore) return "tooMany";

  const found = PLACED.has(kind) ? page.rows.filter((row) => row[x]?.type !== "null") : page.rows;
  const places = placesOf(found.map((row) => row[x]));
  const { scale } = places;
  if (kind === "histogram" && scale !== "number") return "notNumbers";
  if ((kind === "calendar" && scale !== "day") || (kind === "candlestick" && !isDated(scale))) {
    return "notDates";
  }
  if (kind === "scatter" && scale === "text") return "notNumbers";

  const fields = kind === "rangeArea" || kind === "candlestick" ? FIELDS[kind] : null;
  const several = !fields && (split !== null || columns.length > 1);
  const gaps = GAPS.has(kind);
  const rows: ChartRow[] = [];
  for (const row of found) {
    const place = places.read(row[x]);
    const numbers = columns.map((column) => numeric(row[column]));
    if (numbers.includes(undefined)) return "notNumbers";
    if (kind === "histogram") rows.push({ x: place });
    else if (fields) {
      if (numbers.includes(null)) continue;
      const mark: ChartRow = { x: place };
      for (const [index, field] of fields.entries()) mark[field] = numbers[index] ?? null;
      rows.push(mark);
    } else {
      for (const [index, y] of numbers.entries()) {
        if (y === undefined || (y === null && !gaps)) continue;
        const series = view.series[index];
        const name = split === null ? series && named(series) : text(row[split]);
        rows.push(several ? { x: place, y, series: name ?? "" } : { x: place, y });
      }
    }
  }
  if (rows.length === 0 || (columns.length > 0 && !fields && rows.every(({ y }) => y === null))) {
    return "empty";
  }

  const count = new Set(rows.map((row) => row.x)).size;
  const series = new Set(rows.map((row) => row.series)).size;
  if (rows.length > (MAX_ROWS[kind] ?? Infinity)) return "tooMany";
  if (count > (MAX_PLACES[kind] ?? Infinity)) return "tooMany";
  if (kind === "pyramid" && series !== 2) return "twoGroups";
  // The rows of a heatmap are not told apart by their color.
  if (kind === "heatmap" ? series > 40 : series > MAX_SERIES) return "tooManySeries";
  if (kind !== "scatter" && kind !== "boxPlot" && kind !== "histogram") {
    const marks = new Set(rows.map((row) => JSON.stringify([row.x, row.series])));
    if (marks.size < rows.length) return "repeated";
  }
  if (kind === "pie" || kind === "donut") {
    if (rows.some(({ y }) => (y ?? 0) < 0)) return "negative";
    if (rows.every(({ y }) => !y)) return "empty";
  }
  const [first] = view.series;
  return {
    rows,
    scale,
    several,
    names: {
      x: named(view.x),
      y: first && (view.series.length === 1 || split !== null) ? named(first) : "",
      series: view.split ? named(view.split) : "",
    },
  };
};

/** The rows of a result with the columns and headers of its view. */
export const viewedPage = (view: ResultView | null, page: Page): Page => {
  if (!view) return page;
  const headers = new Map(
    (view.type === "table"
      ? view.columns
      : [view.x, ...view.series, ...(view.split ? [view.split] : [])]
    ).map(({ name, header }) => [name, header ?? name]),
  );
  const columns = page.columns.map((column) =>
    Object.assign({}, column, { name: headers.get(column.name) ?? column.name }),
  );
  if (view.type === "chart") return { ...page, columns };
  const chosen = view.columns.map(({ name }) =>
    page.columns.findIndex((column) => column.name === name),
  );
  if (chosen.includes(-1)) return page;
  return {
    ...page,
    columns: chosen.flatMap((index) => columns[index] ?? []),
    rows: page.rows.map((row) => chosen.map((index) => row[index] ?? { type: "null" })),
  };
};
