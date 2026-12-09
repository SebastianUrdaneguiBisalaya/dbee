import { CircleArrowUp, History, Keyboard, Plus, SquareTerminal, SunMoon } from "lucide-react";

import { DatabaseIcon, databaseNames } from "#components/connections/database-icon";
import { newQuery } from "#lib/actions";
import {
  Command,
  CommandDialog,
  CommandEmpty,
  CommandGroup,
  CommandInput,
  CommandItem,
  CommandList,
} from "@dbee/ui/components/command";

import { useConnections } from "../stores/connections";
import { usePalette } from "../stores/palette";
import { showShortcuts, toggleHistory } from "../stores/panels";
import { useTheme } from "../stores/theme";
import { useUpdates } from "../stores/updates";

const run = (action: () => void) => () => {
  usePalette.setState({ open: false });
  action();
};

/** Search of connections and actions. */
export function CommandPalette() {
  const connections = useConnections((state) => state.connections);

  return (
    <CommandDialog open onOpenChange={(open) => usePalette.setState({ open })}>
      <Command>
        <CommandInput placeholder="Search connections and actions…" />
        <CommandList>
          <CommandEmpty>Nothing found.</CommandEmpty>
          {connections.length > 0 && (
            <CommandGroup heading="Connections">
              {connections.map(({ id, name, params }) => (
                <CommandItem
                  key={id}
                  // Names can repeat, values cannot.
                  value={`${name} ${databaseNames[params.kind]} ${id}`}
                  onSelect={run(() => void useConnections.getState().open(id))}
                >
                  <DatabaseIcon kind={params.kind} className="size-4" />
                  {name}
                </CommandItem>
              ))}
            </CommandGroup>
          )}
          <CommandGroup heading="Actions">
            <CommandItem onSelect={run(() => useConnections.setState({ editing: "new" }))}>
              <Plus />
              New connection
            </CommandItem>
            <CommandItem onSelect={run(newQuery)}>
              <SquareTerminal />
              New query
            </CommandItem>
            <CommandItem onSelect={run(toggleHistory)}>
              <History />
              Show or hide the history
            </CommandItem>
            <CommandItem onSelect={run(showShortcuts)}>
              <Keyboard />
              Keyboard shortcuts
            </CommandItem>
            <CommandItem onSelect={run(() => void useUpdates.getState().check())}>
              <CircleArrowUp />
              Check for updates
            </CommandItem>
            <CommandItem onSelect={run(() => useTheme.getState().toggle())}>
              <SunMoon />
              Switch theme
            </CommandItem>
          </CommandGroup>
        </CommandList>
      </Command>
    </CommandDialog>
  );
}
