import {
  Bookmark,
  CircleArrowUp,
  DatabaseZap,
  History,
  MessagesSquare,
  MessageSquareText,
  Keyboard,
  Network,
  Plus,
  Server,
  Sparkles,
  SquareTerminal,
  SunMoon,
} from "lucide-react";
import { useEffect, useState } from "react";

import { DatabaseIcon, databaseNames } from "#components/connections/database-icon";
import { newQuery, openDiagram, sqlConnection, switchAssistant } from "#lib/actions";
import {
  Command,
  CommandDialog,
  CommandEmpty,
  CommandGroup,
  CommandInput,
  CommandItem,
  CommandList,
} from "@dbee/ui/components/command";

import { useAi } from "../stores/ai";
import { useConnections } from "../stores/connections";
import { useDocker, useLocalDatabases } from "../stores/docker";
import { useMessages } from "../stores/locale";
import { usePalette } from "../stores/palette";
import { showShortcuts, toggleHistory, usePanels } from "../stores/panels";
import { useSaved } from "../stores/saved";
import { useTabs } from "../stores/tabs";
import { useTheme } from "../stores/theme";
import { useUpdates } from "../stores/updates";

const run = (action: () => void) => () => {
  usePalette.setState({ open: false });
  action();
};

/** Search of connections, the saved queries of the connection in use, and actions. */
export function CommandPalette() {
  const connections = useConnections((state) => state.connections);
  // Read once when the palette opens; it is mounted only while open.
  const [connection] = useState(sqlConnection);
  const list = useSaved((state) => (connection ? state.lists[connection] : undefined));
  const saved = list?.status === "ready" ? list.data : [];
  const t = useMessages().app.palette;

  useEffect(() => {
    if (connection) void useSaved.getState().load(connection);
  }, [connection]);

  return (
    <CommandDialog
      open
      onOpenChange={(open) => usePalette.setState({ open })}
      title={t.title}
      description={t.description}
    >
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
          {connection && saved.length > 0 && (
            <CommandGroup heading={t.saved}>
              {saved.map(({ id, name, statement }) => (
                <CommandItem
                  key={id}
                  // Searched by name first, then by what it runs.
                  value={`${name} ${statement.slice(0, 200)} ${id}`}
                  onSelect={run(
                    () => void useTabs.getState().newQuery(connection, statement, name),
                  )}
                >
                  <Bookmark />
                  <span className="truncate">{name}</span>
                </CommandItem>
              ))}
            </CommandGroup>
          )}
          <CommandGroup heading={t.actions}>
            <CommandItem onSelect={run(() => useConnections.setState({ editing: "new" }))}>
              <Plus />
              {t.newConnection}
            </CommandItem>
            <CommandItem onSelect={run(() => void useDocker.getState().show())}>
              <DatabaseZap />
              {t.newDatabase}
            </CommandItem>
            <CommandItem onSelect={run(() => void useLocalDatabases.getState().show())}>
              <Server />
              {t.localDatabases}
            </CommandItem>
            <CommandItem onSelect={run(newQuery)}>
              <SquareTerminal />
              {t.newQuery}
            </CommandItem>
            {connection && (
              <CommandItem onSelect={run(openDiagram)}>
                <Network />
                {t.diagram}
              </CommandItem>
            )}
            <CommandItem onSelect={run(toggleHistory)}>
              <History />
              {t.history}
            </CommandItem>
            <CommandItem onSelect={run(() => usePanels.setState({ chat: true }))}>
              <MessagesSquare />
              {t.chat}
            </CommandItem>
            {connection && (
              <CommandItem onSelect={run(switchAssistant)}>
                <MessageSquareText />
                {t.assistant}
              </CommandItem>
            )}
            <CommandItem onSelect={run(showShortcuts)}>
              <Keyboard />
              {t.shortcuts}
            </CommandItem>
            <CommandItem onSelect={run(() => void useUpdates.getState().check())}>
              <CircleArrowUp />
              {t.updates}
            </CommandItem>
            <CommandItem onSelect={run(() => void useAi.getState().show())}>
              <Sparkles />
              {t.ai}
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
