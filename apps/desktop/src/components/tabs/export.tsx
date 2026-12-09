import { ChevronDown, Download } from "lucide-react";

import { Button } from "@dbee/ui/components/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@dbee/ui/components/dropdown-menu";

import type { ExportFormat, ExportSource } from "../../ipc";
import { useMessages } from "../../stores/locale";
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
  variant = "ghost",
}: {
  id: string;
  /** Null when there is nothing to export. */
  source: ExportSource | null;
  disabled: boolean;
  variant?: "ghost" | "outline";
}) {
  const exportRows = useTabs((state) => state.exportRows);
  const t = useMessages().tabs.export;

  return (
    <DropdownMenu>
      <DropdownMenuTrigger
        render={<Button variant={variant} size="sm" disabled={disabled || !source} />}
      >
        <Download data-icon="inline-start" />
        {t.label}
        <ChevronDown data-icon="inline-end" />
      </DropdownMenuTrigger>
      <DropdownMenuContent>
        {formats.map(({ value, label }) => (
          <DropdownMenuItem
            key={value}
            onClick={() => source && void exportRows(id, source, value)}
          >
            {t.download(label)}
          </DropdownMenuItem>
        ))}
      </DropdownMenuContent>
    </DropdownMenu>
  );
}
