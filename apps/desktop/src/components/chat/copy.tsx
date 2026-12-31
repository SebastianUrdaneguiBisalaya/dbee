import { Copy } from "lucide-react";

import { errorMessage } from "#lib/errors";
import { Button } from "@dbee/ui/components/button";
import { toast } from "@dbee/ui/components/sonner";

import { messages } from "../../stores/locale";

const copy = (text: string) =>
  navigator.clipboard.writeText(text).then(
    () => toast.success(messages().common.copied),
    (failure: unknown) => toast.error(errorMessage(failure)),
  );

export function CopyButton({ text, label }: { text: string; label: string }) {
  return (
    <Button
      variant="ghost"
      size="icon-xs"
      className="text-muted-foreground"
      aria-label={label}
      title={label}
      onClick={() => void copy(text)}
    >
      <Copy />
    </Button>
  );
}
