import { useVirtualizer } from "@tanstack/react-virtual";
import { ArrowDown, ArrowUp, Trash2, Undo2 } from "lucide-react";
import { useEffect, useRef } from "react";

import { fullName } from "#components/schema/structure";
import { Cell } from "#components/tabs/cell";
import type { Pending } from "#lib/changes";
import { foreignKeyOf, referenced, referencing, type Link, type Relations } from "#lib/links";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuGroup,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuTrigger,
} from "@dbee/ui/components/dropdown-menu";
import { cn } from "@dbee/ui/lib/utils";

import type { Sort, Value } from "../../ipc";
import { useMessages } from "../../stores/locale";
import type { Page, RowRef } from "../../stores/tabs";

const ROW_HEIGHT = 28;
const COLUMN_WIDTH = 180;
const GUTTER_WIDTH = 36;
// Wide enough for the digits of the last number, in the monospaced font.
const numberWidth = (last: number) => Math.max(40, String(last).length * 7 + 16);

const UNSORTED: Sort[] = [];

export type Editing = {
  pending: Pending;
  /** Whether loaded rows can be identified, so changed and deleted. */
  identified: boolean;
  setCell: (row: RowRef, column: string, value: Value | undefined) => void;
  toggleDelete: (row: RowRef) => void;
  attachFile: (row: RowRef, column: string) => void;
};

/** Where the rows of a table lead, and how to go there. */
export type Links = Relations & { follow: (link: Link) => void };

