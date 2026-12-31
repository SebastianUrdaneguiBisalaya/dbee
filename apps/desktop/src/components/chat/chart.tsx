import { FlintChart } from "flint-chart/react/vegalite";
import { useMemo, type Ref } from "react";
import { expressionInterpreter } from "vega-interpreter";

import type { ChartData } from "#lib/chart";
import { chartSpec, paperOf } from "#lib/chart-spec";

import type { ChartKind, ChartTheme } from "../../ipc";
import { useMessages } from "../../stores/locale";
import { isDark, useTheme } from "../../stores/theme";

import "./chart.css";

/** Draws a result. Its rows never leave the interface. */
export function Chart({
  kind,
  data,
  title,
  theme,
  onError,
  ref,
}: {
  kind: ChartKind;
  data: ChartData;
  title: string | null;
  theme: ChartTheme;
  onError: () => void;
  /** Where it is drawn, to make an image of it. */
  ref: Ref<HTMLElement>;
}) {
  const c = useMessages().chat;
  const dark = useTheme(isDark);
  const words = c.chartWords;
  const spec = useMemo(
    () => chartSpec(kind, data, { title, theme, dark, words }),
    [kind, data, title, theme, dark, words],
  );
  return (
    <figure
      ref={ref}
      className="min-h-72 min-w-0 overflow-x-auto p-3"
      style={{ backgroundColor: paperOf(theme) ?? undefined }}
    >
      <FlintChart
        spec={spec}
        renderer="svg"
        // The security policy of the app does not allow the default one, which
        // turns expressions into code.
        expressionInterpreter={expressionInterpreter}
        width="100%"
        fit="relayout"
        ariaLabel={title ?? c.chart}
        onError={onError}
      />
    </figure>
  );
}
