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
import { useMessages } from "../stores/locale";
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
  const t = useMessages().app.palette;

  return (
    <CommandDialog open onOpenChange={(open) => usePalette.setState({ open })}>
      <Command>
        <CommandInput placeholder={t.placeholder} />
        <CommandList>
          <CommandEmpty>{t.empty}</CommandEmpty>
          {connections.length > 0 && (
            <CommandGroup heading={t.connections}>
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
          <CommandGroup heading={t.actions}>
            <CommandItem onSelect={run(() => useConnections.setState({ editing: "new" }))}>
              <Plus />
              {t.newConnection}
            </CommandItem>
            <CommandItem onSelect={run(newQuery)}>
              <SquareTerminal />
              {t.newQuery}
            </CommandItem>
            <CommandItem onSelect={run(toggleHistory)}>
              <History />
              {t.history}
            </CommandItem>
            <CommandItem onSelect={run(showShortcuts)}>
              <Keyboard />
              {t.shortcuts}
            </CommandItem>
            <CommandItem onSelect={run(() => void useUpdates.getState().check())}>
              <CircleArrowUp />
              {t.updates}
            </CommandItem>
            <CommandItem onSelect={run(() => useTheme.getState().toggle())}>
              <SunMoon />
              {t.theme}
            </CommandItem>
          </CommandGroup>
        </CommandList>
      </Command>
    </CommandDialog>
  );
}
