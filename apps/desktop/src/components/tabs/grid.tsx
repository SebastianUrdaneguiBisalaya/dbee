import { useVirtualizer } from "@tanstack/react-virtual";
import { ArrowDown, ArrowUp } from "lucide-react";
import { useEffect, useRef } from "react";

import { cn } from "@dbee/ui/lib/utils";

import type { Sort, Value } from "../../ipc";
import type { Page } from "../../stores/tabs";

const ROW_HEIGHT = 28;
const COLUMN_WIDTH = 180;
// Longer values are cut, so a huge one cannot freeze the layout.
const MAX_TEXT = 1000;

const text = (value: Value) => {
  if (value.type === "null") return "NULL";
  if (value.type === "bytes") {
    const hex = value.value.slice(0, 32).map((byte) => byte.toString(16).padStart(2, "0"));
    return `\\x${hex.join("")}${value.value.length > 32 ? "…" : ""}`;
  }
  return String(value.value).slice(0, MAX_TEXT);
};

/** One page of rows. Only the cells in sight are rendered. */
export function Grid({
  page,
  sort,
  onSort,
}: {
  page: Page;
  sort: Sort[];
  onSort: (column: string, additive: boolean) => void;
}) {
  const { columns, rows } = page;
  const scroller = useRef<HTMLDivElement>(null);
  // The React Compiler is not used, so nothing memoizes what they return.
  // oxlint-disable-next-line react/incompatible-library
  const vertical = useVirtualizer({
    count: rows.length,
    getScrollElement: () => scroller.current,
    estimateSize: () => ROW_HEIGHT,
    scrollMargin: ROW_HEIGHT,
    overscan: 10,
  });
  // oxlint-disable-next-line react/incompatible-library
  const horizontal = useVirtualizer({
    horizontal: true,
    count: columns.length,
    getScrollElement: () => scroller.current,
    estimateSize: () => COLUMN_WIDTH,
    overscan: 2,
  });
  // Another page starts at its first row.
  useEffect(() => scroller.current?.scrollTo({ top: 0 }), [page]);
  const cells = horizontal.getVirtualItems();

  return (
    <div
      ref={scroller}
      // Focusable, so the keyboard can scroll it.
      // oxlint-disable-next-line jsx-a11y/no-noninteractive-tabindex
      tabIndex={0}
      className="min-h-0 flex-1 overflow-auto font-mono text-xs outline-none select-text focus-visible:ring-2 focus-visible:ring-ring/50 focus-visible:ring-inset"
    >
      <table
        aria-rowcount={rows.length + 1}
        aria-colcount={columns.length}
        className="relative block"
        style={{ width: horizontal.getTotalSize(), height: vertical.getTotalSize() + ROW_HEIGHT }}
      >
        <thead className="contents">
          <tr
            className="sticky top-0 z-10 block w-full border-b bg-muted"
            style={{ height: ROW_HEIGHT }}
          >
            {cells.map(({ index, start }) => {
              const column = columns[index];
              const position = sort.findIndex((entry) => entry.column === column?.name);
              const sorted = sort[position];
              const Arrow = sorted?.descending ? ArrowDown : ArrowUp;
              return (
                <th
                  key={index}
                  aria-sort={sorted && (sorted.descending ? "descending" : "ascending")}
                  className="absolute top-0 block border-r text-left font-medium"
                  style={{ left: start, width: COLUMN_WIDTH, height: ROW_HEIGHT }}
                >
                  {column && (
                    <button
                      type="button"
                      title={`${column.name} · ${column.typeName}. Shift to sort by several.`}
                      onClick={(event) => onSort(column.name, event.shiftKey)}
                      className="flex size-full items-center gap-1 px-2 outline-none hover:bg-background/50 focus-visible:ring-2 focus-visible:ring-ring/50 focus-visible:ring-inset"
                    >
                      <span className="truncate">{column.name}</span>
                      {sorted && <Arrow className="size-3 shrink-0" />}
                      {sorted && sort.length > 1 && <span>{position + 1}</span>}
                    </button>
                  )}
                </th>
              );
            })}
          </tr>
        </thead>
        <tbody className="contents">
          {vertical.getVirtualItems().map(({ index, start }) => (
            <tr
              key={index}
              className="absolute inset-x-0 block border-b hover:bg-muted/50"
              style={{ top: start, height: ROW_HEIGHT }}
            >
              {cells.map((cell) => {
                const value = rows[index]?.[cell.index];
                if (!value) return null;
                const shown = text(value);
                return (
                  <td
                    key={cell.index}
                    title={shown}
                    className={cn(
                      "absolute top-0 block h-full truncate border-r px-2 leading-7",
                      value.type === "null" && "text-muted-foreground italic",
                    )}
                    style={{ left: cell.start, width: COLUMN_WIDTH }}
                  >
                    {shown}
                  </td>
                );
              })}
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}
