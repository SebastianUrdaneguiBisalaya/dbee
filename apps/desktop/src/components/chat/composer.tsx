import { ArrowUp, Check, ChevronDown, Paperclip, Square } from "lucide-react";
import { use, useEffect, useRef } from "react";

import { ModeSwitch } from "#components/chat/mode";
import { ModelMenu } from "#components/chat/model-menu";
import { DatabaseIcon } from "#components/connections/database-icon";
import { shownTab } from "#lib/actions";
import { BesideContext } from "#lib/beside";
import { colorClasses } from "#lib/colors";
import { attachableSql } from "#lib/editor";
import { Button } from "@dbee/ui/components/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuGroup,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuTrigger,
} from "@dbee/ui/components/dropdown-menu";
import {
  InputGroup,
  InputGroupAddon,
  InputGroupButton,
  InputGroupTextarea,
} from "@dbee/ui/components/input-group";
import { toast } from "@dbee/ui/components/sonner";
import { cn } from "@dbee/ui/lib/utils";

import type { Connection } from "../../ipc";
import { useAi } from "../../stores/ai";
import { useChat, type Thread } from "../../stores/chat";
import { useConnections } from "../../stores/connections";
import { useMessages } from "../../stores/locale";
import { useTabs } from "../../stores/tabs";

// The same as in Rust.
const MAX_TEXT = 100_000;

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

const engines = { postgres: "PostgreSQL", mysql: "MySQL", sqlite: "SQLite", redis: "Redis" };

/** What tells apart two connections with the same name. */
const place = ({ params }: Connection) =>
  params.kind === "sqlite"
    ? params.path
    : `${params.host}:${params.port}${params.kind === "redis" ? "" : `/${params.database}`}`;

/** The database of a conversation. Another one goes on in a new conversation. */
function DatabaseMenu({ thread }: { thread: Thread }) {
  const connections = useConnections((state) => state.connections);
  const setConnection = useChat((state) => state.setConnection);
  const t = useMessages();
  const c = t.chat;
  const chosen = connections.find(({ id }) => id === thread.connection);
  const started = thread.conversation !== null || thread.running !== null;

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
      <DropdownMenuContent side="top" align="start" className="w-auto max-w-80 min-w-56">
        <DropdownMenuGroup>
          <DropdownMenuLabel className="font-normal">
            {started ? c.otherDatabase : c.everySchema}
          </DropdownMenuLabel>
          {connections
            .filter(({ params }) => params.kind !== "redis")
            .map((connection) => (
              <DropdownMenuItem
                key={connection.id}
                aria-current={connection.id === thread.connection || undefined}
                onClick={() => setConnection(thread.key, connection.id)}
              >
                <span className="flex min-w-0 flex-1 flex-col">
                  <span className="flex min-w-0 items-center gap-1.5">
                    <Name connection={connection} />
                  </span>
                  <span className="truncate pl-5 text-xs text-muted-foreground">
                    {engines[connection.params.kind]} · {place(connection)}
                    {connection.readOnly && ` · ${t.common.readOnly}`}
                  </span>
                </span>
                {connection.id === thread.connection && <Check aria-hidden />}
              </DropdownMenuItem>
            ))}
        </DropdownMenuGroup>
      </DropdownMenuContent>
    </DropdownMenu>
  );
}

/** Adds the SQL of the active editor to the message, where the user sees what is sent. */
function AttachButton({ thread, onAttach }: { thread: Thread; onAttach: () => void }) {
  const setDraft = useChat((state) => state.setDraft);
  const empty = useTabs(() => (shownTab()?.editor.sql.trim() ?? "") === "");
  const c = useMessages().chat;

  const attach = () => {
    const sql = attachableSql();
    if (sql === "") return;
    const written = thread.draft.trimEnd();
    const draft = `${written}${written === "" ? "" : "\n\n"}\`\`\`sql\n${sql}\n\`\`\`\n`;
    if (draft.length > MAX_TEXT) {
      toast.error(c.sidebar.tooLong);
      return;
    }
    setDraft(thread.key, draft);
    onAttach();
  };

  return (
    <InputGroupButton
      size="icon-xs"
      aria-label={c.sidebar.attach}
      title={c.sidebar.attach}
      disabled={empty}
      // A disabled control would dim the whole group.
      focusableWhenDisabled
      onClick={attach}
    >
      <Paperclip />
    </InputGroupButton>
  );
}

/** Where the user writes, with the database and the model that will be used. */
export function Composer({ thread }: { thread: Thread }) {
  const setDraft = useChat((state) => state.setDraft);
  const send = useChat((state) => state.send);
  const stop = useChat((state) => state.stop);
  const choice = useAi((state) => state.choice);
  const input = useRef<HTMLTextAreaElement>(null);
  const beside = use(BesideContext);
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
          maxLength={MAX_TEXT}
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
          {beside ? (
            <AttachButton thread={thread} onAttach={() => input.current?.focus()} />
          ) : (
            <DatabaseMenu thread={thread} />
          )}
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
