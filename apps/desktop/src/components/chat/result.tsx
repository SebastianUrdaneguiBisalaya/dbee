import { ChartColumn, Table2 } from "lucide-react";
import { lazy, Suspense, useMemo, useState } from "react";

import { ThemeMenu } from "#components/chat/theme-menu";
import { Spinner } from "#components/spinner";
import { Grid } from "#components/tabs/grid";
import { chartData, viewedPage } from "#lib/chart";
import { ToggleGroup, ToggleGroupItem } from "@dbee/ui/components/toggle-group";

import type { ChartTheme, ResultView } from "../../ipc";
import { useMessages } from "../../stores/locale";
import type { Page } from "../../stores/tabs";

// The chart library loads with the first chart.
const Chart = lazy(async () => {
  const chart = await import("#components/chat/chart");
  return { default: chart.Chart };
});

// Those of the grid, with room for its horizontal scrollbar.
const ROW_HEIGHT = 28;
const SCROLLBAR = 14;
const MAX_ROWS = 10;

/** The rows of a query as the model chose to show them. */
export function Result({
  page,
  view,
  asTable,
  onChange,
  onTheme,
}: {
  page: Page;
  view: ResultView | null;
  /** Whether the user prefers the table of a chart. */
  asTable: boolean;
  onChange: (asTable: boolean) => void;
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
  const heading = drawn && !asTable ? null : title;
  if (page.columns.length === 0) return null;

  return (
    <>
      {(title || drawable) && (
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
        </div>
      )}
      {misfit && (
        <p className="border-t px-3 py-2 text-xs text-muted-foreground">{c.misfits[misfit]}</p>
      )}
      {drawn && chart && !asTable ? (
        <div className="min-h-72 border-t">
          <Suspense fallback={<Spinner />}>
            <Chart
              kind={chart.kind}
              data={drawn}
              title={chart.title}
              theme={theme}
              onError={() => setFailure({ data: drawn, theme })}
            />
          </Suspense>
        </div>
      ) : (
        <div
          className="flex border-t"
          style={{
            height: (Math.min(page.rows.length, MAX_ROWS) + 1) * ROW_HEIGHT + SCROLLBAR,
          }}
        >
          <Grid page={table} />
        </div>
      )}
    </>
  );
}
