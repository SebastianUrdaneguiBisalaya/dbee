import { useState } from "react";

import { Button } from "@dbee/ui/components/button";
import {
  Dialog,
  DialogBody,
  DialogContent,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@dbee/ui/components/dialog";
import { Label } from "@dbee/ui/components/label";
import { Textarea } from "@dbee/ui/components/textarea";

export const FIELDS = "Fields, one per line as name=value";
export const INVALID_FIELDS = "Write at least one line as name=value.";

export type Prompt = {
  title: string;
  /** What will happen, for an action that asks for nothing. */
  warning?: string;
  fields: { label: string; initial: string }[];
  confirm: string;
  destructive?: boolean;
  /** Returns why it could not be done, or null. */
  submit: (values: string[]) => Promise<string | null>;
};

/** Asks for the values of an edit, or confirms it, and stays open if it fails. */
export function PromptDialog({ prompt, close }: { prompt: Prompt; close: () => void }) {
  const [values, setValues] = useState(() => prompt.fields.map(({ initial }) => initial));
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const submit = async () => {
    setBusy(true);
    const failure = await prompt.submit(values);
    setBusy(false);
    if (failure) setError(failure);
    else close();
  };

  return (
    <Dialog open disablePointerDismissal onOpenChange={(open) => !open && !busy && close()}>
      <DialogContent className="flex max-h-[80vh] flex-col sm:max-w-lg">
        <DialogHeader>
          <DialogTitle>{prompt.title}</DialogTitle>
        </DialogHeader>
        <DialogBody className="flex flex-col gap-3">
          {prompt.warning && <p className="break-all select-text">{prompt.warning}</p>}
          {prompt.fields.map(({ label }, index) => (
            <Label key={label} className="flex flex-col items-stretch gap-1">
              {label}
              <Textarea
                className="max-h-60 font-mono"
                value={values[index]}
                onChange={(event) =>
                  setValues(values.map((old, at) => (at === index ? event.target.value : old)))
                }
              />
            </Label>
          ))}
          {error && <p className="text-destructive select-text">{error}</p>}
        </DialogBody>
        <DialogFooter>
          <Button variant="outline" disabled={busy} onClick={close}>
            Cancel
          </Button>
          <Button
            variant={prompt.destructive ? "destructive" : "default"}
            disabled={busy}
            onClick={() => void submit()}
          >
            {prompt.confirm}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
