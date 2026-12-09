import { ChevronsUpDown, Layers } from "lucide-react";
import { useState } from "react";

import { Button } from "@dbee/ui/components/button";
import {
  Command,
  CommandEmpty,
  CommandGroup,
  CommandInput,
  CommandItem,
  CommandList,
} from "@dbee/ui/components/command";
import { Popover, PopoverContent, PopoverTrigger } from "@dbee/ui/components/popover";

import type { ConnectionId } from "../../ipc";
import { useDefaultSchema } from "../../stores/default-schema";
import { useMessages } from "../../stores/locale";
import { useSchema } from "../../stores/schema";
import { useTabs } from "../../stores/tabs";

/**
 * The schema unqualified names resolve to in every session of a PostgreSQL
 * connection. Lists what the sidebar lists, system schemas included when shown.
 */
export function SchemaPicker({
  connection,
  place = "bar",
}: {
  connection: ConnectionId;
  /** The status bar shows it small; the sidebar shows it full width. */
  place?: "bar" | "sidebar";
}) {
  const [open, setOpen] = useState(false);
  const current = useDefaultSchema((state) => state.schemas[connection]);
  const objects = useSchema((state) => state.explorers[connection]?.objects);
  const chooseSchema = useTabs((state) => state.chooseSchema);
  const t = useMessages().schema.picker;
  if (!current) return null;
  const schemas = objects?.status === "ready" ? objects.data.schemas : [current];

  return (
    <Popover open={open} onOpenChange={setOpen}>
      {place === "bar" ? (
        <PopoverTrigger
          render={<Button variant="ghost" size="xs" className="text-muted-foreground" />}
          title={t.hint}
        >
          {t.label} <span className="text-foreground">{current}</span>
          <ChevronsUpDown data-icon="inline-end" />
        </PopoverTrigger>
      ) : (
        <PopoverTrigger
          render={<Button variant="outline" size="sm" className="w-full justify-start" />}
          title={t.hint}
        >
          <Layers data-icon="inline-start" />
          <span className="truncate">{current}</span>
          <ChevronsUpDown data-icon="inline-end" className="ml-auto" />
        </PopoverTrigger>
      )}
      <PopoverContent
        align={place === "bar" ? "end" : "start"}
        side={place === "bar" ? "top" : "bottom"}
        className="w-56 p-0"
      >
        <Command>
          <CommandInput placeholder={t.search} />
          <CommandList>
            <CommandEmpty>{t.empty}</CommandEmpty>
            <CommandGroup>
              {schemas.map((schema) => (
                <CommandItem
                  key={schema}
                  value={schema}
                  // The item draws its own check at the far right.
                  data-checked={schema === current}
                  onSelect={() => {
                    setOpen(false);
                    if (schema !== current) void chooseSchema(connection, schema);
                  }}
                >
                  <span className="truncate">{schema}</span>
                </CommandItem>
              ))}
            </CommandGroup>
          </CommandList>
        </Command>
      </PopoverContent>
    </Popover>
  );
}
