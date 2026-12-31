import { ArrowUp, ChevronDown, Square } from "lucide-react";
import { useEffect, useRef } from "react";

import { ModeSwitch } from "#components/chat/mode";
import { ModelMenu } from "#components/chat/model-menu";
import { DatabaseIcon } from "#components/connections/database-icon";
import { colorClasses } from "#lib/colors";
import { Button } from "@dbee/ui/components/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@dbee/ui/components/dropdown-menu";
import {
  InputGroup,
  InputGroupAddon,
  InputGroupButton,
  InputGroupTextarea,
} from "@dbee/ui/components/input-group";
import { cn } from "@dbee/ui/lib/utils";

import type { Connection } from "../../ipc";
import { useAi } from "../../stores/ai";
import { useChat, type Thread } from "../../stores/chat";
import { useConnections } from "../../stores/connections";
import { useMessages } from "../../stores/locale";

function Name({ connection }: { connection: Connection }) {
  const { name, color, params } = connection;
  return (
    <>
      <DatabaseIcon kind={params.kind} className="size-3.5 shrink-0" />
      <span className="truncate">{name}</span>
      {color && (
        <span aria-hidden className={cn("size-2 shrink-0 rounded-full", colorClasses[color])} />
      )}
    </>
  );
}

/** The database of a conversation, which can only change before its first message. */
function DatabaseMenu({ thread }: { thread: Thread }) {
  const connections = useConnections((state) => state.connections);
  const setConnection = useChat((state) => state.setConnection);
  const c = useMessages().chat;
  const chosen = connections.find(({ id }) => id === thread.connection);

  if (chosen && (thread.conversation || thread.running)) {
    return (
      <span
        title={c.database(chosen.name)}
        className="flex min-w-0 items-center gap-1.5 px-1.5 text-sm font-normal"
      >
        <Name connection={chosen} />
      </span>
    );
  }
  return (
    <DropdownMenu>
      <DropdownMenuTrigger
        render={
          <InputGroupButton
            className="min-w-0 shrink font-normal"
            aria-label={chosen ? c.database(chosen.name) : c.chooseDatabase}
          />
        }
      >
        {chosen ? <Name connection={chosen} /> : c.chooseDatabase}
        <ChevronDown />
      </DropdownMenuTrigger>
      <DropdownMenuContent side="top" align="start" className="w-auto max-w-72 min-w-48">
        {connections
          .filter(({ params }) => params.kind !== "redis")
          .map((connection) => (
            <DropdownMenuItem
              key={connection.id}
              onClick={() => setConnection(thread.key, connection.id)}
            >
              <Name connection={connection} />
            </DropdownMenuItem>
          ))}
      </DropdownMenuContent>
    </DropdownMenu>
  );
}

/** Where the user writes, with the database and the model that will be used. */
export function Composer({ thread }: { thread: Thread }) {
  const setDraft = useChat((state) => state.setDraft);
  const send = useChat((state) => state.send);
  const stop = useChat((state) => state.stop);
  const choice = useAi((state) => state.choice);
  const input = useRef<HTMLTextAreaElement>(null);
  const c = useMessages().chat;
  const { key, draft, running, loading, connection } = thread;
  const ready = draft.trim() !== "" && connection !== null && choice !== null && !loading;

  // Each conversation has its own, which is there to go on with it.
  useEffect(() => input.current?.focus(), []);

  const submit = () => {
    if (ready && !running) void send(key);
  };

  return (
    <form
      onSubmit={(event) => {
        event.preventDefault();
        submit();
      }}
    >
      <InputGroup className="rounded-2xl bg-background shadow-xs">
        <InputGroupTextarea
          ref={input}
          aria-label={c.message}
          placeholder={c.placeholder}
          className="max-h-48 min-h-12 overflow-y-auto px-3.5 pt-3"
          value={draft}
          maxLength={100_000}
          onChange={(event) => setDraft(key, event.target.value)}
          onKeyDown={(event) => {
            // Enter also accepts what an input method suggests.
            if (event.key !== "Enter" || event.shiftKey || event.nativeEvent.isComposing) return;
            event.preventDefault();
            submit();
          }}
        />
        <InputGroupAddon
          align="block-end"
          className="gap-1 px-2 pb-2"
          onClick={(event) => {
            if (event.target === event.currentTarget) input.current?.focus();
          }}
        >
          <DatabaseMenu thread={thread} />
          <ModelMenu />
          <ModeSwitch connection={connection} />
          {running ? (
            <Button
              key="stop"
              type="button"
              size="icon"
              className="ml-auto rounded-full"
              aria-label={c.stop}
              title={c.stop}
              onClick={() => stop(key)}
            >
              <Square className="size-3 fill-current" />
            </Button>
          ) : (
            <Button
              key="send"
              type="submit"
              size="icon"
              className="ml-auto rounded-full"
              aria-label={c.send}
              title={c.send}
              disabled={!ready}
              // A disabled control would dim the whole group.
              focusableWhenDisabled
            >
              <ArrowUp />
            </Button>
          )}
        </InputGroupAddon>
      </InputGroup>
    </form>
  );
}
