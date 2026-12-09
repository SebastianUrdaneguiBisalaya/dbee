import { ArrowDown, ArrowUp, ArrowUpDown, ChevronDown } from "lucide-react";

import { Button } from "@dbee/ui/components/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuGroup,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuRadioGroup,
  DropdownMenuRadioItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@dbee/ui/components/dropdown-menu";

import type { Column, Sort } from "../../ipc";

/**
 * The first sort column and its direction. Choosing a column replaces the
 * order; Shift-clicking the headers of the grid still adds more columns.
 */
export function SortMenu({
  columns,
  sort,
  onChange,
}: {
  columns: Column[];
  sort: Sort[];
  onChange: (sort: Sort[]) => void;
}) {
  const [first, ...rest] = sort;
  const Arrow = first ? (first.descending ? ArrowDown : ArrowUp) : ArrowUpDown;

  return (
    <DropdownMenu>
      <DropdownMenuTrigger render={<Button variant="outline" size="sm" />}>
        <Arrow data-icon="inline-start" />
        <span className="max-w-40 truncate">{first?.column ?? "Sort"}</span>
        {rest.length > 0 && <span className="text-muted-foreground">+{rest.length}</span>}
        <ChevronDown data-icon="inline-end" />
      </DropdownMenuTrigger>
      <DropdownMenuContent align="start" className="max-h-80 min-w-48">
        <DropdownMenuGroup>
          <DropdownMenuLabel>Sort by</DropdownMenuLabel>
          <DropdownMenuRadioGroup
            value={first?.column ?? ""}
            onValueChange={(column: string) =>
              onChange([{ column, descending: first?.descending ?? false }])
            }
          >
            {columns.map(({ name }) => (
              <DropdownMenuRadioItem key={name} value={name}>
                {name}
              </DropdownMenuRadioItem>
            ))}
          </DropdownMenuRadioGroup>
        </DropdownMenuGroup>
        {first && (
          <>
            <DropdownMenuSeparator />
            <DropdownMenuGroup>
              <DropdownMenuRadioGroup
                value={first.descending ? "descending" : "ascending"}
                onValueChange={(direction: string) =>
                  onChange([{ ...first, descending: direction === "descending" }, ...rest])
                }
              >
                <DropdownMenuRadioItem value="ascending">Ascending</DropdownMenuRadioItem>
                <DropdownMenuRadioItem value="descending">Descending</DropdownMenuRadioItem>
              </DropdownMenuRadioGroup>
            </DropdownMenuGroup>
            <DropdownMenuSeparator />
            <DropdownMenuItem onClick={() => onChange([])}>Clear sort</DropdownMenuItem>
          </>
        )}
      </DropdownMenuContent>
    </DropdownMenu>
  );
}
