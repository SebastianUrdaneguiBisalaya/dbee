import { ChartColumn, Table2 } from "lucide-react";
import { lazy, Suspense, useMemo } from "react";

import { Spinner } from "#components/spinner";
import { Grid } from "#components/tabs/grid";
import { chartData, viewedPage } from "#lib/chart";
import { ToggleGroup, ToggleGroupItem } from "@dbee/ui/components/toggle-group";

import type { ResultView } from "../../ipc";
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
}: {
  page: Page;
  view: ResultView | null;
  /** Whether the user prefers the table of a chart. */
  asTable: boolean;
  onChange: (asTable: boolean) => void;
}) {
  const c = useMessages().chat;
  const table = useMemo(() => viewedPage(view, page), [view, page]);
  const chart = view?.type === "chart" ? view : null;
  const data = useMemo(() => chart && chartData(chart, page), [chart, page]);
  const drawn = data !== null && typeof data !== "string" ? data : null;
  const title = view?.title;
  if (page.columns.length === 0) return null;

  return (
    <>
      {(title || drawn) && (
        <div className="flex min-h-9 items-center gap-2 border-t py-1 pr-1.5 pl-3">
          <h4 className="mr-auto font-heading text-sm font-medium select-text">{title}</h4>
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
      {typeof data === "string" && (
        <p className="border-t px-3 py-2 text-xs text-muted-foreground">{c.misfits[data]}</p>
      )}
      {drawn && chart && !asTable ? (
        <div className="min-h-72 border-t p-3">
          <Suspense fallback={<Spinner />}>
            <Chart kind={chart.kind} data={drawn} label={title ?? c.chart} />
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
