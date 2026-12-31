import { RotateCcw } from "lucide-react";
import { memo } from "react";

import { ChangeCard } from "#components/chat/change";
import { CopyButton } from "#components/chat/copy";
import { Markdown } from "#components/chat/markdown";
import { Query } from "#components/chat/query";
import { AnswerTokens } from "#components/chat/tokens";
import { Spinner } from "#components/spinner";
import { Button } from "@dbee/ui/components/button";

import type { Dialect } from "../../ipc";
import { useChat, type Answer, type ChatMessage } from "../../stores/chat";
import { useMessages } from "../../stores/locale";

// As Markdown, with its statements where they were.
const plain = ({ parts }: Answer) =>
  parts
    .map((part) => {
      if (part.type === "text") return part.text.trim();
      const sql = part.type === "query" ? part.sql : part.change.proposal.sql;
      return `\`\`\`sql\n${sql}\n\`\`\``;
    })
    .join("\n\n");

function AnswerView({
  thread,
  answer,
  writing,
  last,
  dialect,
}: {
  thread: string;
  answer: Answer;
  writing: boolean;
  last: boolean;
  dialect: Dialect;
}) {
  const retry = useChat((state) => state.retry);
  const c = useMessages().chat;
  const { key, parts, saved, end, error, usage, activity } = answer;
  const note = writing || end === "finished" ? null : (error ?? c.ends[end ?? "interrupted"]);

  return (
    <article aria-label={c.answer} className="flex min-w-0 flex-col gap-3">
      {parts.map((part, index) =>
        part.type === "text" ? (
          // Parts are only added at the end.
          <Markdown
            // oxlint-disable-next-line react/no-array-index-key
            key={index}
            text={part.text}
            dialect={dialect}
            thread={thread}
            block={`${key}:${index}`}
            writing={writing && index === parts.length - 1}
          />
        ) : part.type === "change" ? (
          <ChangeCard
            // oxlint-disable-next-line react/no-array-index-key
            key={index}
            thread={thread}
            message={key}
            index={index}
            part={part}
            saved={saved !== null}
            dialect={dialect}
          />
        ) : (
          <Query
            // oxlint-disable-next-line react/no-array-index-key
            key={index}
            thread={thread}
            message={key}
            index={index}
            part={part}
            saved={saved !== null}
            dialect={dialect}
          />
        ),
      )}
      {writing && activity && (
        <p className="flex items-center gap-2 text-sm text-muted-foreground">
          <Spinner className="size-3.5" />
          {activity === "schema"
            ? c.readingSchema
            : activity === "thinking"
              ? c.thinking
              : c.waiting(activity.wait)}
        </p>
      )}
      {note && (
        <p
          className={
            end === "failed"
              ? "text-sm text-destructive select-text"
              : "text-sm text-muted-foreground select-text"
          }
        >
          {note}
        </p>
      )}
      {!writing && (parts.length > 0 || last || usage) && (
        <footer className="-ml-1.5 flex items-center gap-0.5">
          {parts.length > 0 && <CopyButton text={plain(answer)} label={c.copyAnswer} />}
          {last && (
            <Button
              variant="ghost"
              size="icon-xs"
              className="text-muted-foreground"
              aria-label={c.retry}
              title={c.retry}
              onClick={() => void retry(thread)}
            >
              <RotateCcw />
            </Button>
          )}
          {usage && <AnswerTokens usage={usage} />}
        </footer>
      )}
    </article>
  );
}

/** A message of the user or an answer. */
export const MessageView = memo(function MessageView({
  thread,
  message,
  writing,
  last,
  dialect,
}: {
  thread: string;
  message: ChatMessage;
  /** Whether it is the answer being written. */
  writing: boolean;
  last: boolean;
  dialect: Dialect;
}) {
  if (message.role === "assistant") {
    return (
      <AnswerView
        thread={thread}
        answer={message}
        writing={writing}
        last={last}
        dialect={dialect}
      />
    );
  }
  return (
    <p className="max-w-[80%] self-end rounded-2xl bg-muted px-3.5 py-2 text-sm leading-relaxed break-words whitespace-pre-wrap select-text">
      {message.text}
    </p>
  );
});
