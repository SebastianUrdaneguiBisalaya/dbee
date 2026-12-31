import type { ResultView, Value } from "../ipc";
import type { Page } from "../stores/tabs";

export type ChartView = Extract<ResultView, { type: "chart" }>;

/** A place on the horizontal axis, or a slice. */
export type Point = {
  label: string;
  /** One for each series; null leaves a gap. */
  values: (number | null)[];
  /** The same as the database wrote them, with every digit. */
  exact: string[];
};

export type ChartData = { series: string[]; points: Point[] };

/** Why a result is shown as a table instead. */
export type Misfit =
  | "columns"
  | "empty"
  | "tooMany"
  | "tooManySeries"
  | "notNumbers"
  | "repeated"
  | "negative";

// As many as there are colors that can be told apart.
export const MAX_SERIES = 8;
const MAX_BARS = 60;

const text = (value: Value | undefined) =>
  !value || value.type === "null" ? "NULL" : String(value.value);

/** Null for no value, and undefined for something that is not a number. */
const numeric = (value: Value | undefined) => {
  if (!value || value.type === "null") return null;
  if (value.type !== "int" && value.type !== "float" && value.type !== "decimal") return undefined;
  const number = Number(value.value);
  return Number.isFinite(number) ? number : undefined;
};

const DATED = /^\d{4}-\d{2}/;

// How to order the labels, or null to leave them as they came.
const order = (values: Value[]) => {
  if (values.every((value) => typeof numeric(value) === "number")) {
    return (a: string, b: string) => Number(a) - Number(b);
  }
  if (values.every((value) => DATED.test(text(value)))) {
    return (a: string, b: string) => (a < b ? -1 : 1);
  }
  return null;
};

type Read = { points: Point[]; series: string[] } | Misfit;

const readColumns = (page: Page, x: number, columns: number[], names: string[]): Read => {
  const points: Point[] = [];
  for (const row of page.rows) {
    const values: (number | null)[] = [];
    for (const column of columns) {
      const number = numeric(row[column]);
      if (number === undefined) return "notNumbers";
      values.push(number);
    }
    points.push({ label: text(row[x]), values, exact: columns.map((column) => text(row[column])) });
  }
  return { points, series: names };
};

// One series for each value of a column, which the model cannot know.
const readSplit = (page: Page, x: number, column: number, split: number): Read => {
  const series = new Map<string, number>();
  const points = new Map<string, Point>();
  const labels: Value[] = [];
  for (const row of page.rows) {
    const number = numeric(row[column]);
    if (number === undefined) return "notNumbers";
    const name = text(row[split]);
    const index = series.get(name) ?? series.size;
    if (index === MAX_SERIES) return "tooManySeries";
    series.set(name, index);
    const label = text(row[x]);
    let point = points.get(label);
    if (!point) {
      point = { label, values: [], exact: [] };
      points.set(label, point);
      labels.push(row[x] ?? { type: "null" });
    }
    if (point.exact[index] !== undefined) return "repeated";
    point.values[index] = number;
    point.exact[index] = text(row[column]);
  }
  // A series that lacks the first moments would leave them at the end.
  const compare = order(labels);
  const sorted = [...points.values()];
  if (compare) sorted.sort((a, b) => compare(a.label, b.label));
  return {
    series: [...series.keys()],
    points: sorted.map(({ label, values, exact }) => ({
      label,
      values: Array.from({ length: series.size }, (_, index) => values[index] ?? null),
      exact: Array.from({ length: series.size }, (_, index) => exact[index] ?? "NULL"),
    })),
  };
};

/** What a chart draws of a result, or why it cannot. */
export const chartData = (view: ChartView, page: Page): ChartData | Misfit => {
  const find = (name: string) => page.columns.findIndex((column) => column.name === name);
  const x = find(view.x.name);
  const columns = view.series.map(({ name }) => find(name));
  const split = view.split && find(view.split.name);
  const [first] = columns;
  // A saved query can return other columns when it runs again.
  if (x < 0 || first === undefined || columns.includes(-1) || split === -1) return "columns";
  if (page.rows.length === 0) return "empty";
  // Part of the rows would be read as all of them.
  if (page.hasMore) return "tooMany";

  const names = view.series.map(({ name, header }) => header ?? name);
  const read =
    split === null ? readColumns(page, x, columns, names) : readSplit(page, x, first, split);
  if (typeof read === "string") return read;
  const { points, series } = read;
  if (view.kind === "bar" && points.length * series.length > MAX_BARS) return "tooMany";
  if (view.kind === "pie") {
    if (points.length > MAX_SERIES) return "tooMany";
    const values = points.map((point) => point.values[0] ?? 0);
    if (values.some((value) => value < 0)) return "negative";
    if (values.every((value) => value === 0)) return "empty";
  }
  return { points, series };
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
