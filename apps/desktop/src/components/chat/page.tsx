import { useEffect } from "react";

import { ChatContent } from "#components/chat/content";
import { ConversationList } from "#components/chat/list";
import { ViewBoundary } from "#components/tabs/boundary";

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

/** The conversations with the AI models: their history and the one in use. */
export function ChatPage() {
  const current = useChat((state) => state.current);
  const thread = useChat(currentThread);
  const c = useMessages().chat;

  useEffect(() => {
    void useAi.getState().read();
    void useChat.getState().refresh();
    const left = currentThread(useChat.getState());
    // One still empty follows the database in use.
    if (left && !left.conversation && !left.running && left.draft === "") create();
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
          <ChatContent thread={thread} />
        </ViewBoundary>
      </main>
    </>
  );
}
