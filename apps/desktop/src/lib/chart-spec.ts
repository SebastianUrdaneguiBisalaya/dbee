import type { ChartAssemblyInput } from "flint-chart";
import { resolveThemeSpec } from "flint-chart/core";

import type { ChartData, ChartRow, Scale } from "#lib/chart";

import type { ChartKind, ChartTheme } from "../ipc";

type Theme = NonNullable<ChartAssemblyInput["theme_spec"]>;
type Encodings = ChartAssemblyInput["chart_spec"]["encodings"];

/** The words of a chart that are not in its result. */
export type ChartWords = Record<"value" | "series" | "open" | "high" | "low" | "close", string>;

const TYPES: Record<ChartKind, string> = {
  bar: "Bar Chart",
  groupedBar: "Grouped Bar Chart",
  stackedBar: "Stacked Bar Chart",
  line: "Line Chart",
  area: "Area Chart",
  rangeArea: "Range Area Chart",
  pie: "Pie Chart",
  donut: "Donut Chart",
  scatter: "Scatter Plot",
  heatmap: "Heatmap",
  calendar: "Calendar Heatmap",
  histogram: "Histogram",
  boxPlot: "Boxplot",
  waterfall: "Waterfall Chart",
  radar: "Radar Chart",
  pyramid: "Pyramid Chart",
  candlestick: "Candlestick Chart",
};

const PRESETS: Record<Exclude<ChartTheme, "dbee">, string> = {
  economist: "economist",
  nyt: "nyt",
  bbc: "bbc",
  nature: "nature",
  mckinsey: "mckinsey",
  datawrapper: "datawrapper",
  powerbi: "powerbi",
  powerbiLight: "powerbi-light",
  apple: "apple",
  material: "material",
  swiss: "swiss",
  deStijl: "de-stijl",
  pop: "pop",
  cartoon: "cartoon",
};

const SEMANTICS: Record<Scale, string> = {
  number: "Number",
  month: "YearMonth",
  day: "Date",
  moment: "DateTime",
  text: "Category",
};

// Their series are told apart by a pattern.
const FILLED = new Set<ChartKind>(["groupedBar", "stackedBar", "area", "pie", "donut"]);

// Yellow, black and white first, and then colors that are told apart from
// their neighbors with any color vision.
const LIGHT = [
  "#e8a127",
  "#262626",
  "#2f7fd6",
  "#8f8f8f",
  "#c2410c",
  "#0f9d8a",
  "#8b5cf6",
  "#d9468b",
];
const DARK = [
  "#f2b036",
  "#f5f5f5",
  "#4a9af0",
  "#8a8a8a",
  "#ea6a35",
  "#22b8a2",
  "#a78bfa",
  "#ee6aa7",
];

const dbee = (dark: boolean, textured: boolean): Theme => {
  const colors = dark ? DARK : LIGHT;
  const surface = dark ? "#0a0a0a" : "#ffffff";
  const primary = dark ? "#fafafa" : "#0a0a0a";
  const muted = dark ? "#a1a1a1" : "#737373";
  const line = dark ? "#2b2b2b" : "#e5e5e5";
  const family = "'Figtree Variable', sans-serif";
  return {
    id: dark ? "dbee-dark" : "dbee",
    ink: {
      surface: { source: "house", canvas: surface, plot: surface, panel: surface },
      text: { primary, secondary: muted, muted, inverse: surface },
      structure: { grid: line, axis: line, rule: line, zero: muted, connector: muted },
      series: {
        single: colors[0],
        categorical: colors,
        categoricalExtended: colors,
        sequential: {
          stops: dark
            ? ["#3a2a0a", "#7a5613", "#b97f1f", "#f2b036", "#ffe3a8"]
            : ["#fdf0d5", "#f6cf85", "#e8a127", "#9c6410", "#4a2e05"],
          space: "lab",
          consumption: "interpolate",
        },
        status: { positive: colors[0], negative: colors[1], neutral: colors[3] },
        overflow: muted,
        selection: { signed: "status", statusUse: "anySigned" },
      },
      accent: colors[0],
    },
    type: {
      minSize: 10,
      headline: {
        family: "'DM Sans Variable', sans-serif",
        size: 15,
        weight: "semibold",
        color: primary,
      },
      deck: { family, size: 12, color: muted },
      axisLabel: { family, size: 11, color: muted },
      axisTitle: { family, size: 11, color: muted },
      keyLabel: { family, size: 11, color: muted },
      valueLabel: { family, size: 11, color: primary },
    },
    structure: {
      axis: {
        categorical: { line: "full", ticks: "omit" },
        measure: { line: "omit", ticks: "omit" },
      },
      grid: { measure: "quiet", category: "omit", style: "solid" },
      frame: "omit",
      baseline: "quiet",
    },
    marks: {
      bandFraction: 0.65,
      strokeWeight: 2,
      strokeCap: "round",
      strokeJoin: "round",
      // So that series are told apart without color.
      redundantEncoding: "always",
      redundantChannels: ["shape", "dash", ...(textured ? (["texture"] as const) : [])],
      texture: { pattern: "vary", ink: "darker" },
    },
    geometry: { band: { cornerRadius: 3 }, arc: { gap: 2 }, cell: { gap: 2, cornerRadius: 2 } },
    labels: { truncation: "never" },
    legend: {
      show: "always",
      placement: ["top"],
      direction: "horizontal",
      title: "whenAmbiguous",
    },
    dataLabels: { show: "whenTheyFit" },
    annotation: { axisTitles: "always" },
    layout: { titleBlock: { anchor: "start" } },
  };
};

