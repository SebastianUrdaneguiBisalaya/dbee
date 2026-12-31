import { ChevronDown, Maximize2, SquarePen, X } from "lucide-react";
import { useEffect, useLayoutEffect, useRef, useState } from "react";

import { ChatContent } from "#components/chat/content";
import { ViewBoundary } from "#components/tabs/boundary";
import { BesideContext } from "#lib/beside";
import { focusEditor } from "#lib/editor";
import { errorMessage } from "#lib/errors";
import { keysOf } from "#lib/shortcuts";
import { Button } from "@dbee/ui/components/button";
import {
  Command,
  CommandEmpty,
  CommandInput,
  CommandItem,
  CommandList,
} from "@dbee/ui/components/command";
import { Popover, PopoverContent, PopoverTrigger } from "@dbee/ui/components/popover";

import { listConversations, type ConnectionId, type Conversation } from "../../ipc";
import { useAi } from "../../stores/ai";
import { besideThread, useChat } from "../../stores/chat";
import { useMessages } from "../../stores/locale";
import { closeAssistant } from "../../stores/panels";

// The rest are found by searching, or in the page.
const SHOWN = 50;

const when = new Intl.DateTimeFormat(undefined, { dateStyle: "short" });

/** The latest conversations about a connection. */
function Conversations({
  connection,
  current,
  onChoose,
}: {
  connection: ConnectionId;
  current: number | undefined;
  onChoose: (conversation: Conversation) => void;
}) {
  const [search, setSearch] = useState("");
  const [found, setFound] = useState<Conversation[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const c = useMessages().chat;

  useEffect(() => {
    // Only the last search is shown.
    let stale = false;
    const read = async () => {
      try {
        const list = await listConversations(connection, search, { offset: 0, limit: SHOWN });
        if (stale) return;
        setFound(list);
        setError(null);
      } catch (failure) {
        if (!stale) setError(errorMessage(failure));
      }
    };
    void read();
    return () => {
      stale = true;
    };
  }, [connection, search]);

  return (
    <Command label={c.history} shouldFilter={false}>
      <CommandInput value={search} onValueChange={setSearch} placeholder={c.searchLabel} />
      <CommandList className="max-h-72">
        {error ? (
          <p role="alert" className="p-3 text-sm text-destructive select-text">
            {error}
          </p>
        ) : (
          found && <CommandEmpty>{search.trim() === "" ? c.none : c.notFound}</CommandEmpty>
        )}
        {found?.map((conversation) => (
          <CommandItem
            key={conversation.id}
            value={String(conversation.id)}
            data-checked={conversation.id === current}
            onSelect={() => onChoose(conversation)}
          >
            <span className="min-w-0 flex-1 truncate">{conversation.title}</span>
            <span className="text-xs text-muted-foreground">
              {when.format(conversation.updatedAt)}
            </span>
          </CommandItem>
        ))}
        {found?.length === SHOWN && (
          <p className="px-2 py-1.5 text-xs text-muted-foreground">{c.sidebar.searchOlder}</p>
        )}
      </CommandList>
    </Command>
  );
}

/** The chat about the open connection, next to its tabs. */
export function ChatSidebar({ connection }: { connection: ConnectionId }) {
  const thread = useChat((state) => besideThread(state, connection));
  const startBeside = useChat((state) => state.startBeside);
  const openBeside = useChat((state) => state.openBeside);
  const showOnPage = useChat((state) => state.showOnPage);
  const [choosing, setChoosing] = useState(false);
  const aside = useRef<HTMLElement>(null);
  const t = useMessages();
  const c = t.chat;
  const missing = thread === undefined;

  useEffect(() => void useAi.getState().read(), []);
  // There is always one to write in, also after deleting the one shown.
  useEffect(() => {
    if (missing) startBeside(connection);
  }, [missing, startBeside, connection]);
  // The keyboard goes back to the SQL when it closes. A layout effect, since its
  // cleanup still finds the focus.
  useLayoutEffect(() => {
    const element = aside.current;
    return () => {
      if (element?.contains(document.activeElement)) focusEditor();
    };
  }, []);

  return (
    <aside ref={aside} aria-label={c.title} className="flex h-full min-w-0 flex-col">
      <div className="flex shrink-0 items-center gap-0.5 border-b p-1.5">
        <Popover open={choosing} onOpenChange={setChoosing}>
          <PopoverTrigger
            render={
              <Button
                variant="ghost"
                size="sm"
                title={c.history}
                className="mr-auto min-w-0 shrink justify-start"
              />
            }
          >
            <span className="truncate">{thread?.conversation?.title ?? c.create}</span>
            <ChevronDown data-icon="inline-end" />
          </PopoverTrigger>
          <PopoverContent align="start" className="w-72 p-0">
            <Conversations
              connection={connection}
              current={thread?.conversation?.id}
              onChoose={(conversation) => {
                setChoosing(false);
                openBeside(conversation);
              }}
            />
          </PopoverContent>
        </Popover>
        <Button
          variant="ghost"
          size="icon-sm"
          aria-label={c.create}
          title={c.create}
          onClick={() => startBeside(connection)}
        >
          <SquarePen />
        </Button>
        <Button
          variant="ghost"
          size="icon-sm"
          aria-label={c.sidebar.openPage}
          title={c.sidebar.openPage}
          disabled={missing}
          onClick={() => thread && showOnPage(thread.key)}
        >
          <Maximize2 />
        </Button>
        <Button
          variant="ghost"
          size="icon-sm"
          aria-label={c.sidebar.close}
          title={`${c.sidebar.close} (${keysOf("assistant")})`}
          onClick={closeAssistant}
        >
          <X />
        </Button>
      </div>
      <BesideContext value={true}>
        <ViewBoundary key={thread?.key}>
          <ChatContent thread={thread} />
        </ViewBoundary>
      </BesideContext>
    </aside>
  );
}
