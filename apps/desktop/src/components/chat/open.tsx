import { SquareTerminal } from "lucide-react";
import { useState } from "react";

import { Spinner } from "#components/spinner";
import { Button } from "@dbee/ui/components/button";

import { useChat } from "../../stores/chat";
import { useMessages } from "../../stores/locale";

/** Opens an SQL block in the query editor of its database. */
export function OpenButton({
  thread,
  block,
  sql,
  disabled = false,
}: {
  thread: string;
  /** Identifies the block, to go back to the tab it opened. */
  block: string;
  sql: string;
  disabled?: boolean;
}) {
  const openSql = useChat((state) => state.openSql);
  const [opening, setOpening] = useState(false);
  const label = useMessages().chat.openSql;

  const open = async () => {
    // Not disabled meanwhile, which would lose the focus of the keyboard.
    if (opening) return;
    setOpening(true);
    await openSql({ thread, block }, sql);
    setOpening(false);
  };

  return (
    <Button
      variant="ghost"
      size="icon-xs"
      className="text-muted-foreground"
      aria-label={label}
      aria-busy={opening}
      title={label}
      disabled={disabled}
      onClick={() => void open()}
    >
      {opening ? <Spinner /> : <SquareTerminal />}
    </Button>
  );
}