/** One page of rows. Only the cells in sight are rendered. */
export function Grid({
  page,
  sort = UNSORTED,
  onSort,
  editing,
  links,
}: {
  page: Page;
  sort?: Sort[];
  /** Missing when the result cannot be sorted. */
  onSort?: ((column: string, additive: boolean) => void) | undefined;
  /** Missing when the rows cannot be edited. */
  editing?: Editing | undefined;
  /** Missing when the rows are not of one table, or its relations are not read yet. */
  links?: Links | undefined;
}) {
  const { columns, rows } = page;
  // New rows come first.
  const inserts = editing?.pending.inserts ?? [];
  const count = inserts.length + rows.length;
  const numbers = numberWidth(page.offset + rows.length);
  const gutter = editing ? GUTTER_WIDTH : 0;
  const scroller = useRef<HTMLDivElement>(null);
  const t = useMessages().tabs.grid;
  // The React Compiler is not used, so nothing memoizes what they return.
  // oxlint-disable-next-line react/incompatible-library
  const vertical = useVirtualizer({
    count,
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
    paddingStart: numbers + gutter,
    overscan: 2,
  });
  // Another page, or a new row, is at the top.
  useEffect(() => {
    // Nothing is returned: Chromium gives a promise, which React would call to clean up.
    scroller.current?.scrollTo({ top: 0 });
  }, [page, inserts.length]);
  const cells = horizontal.getVirtualItems();

  return (
    <div className="relative flex min-h-0 min-w-0 flex-1">
      {/* When the scroller starts at a fraction of a pixel, rounding shows the rows over
          the header. Outside the scroller, so it is not clipped with them. */}
      <div
        aria-hidden
        className="pointer-events-none absolute inset-x-0 -top-px z-20 h-0.5 border-t bg-muted"
      />
      <div
        ref={scroller}
        // Focusable, so the keyboard can scroll it.
        // oxlint-disable-next-line jsx-a11y/no-noninteractive-tabindex
        tabIndex={0}
        className="min-w-0 flex-1 overflow-auto font-mono text-xs outline-none select-text focus-visible:ring-2 focus-visible:ring-ring/50 focus-visible:ring-inset"
      >
        <table
          aria-rowcount={count + 1}
          aria-colcount={columns.length}
          className="relative block"
          style={{ width: horizontal.getTotalSize(), height: vertical.getTotalSize() + ROW_HEIGHT }}
        >
          <thead className="contents">
            <tr
              className="sticky top-0 z-10 block w-full border-b bg-muted"
              style={{ height: ROW_HEIGHT }}
            >
              <th
                aria-label={t.rowNumber}
                className="sticky left-0 z-20 block h-full border-r bg-muted"
                style={{ width: numbers + gutter }}
              />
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
                    {column && onSort && (
                      <button
                        type="button"
                        title={t.sortHint(`${column.name} · ${column.typeName}`)}
                        onClick={(event) => onSort(column.name, event.shiftKey)}
                        className="flex size-full items-center gap-1 px-2 outline-none hover:bg-background/50 focus-visible:ring-2 focus-visible:ring-ring/50 focus-visible:ring-inset"
                      >
                        <span className="truncate">{column.name}</span>
                        {sorted && <Arrow className="size-3 shrink-0" />}
                        {sorted && sort.length > 1 && <span>{position + 1}</span>}
                      </button>
                    )}
                    {!onSort && (
                      <span
                        title={column && `${column.name} · ${column.typeName}`}
                        className="block truncate px-2 leading-7"
                      >
                        {column?.name}
                      </span>
                    )}
                  </th>
                );
              })}
            </tr>
          </thead>
          <tbody className="contents">
            {vertical.getVirtualItems().map(({ index, start }) => {
              const inserted = inserts[index];
              const position = index - inserts.length;
              const row: RowRef = inserted
                ? { type: "new", id: inserted.id }
                : { type: "loaded", index: position };
              const deleted = !inserted && editing?.pending.deletes.includes(position);
              const changes = inserted ? inserted.values : editing?.pending.updates[position];
              const canChange = editing && (inserted || (editing.identified && !deleted));
              const removable = editing && (inserted || editing.identified);
              return (
                <tr
                  key={inserted?.id ?? position}
                  className={cn(
                    "absolute inset-x-0 block border-b hover:bg-muted/50",
                    inserted && "bg-primary/10",
                    deleted && "bg-destructive/15 line-through",
                  )}
                  style={{ top: start, height: ROW_HEIGHT }}
                >
                  {/* One sticky cell: two would stack, since the row is a block. */}
                  <td
                    className="sticky left-0 z-[5] flex h-full border-r bg-background"
                    style={{ width: numbers + gutter }}
                  >
                    {/* Counted across pages; a new row has no number yet. */}
                    {!inserted && links && links.incoming.length > 0 ? (
                      <DropdownMenu>
                        <DropdownMenuTrigger
                          title={t.referencedBy}
                          className="flex h-full shrink-0 items-center justify-end px-2 text-muted-foreground tabular-nums underline-offset-2 outline-none select-none hover:text-foreground hover:underline focus-visible:ring-2 focus-visible:ring-ring/50 focus-visible:ring-inset"
                          style={{ width: numbers }}
                        >
                          {page.offset + position + 1}
                        </DropdownMenuTrigger>
                        <DropdownMenuContent align="start" className="w-auto">
                          <DropdownMenuGroup>
                            <DropdownMenuLabel>{t.referencedBy}</DropdownMenuLabel>
                            {links.incoming.map((key) => {
                              const values = rows[position];
                              const link = values && referencing(key, columns, values);
                              return (
                                <DropdownMenuItem
                                  key={`${fullName(key.table)}(${key.columns.join(",")})`}
                                  disabled={!link}
                                  onClick={() => link && links.follow(link)}
                                >
                                  {fullName(key.table)}
                                  <span className="text-muted-foreground">
                                    {key.columns.join(", ")}
                                  </span>
                                </DropdownMenuItem>
                              );
                            })}
                          </DropdownMenuGroup>
                        </DropdownMenuContent>
                      </DropdownMenu>
                    ) : (
                      <span
                        className="flex h-full shrink-0 items-center justify-end px-2 text-muted-foreground tabular-nums select-none"
                        style={{ width: numbers }}
                      >
                        {inserted ? "+" : page.offset + position + 1}
                      </span>
                    )}
                    {editing && (
                      <span
                        className="flex h-full shrink-0 items-center justify-center border-l"
                        style={{ width: GUTTER_WIDTH }}
                      >
                        {removable && (
                          <button
                            type="button"
                            aria-label={deleted ? t.keepRow : t.deleteRow}
                            title={deleted ? t.keepRow : t.deleteRow}
                            onClick={() => editing.toggleDelete(row)}
                            className="rounded p-1 text-muted-foreground outline-none hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring/50"
                          >
                            {deleted ? <Undo2 className="size-3" /> : <Trash2 className="size-3" />}
                          </button>
                        )}
                      </span>
                    )}
                  </td>
                  {cells.map((cell) => {
                    const { name: column, typeName } = columns[cell.index] ?? {};
                    if (column === undefined || typeName === undefined) return null;
                    const key = links && !inserted && foreignKeyOf(links, column);
                    const values = rows[position];
                    const link = key && values ? referenced(key, columns, values) : null;
                    return (
                      <Cell
                        // A query can return the same name twice.
                        key={cell.index}
                        original={inserted ? undefined : rows[position]?.[cell.index]}
                        change={changes?.[column]}
                        edit={
                          canChange ? (value) => editing.setCell(row, column, value) : undefined
                        }
                        typeName={typeName}
                        attach={canChange ? () => editing.attachFile(row, column) : undefined}
                        left={cell.start}
                        width={COLUMN_WIDTH}
                        link={
                          link && links
                            ? {
                                label: t.openReferenced(fullName(link.table)),
                                open: () => links.follow(link),
                              }
                            : undefined
                        }
                      />
                    );
                  })}
                </tr>
              );
            })}
          </tbody>
        </table>
      </div>
    </div>
  );
}
