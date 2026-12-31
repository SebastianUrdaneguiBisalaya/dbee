import { TextCursorInput } from "lucide-react";
import { use } from "react";

import { BesideContext } from "#lib/beside";
import { insertSql } from "#lib/editor";
import { Button } from "@dbee/ui/components/button";

import { useChat } from "../../stores/chat";
import { useMessages } from "../../stores/locale";

/** Adds an SQL block to the active editor. Only offered next to the tabs. */
export function InsertButton({
  thread,
  block,
  sql,
  disabled = false,
}: {
  thread: string;
  block: string;
  sql: string;
  disabled?: boolean;
}) {
  const beside = use(BesideContext);
  const label = useMessages().chat.sidebar.insert;
  if (!beside) return null;

  return (
    <Button
      variant="ghost"
      size="icon-xs"
      className="text-muted-foreground"
      aria-label={label}
      title={label}
      disabled={disabled}
      onClick={() => {
        // Without an editor to add it to, it gets one.
        if (!insertSql(sql)) void useChat.getState().openSql({ thread, block }, sql);
      }}
    >
      <TextCursorInput />
    </Button>
  );
}
