import { useEffect } from "react";

import { ConversationView } from "#components/chat/conversation";
import { ConversationList } from "#components/chat/list";
import { ViewBoundary } from "#components/tabs/boundary";
import { Button } from "@dbee/ui/components/button";
import {
  Empty,
  EmptyContent,
  EmptyDescription,
  EmptyHeader,
  EmptyTitle,
} from "@dbee/ui/components/empty";

import { useAi } from "../../stores/ai";
import { currentThread, useChat } from "../../stores/chat";
import { useConnections } from "../../stores/connections";
import { useMessages } from "../../stores/locale";

// The database in use, or the only one there is.
const create = () => {
  const { connections, selected } = useConnections.getState();
  const usable = connections.filter(({ params }) => params.kind !== "redis");
  const chosen =
    usable.find(({ id }) => id === selected) ?? (usable.length === 1 ? usable[0] : undefined);
  useChat.getState().start(chosen?.id ?? null);
};

function Content() {
  const thread = useChat(currentThread);
  const configured = useAi((state) => state.configured);
  const failure = useAi((state) => state.error);
  const usable = useConnections((state) =>
    state.connections.some(({ params }) => params.kind !== "redis"),
  );
  const t = useMessages();
  const c = t.chat;

  // Saved conversations can be read without a provider.
  const reading = thread?.conversation !== null && thread !== undefined;
  if (configured === null && !reading) {
    return failure ? (
      <Empty>
        <EmptyHeader>
          <EmptyDescription className="select-text">{failure}</EmptyDescription>
        </EmptyHeader>
        <EmptyContent>
          <Button onClick={() => void useAi.getState().read()}>{t.common.retry}</Button>
        </EmptyContent>
      </Empty>
    ) : null;
  }
  if (configured?.length === 0 && !reading) {
    return (
      <Empty>
        <EmptyHeader>
          <EmptyTitle>{c.noProvider}</EmptyTitle>
          <EmptyDescription>{c.noProviderHint}</EmptyDescription>
        </EmptyHeader>
        <EmptyContent>
          <Button onClick={() => void useAi.getState().show()}>{c.configure}</Button>
        </EmptyContent>
      </Empty>
    );
  }
  if (!usable) {
    return (
      <Empty>
        <EmptyHeader>
          <EmptyTitle>{c.noDatabase}</EmptyTitle>
          <EmptyDescription>{c.noDatabaseHint}</EmptyDescription>
        </EmptyHeader>
        <EmptyContent>
          <Button onClick={() => useConnections.setState({ editing: "new" })}>
            {t.common.newConnection}
          </Button>
        </EmptyContent>
      </Empty>
    );
  }
  return thread ? <ConversationView key={thread.key} thread={thread} /> : null;
}

/** The conversations with the AI models: their history and the one in use. */
export function ChatPage() {
  const current = useChat((state) => state.current);
  const c = useMessages().chat;

  useEffect(() => {
    void useAi.getState().read();
    void useChat.getState().refresh();
    const thread = currentThread(useChat.getState());
    // One still empty follows the database in use.
    if (thread && !thread.conversation && !thread.running && thread.draft === "") create();
  }, []);
  // There is always one to write in, also after deleting the one shown.
  useEffect(() => {
    if (current === null) create();
  }, [current]);

  return (
    <>
      <ConversationList create={create} />
      <main aria-label={c.title} className="flex min-w-0 flex-1 flex-col">
        <ViewBoundary key={current}>
          <Content />
        </ViewBoundary>
      </main>
    </>
  );
}
