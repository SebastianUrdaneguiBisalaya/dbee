import { Check, ChevronsUpDown } from "lucide-react";
import { useState } from "react";

import { Button } from "@dbee/ui/components/button";
import {
  Command,
  CommandEmpty,
  CommandInput,
  CommandItem,
  CommandList,
} from "@dbee/ui/components/command";
import { Popover, PopoverContent, PopoverTrigger } from "@dbee/ui/components/popover";

import type { ConnectionId } from "../../ipc";
import { useDefaultSchema } from "../../stores/default-schema";
import { useSchema } from "../../stores/schema";
import { useTabs } from "../../stores/tabs";

/**
 * The schema unqualified names resolve to in every session of a PostgreSQL
 * connection. Lists what the sidebar lists, system schemas included when shown.
 */
export function SchemaPicker({ connection }: { connection: ConnectionId }) {
  const [open, setOpen] = useState(false);
  const current = useDefaultSchema((state) => state.schemas[connection]);
  const objects = useSchema((state) => state.explorers[connection]?.objects);
  const chooseSchema = useTabs((state) => state.chooseSchema);
  if (!current) return null;
  const schemas = objects?.status === "ready" ? objects.data.schemas : [current];

  return (
    <Popover open={open} onOpenChange={setOpen}>
      <PopoverTrigger
        render={<Button variant="ghost" size="xs" className="text-muted-foreground" />}
        title="Default schema of unqualified names"
      >
        Schema: <span className="text-foreground">{current}</span>
        <ChevronsUpDown data-icon="inline-end" />
      </PopoverTrigger>
      <PopoverContent align="end" side="top" className="w-56 p-0">
        <Command>
          <CommandInput placeholder="Search schemas…" />
          <CommandList>
            <CommandEmpty>No schema found.</CommandEmpty>
            {schemas.map((schema) => (
              <CommandItem
                key={schema}
                value={schema}
                onSelect={() => {
                  setOpen(false);
                  if (schema !== current) void chooseSchema(connection, schema);
                }}
              >
                {schema}
                {schema === current && <Check className="ml-auto" />}
              </CommandItem>
            ))}
          </CommandList>
        </Command>
      </PopoverContent>
    </Popover>
  );
}
