import { useVirtualizer } from "@tanstack/react-virtual";
import { use, useEffect, useLayoutEffect, useRef, useState } from "react";

import { Composer } from "#components/chat/composer";
import { MessageView } from "#components/chat/message";
import { useAnalysis } from "#components/chat/mode";
import { ConversationTokens } from "#components/chat/tokens";
import { Spinner } from "#components/spinner";
import { BesideContext } from "#lib/beside";
import { Button } from "@dbee/ui/components/button";

import { useChat, type Thread } from "../../stores/chat";
import { useConnections } from "../../stores/connections";
import { useMessages } from "../../stores/locale";

// How close to the end still counts as reading it, so the answer is followed.
const NEAR = 48;
const PADDING = 24;
// With room for the button that reads older messages.
const PADDING_OLDER = 64;

/** A conversation and where to go on with it. */
export function ConversationView({ thread }: { thread: Thread }) {
  const loadOlder = useChat((state) => state.loadOlder);
  const setPlace = useChat((state) => state.setPlace);
  const kind = useConnections(
    (state) => state.connections.find(({ id }) => id === thread.connection)?.params.kind,
  );
  const analysis = useAnalysis(thread.connection);
  const beside = use(BesideContext);
  const scroller = useRef<HTMLDivElement>(null);
  const t = useMessages();
  const c = t.chat;
  const { key, messages, more, loading, running, error } = thread;
  const dialect = kind === "mysql" || kind === "sqlite" ? kind : "postgres";
  const last = messages.at(-1)?.key;
  // Where it was left, and the last message then.
  const [left] = useState(() =>
    thread.place?.beside === beside ? { ...thread.place, last } : null,
  );

  // The React Compiler is not used, so nothing memoizes what it returns.
  // oxlint-disable-next-line react/incompatible-library
  const virtualizer = useVirtualizer({
    count: messages.length,
    getScrollElement: () => scroller.current,
    getItemKey: (index) => messages[index]?.key ?? index,
    estimateSize: () => 160,
    gap: 24,
    paddingStart: more || loading ? PADDING_OLDER : PADDING,
    paddingEnd: PADDING,
    overscan: 3,
    // Follows an answer as it grows, and stays in place when older ones come.
    anchorTo: "end",
    scrollEndThreshold: NEAR,
    initialOffset: left?.offset ?? 0,
    initialMeasurementsCache: left?.sizes ?? [],
  });

  // A layout effect, since its cleanup can still read the scroll.
  useLayoutEffect(() => {
    const element = scroller.current;
    if (!element) return;
    return () => {
      const { scrollTop, scrollHeight, clientHeight } = element;
      const atEnd = scrollHeight - scrollTop - clientHeight <= NEAR;
      setPlace(
        key,
        atEnd ? null : { offset: scrollTop, sizes: virtualizer.takeSnapshot(), beside },
      );
    };
  }, [key, setPlace, virtualizer, beside]);

  // What was just asked or opened is always shown, unless it was left elsewhere.
  useEffect(() => {
    if (last !== undefined && last !== left?.last) virtualizer.scrollToEnd();
  }, [last, left, virtualizer]);

  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <div
        ref={scroller}
        // Focusable, so the keyboard can scroll it.
        // oxlint-disable-next-line jsx-a11y/no-noninteractive-tabindex
        tabIndex={0}
        role="log"
        aria-label={c.conversation}
        aria-busy={running !== null}
        className="relative flex min-h-0 flex-1 flex-col overflow-y-auto outline-none focus-visible:ring-2 focus-visible:ring-ring/50 focus-visible:ring-inset"
      >
        {messages.length === 0 && !thread.conversation && (
          <div className="m-auto flex max-w-md flex-col items-center gap-2 p-6 text-center">
            <h2 className="font-heading text-lg font-medium">{c.welcome}</h2>
            <p className="text-sm text-balance text-muted-foreground">
              {t.ai.sent} {analysis ? c.analysis.sent : c.analysis.notSent}
            </p>
          </div>
        )}
        {(loading || more) && (
          <div className="absolute inset-x-0 top-4 z-10 flex justify-center">
            {loading ? (
              <Spinner />
            ) : (
              <Button
                variant="outline"
                size="xs"
                disabled={running !== null}
                onClick={() => void loadOlder(key)}
              >
                {c.older}
              </Button>
            )}
          </div>
        )}
        {messages.length > 0 && (
          <div className="relative shrink-0" style={{ height: virtualizer.getTotalSize() }}>
            {virtualizer.getVirtualItems().map(({ index, start }) => {
              const message = messages[index];
              if (!message) return null;
              const isLast = message.key === last;
              return (
                <div
                  key={message.key}
                  ref={virtualizer.measureElement}
                  data-index={index}
                  className="absolute inset-x-0 top-0 mx-auto flex w-full max-w-3xl flex-col px-4"
                  style={{ transform: `translateY(${start}px)` }}
                >
                  <MessageView
                    thread={key}
                    message={message}
                    writing={isLast && running !== null}
                    last={isLast}
                    dialect={dialect}
                  />
                </div>
              );
            })}
          </div>
        )}
      </div>
      <div className="mx-auto flex w-full max-w-3xl shrink-0 flex-col gap-2 px-4 pb-4">
        {error && (
          <p role="alert" className="text-sm text-destructive select-text">
            {error}
          </p>
        )}
        <Composer thread={thread} />
        {thread.conversation && <ConversationTokens usage={thread.conversation.usage} />}
        <p className="text-center text-xs text-muted-foreground">{c.mistakes}</p>
      </div>
    </div>
  );
}
