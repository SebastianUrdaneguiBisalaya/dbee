import { ConversationView } from "#components/chat/conversation";
import { Button } from "@dbee/ui/components/button";
import {
  Empty,
  EmptyContent,
  EmptyDescription,
  EmptyHeader,
  EmptyTitle,
} from "@dbee/ui/components/empty";

import { useAi } from "../../stores/ai";
import type { Thread } from "../../stores/chat";
import { useConnections } from "../../stores/connections";
import { useMessages } from "../../stores/locale";

/** A conversation, or what is missing to have one. */
export function ChatContent({ thread }: { thread: Thread | undefined }) {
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
