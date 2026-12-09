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
import { useMessages } from "../../stores/locale";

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
  const t = useMessages().tabs.sort;

  return (
    <DropdownMenu>
      <DropdownMenuTrigger render={<Button variant="outline" size="sm" />}>
        <Arrow data-icon="inline-start" />
        <span className="max-w-40 truncate">{first?.column ?? t.label}</span>
        {rest.length > 0 && <span className="text-muted-foreground">+{rest.length}</span>}
        <ChevronDown data-icon="inline-end" />
      </DropdownMenuTrigger>
      <DropdownMenuContent align="start" className="max-h-80 min-w-48">
        <DropdownMenuGroup>
          <DropdownMenuLabel>{t.by}</DropdownMenuLabel>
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
                <DropdownMenuRadioItem value="ascending">{t.ascending}</DropdownMenuRadioItem>
                <DropdownMenuRadioItem value="descending">{t.descending}</DropdownMenuRadioItem>
              </DropdownMenuRadioGroup>
            </DropdownMenuGroup>
            <DropdownMenuSeparator />
            <DropdownMenuItem onClick={() => onChange([])}>{t.clear}</DropdownMenuItem>
          </>
        )}
      </DropdownMenuContent>
    </DropdownMenu>
  );
}
