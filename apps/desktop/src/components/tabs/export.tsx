import { Download } from "lucide-react";

import { Button } from "@dbee/ui/components/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@dbee/ui/components/dropdown-menu";

import type { ExportFormat, ExportSource } from "../../ipc";
import { useTabs } from "../../stores/tabs";

const formats: { value: ExportFormat; label: string }[] = [
  { value: "csv", label: "CSV" },
  { value: "json", label: "JSON" },
];

/** Writes every row of a table or a query to a file, not only the shown page. */
export function ExportMenu({
  id,
  source,
  disabled,
}: {
  id: string;
  /** Null when there is nothing to export. */
  source: ExportSource | null;
  disabled: boolean;
}) {
  const exportRows = useTabs((state) => state.exportRows);

  return (
    <DropdownMenu>
      <DropdownMenuTrigger
        render={<Button variant="ghost" size="sm" disabled={disabled || !source} />}
      >
        <Download data-icon="inline-start" />
        Export
      </DropdownMenuTrigger>
      <DropdownMenuContent>
        {formats.map(({ value, label }) => (
          <DropdownMenuItem
            key={value}
            onClick={() => source && void exportRows(id, source, value)}
          >
            All rows as {label}…
          </DropdownMenuItem>
        ))}
      </DropdownMenuContent>
    </DropdownMenu>
  );
}
