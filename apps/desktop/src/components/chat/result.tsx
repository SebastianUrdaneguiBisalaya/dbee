import { ChartColumn, Table2 } from "lucide-react";
import { lazy, Suspense, useMemo, useRef, useState } from "react";

import { ExportMenu } from "#components/chat/export";
import { ThemeMenu } from "#components/chat/theme-menu";
import { Spinner } from "#components/spinner";
import { Grid } from "#components/tabs/grid";
import { chartData, viewedPage } from "#lib/chart";
import { chartPicture, MAX_IMAGE_COLUMNS, MAX_IMAGE_ROWS, tablePicture } from "#lib/image";
import { ToggleGroup, ToggleGroupItem } from "@dbee/ui/components/toggle-group";

import type { ChartTheme, ExportFormat, ResultView } from "../../ipc";
import { useMessages } from "../../stores/locale";
import type { Page } from "../../stores/tabs";
import { isDark, useTheme } from "../../stores/theme";

// The chart library loads with the first chart.
const Chart = lazy(async () => {
  const chart = await import("#components/chat/chart");
  return { default: chart.Chart };
});

// Those of the grid, with room for its horizontal scrollbar.
const ROW_HEIGHT = 28;
const SCROLLBAR = 14;
const MAX_ROWS = 10;

const count = new Intl.NumberFormat();

/** The rows of a query as the model chose to show them. */
export function Result({
  page,
  view,
  asTable,
  onChange,
  onExport,
  onTheme,
}: {
  page: Page;
  view: ResultView | null;
  /** Whether the user prefers the table of a chart. */
  asTable: boolean;
  onChange: (asTable: boolean) => void;
  /** Null while its rows cannot be exported. */
  onExport: ((format: ExportFormat) => void) | null;
  /** Null while the answer is written, when its theme cannot be saved yet. */
  onTheme: ((theme: ChartTheme) => void) | null;
}) {
  const c = useMessages().chat;
  const table = useMemo(() => viewedPage(view, page), [view, page]);
  const chart = view?.type === "chart" ? view : null;
  const data = useMemo(() => chart && chartData(chart, page), [chart, page]);
  const drawable = data !== null && typeof data !== "string" ? data : null;
  const theme = chart?.theme ?? "dbee";
  const [failure, setFailure] = useState<{ data: unknown; theme: ChartTheme } | null>(null);
  const failed = drawable !== null && failure?.data === drawable && failure.theme === theme;
  const drawn = failed ? null : drawable;
  const misfit = failed ? "failed" : typeof data === "string" ? data : null;
  const title = view?.title;
  // The chart draws its own.
  const charted = drawn !== null && !asTable;
  // Without one, its bar would look like part of the statement above.
  const heading = charted ? null : (title ?? c.result);
  const figure = useRef<HTMLElement>(null);
  // What the image of the table leaves out.
  const left = [
    page.hasMore || table.rows.length > MAX_IMAGE_ROWS
      ? c.firstRows(count.format(Math.min(table.rows.length, MAX_IMAGE_ROWS)))
      : null,
    table.columns.length > MAX_IMAGE_COLUMNS
      ? c.firstColumns(count.format(MAX_IMAGE_COLUMNS))
      : null,
  ].filter((part) => part !== null);
  const note = charted || left.length === 0 ? null : left.join(" · ");
  const picture = () => {
    if (!charted) {
      return tablePicture(table, { title: title ?? null, note, dark: isDark(useTheme.getState()) });
    }
    if (!figure.current) throw new Error("the chart is not drawn yet");
    return chartPicture(figure.current);
  };
  if (page.columns.length === 0) return null;

  return (
    <>
      <div className="flex min-h-9 items-center gap-2 border-t py-1 pr-1.5 pl-3">
        <h4 className="mr-auto font-heading text-sm font-medium select-text">{heading}</h4>
        {drawable && onTheme && !asTable && <ThemeMenu theme={theme} onChange={onTheme} />}
        {drawn && (
          <ToggleGroup
            size="sm"
            variant="outline"
            aria-label={c.showAs}
            value={[asTable ? "table" : "chart"]}
            onValueChange={([next]) => {
              if (next) onChange(next === "table");
            }}
          >
            <ToggleGroupItem value="chart" aria-label={c.asChart} title={c.asChart}>
              <ChartColumn />
            </ToggleGroupItem>
            <ToggleGroupItem value="table" aria-label={c.asTable} title={c.asTable}>
              <Table2 />
            </ToggleGroupItem>
          </ToggleGroup>
        )}
        <ExportMenu
          title={title ?? null}
          kind={charted ? "chart" : "table"}
          note={note}
          picture={picture}
          onExport={onExport}
        />
      </div>
      {misfit && (
        <p className="border-t px-3 py-2 text-xs text-muted-foreground">{c.misfits[misfit]}</p>
      )}
      {charted && chart ? (
        <div className="min-h-72 border-t">
          <Suspense fallback={<Spinner />}>
            <Chart
              kind={chart.kind}
              data={drawn}
              title={chart.title}
              theme={theme}
              ref={figure}
              onError={() => setFailure({ data: drawn, theme })}
            />
          </Suspense>
        </div>
      ) : (
        <div className="border-t p-3">
          <div
            className="flex w-fit max-w-full overflow-hidden rounded-md border"
            style={{ maxHeight: (MAX_ROWS + 1) * ROW_HEIGHT + SCROLLBAR }}
          >
            {/* The last lines of the grid go under those of the frame. */}
            <div className="-mr-px -mb-px flex min-w-0 flex-1">
              <Grid page={table} />
            </div>
          </div>
        </div>
      )}
    </>
  );
}