// The house of a preset stays as it is, except that series are also told apart
// by the shape of their points and the dashes of their lines.
const preset = (id: string, kind: ChartKind): Theme => ({
  extends: id,
  // Some give two of the three kinds of step of a waterfall the same color.
  ...(kind === "waterfall"
    ? { ink: { series: { selection: { signed: "status", statusUse: "anySigned" } } } }
    : {}),
  marks: { redundantEncoding: "always", redundantChannels: ["shape", "dash"] },
});

/** The color behind a chart, or null for that of the app. */
export const paperOf = (theme: ChartTheme) =>
  theme === "dbee" ? null : (resolveThemeSpec(PRESETS[theme])?.ink?.surface?.canvas ?? "#ffffff");

type Field = keyof ChartRow;

/** The names that the axes, the legend and the tooltips show. */
const naming = ({ names }: ChartData, words: ChartWords) => {
  const taken = new Set<string>();
  const unique = (header: string) => {
    // Vega reads the straight ones as the quotes of its own expressions.
    const name = header.replaceAll("'", "’").replaceAll('"', "”").replaceAll("\\", "/");
    let free = name;
    for (let next = 2; taken.has(free); next += 1) free = `${name} (${next})`;
    taken.add(free);
    return free;
  };
  const fields: Record<Field, string> = {
    x: unique(names.x || words.value),
    y: unique(names.y || words.value),
    series: unique(names.series || words.series),
    open: unique(words.open),
    high: unique(words.high),
    low: unique(words.low),
    close: unique(words.close),
  };
  return fields;
};

const encodingsOf = (
  kind: ChartKind,
  { names, several }: ChartData,
  fields: Record<Field, string>,
): Encodings => {
  const { x } = fields;
  const y = { field: fields.y, title: names.y || null };
  const series = { field: fields.series, title: names.series || null };
  switch (kind) {
    case "groupedBar":
      return several ? { x, y, group: series } : { x, y };
    case "pie":
    case "donut":
      return { size: y, color: x };
    case "heatmap":
      return { x, y: series, color: y };
    case "calendar":
      return { x, color: y };
    case "histogram":
      return { x };
    case "pyramid":
      return { x: y, y: x, color: series };
    case "rangeArea":
      return { x, y: { field: fields.low, title: null }, y2: { field: fields.high, title: null } };
    case "candlestick":
      return { x, open: fields.open, high: fields.high, low: fields.low, close: fields.close };
    default:
      return several ? { x, y, color: series } : { x, y };
  }
};

// Their axis goes along the numbers. The others have a place for each value,
// such as a year.
const CONTINUOUS = new Set<ChartKind>(["line", "area", "rangeArea", "scatter", "histogram"]);

const isYear = (value: string | number) =>
  Number.isInteger(value) && Number(value) >= 1900 && Number(value) <= 2100;

const placeOf = (kind: ChartKind, { scale, rows }: ChartData) => {
  if (scale !== "number") return SEMANTICS[scale];
  if (!CONTINUOUS.has(kind)) return "Category";
  const dated = kind !== "scatter" && kind !== "histogram";
  return dated && rows.every(({ x }) => isYear(x)) ? "Year" : "Number";
};

/** How Flint is told to draw a chart. */
export const chartSpec = (
  kind: ChartKind,
  data: ChartData,
  {
    title,
    theme,
    dark,
    words,
  }: { title: string | null; theme: ChartTheme; dark: boolean; words: ChartWords },
): ChartAssemblyInput => {
  // Charts saved before there were grouped bars.
  const drawn = kind === "bar" && data.several ? "groupedBar" : kind;
  const fields = naming(data, words);
  const place = placeOf(drawn, data);
  const values = data.rows.map((row) => {
    const written: Record<string, string | number | null> = {};
    for (const [field, value] of Object.entries(row)) written[fields[field as Field]] = value;
    if (place === "Category") written[fields.x] = String(row.x);
    // Its tooltip reads the start of a day in UTC as local time, which can be
    // the day before.
    if (drawn === "calendar") written[fields.x] = `${row.x}T12:00:00`;
    return written;
  });
  return {
    data: { values },
    semantic_types: {
      [fields.x]: place,
      [fields.series]: "Category",
      ...Object.fromEntries(
        [fields.y, fields.low, fields.high, fields.open, fields.close].map((name) => [
          name,
          "Number",
        ]),
      ),
    },
    chart_spec: {
      chartType: TYPES[drawn],
      ...(title ? { title } : {}),
      encodings: encodingsOf(drawn, data, fields),
      // A value between two gaps is only seen with its point.
      ...(drawn === "line" && data.rows.some(({ y }) => y === null)
        ? { chartProperties: { showPoints: true } }
        : {}),
      baseSize: { width: 560, height: 280 },
    },
    theme_spec: theme === "dbee" ? dbee(dark, FILLED.has(drawn)) : preset(PRESETS[theme], drawn),
  };
};
