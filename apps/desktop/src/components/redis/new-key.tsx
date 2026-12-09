import { useState } from "react";

import { FIELDS, INVALID_FIELDS } from "#components/redis/dialog";
import { parseFields, parseScore } from "#lib/redis";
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
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@dbee/ui/components/select";
import { Textarea } from "@dbee/ui/components/textarea";

import type { ConnectionId, NewValue, Value } from "../../ipc";
import { useRedis } from "../../stores/redis";

type Kind = NewValue["type"];

const kinds: { value: Kind; label: string; inputs: string[] }[] = [
  { value: "string", label: "String", inputs: ["Value"] },
  { value: "hash", label: "Hash", inputs: ["Field", "Value"] },
  { value: "list", label: "List", inputs: ["Element"] },
  { value: "set", label: "Set", inputs: ["Member"] },
  { value: "sortedSet", label: "Sorted set", inputs: ["Member", "Score"] },
  { value: "stream", label: "Stream", inputs: [FIELDS] },
];

const text = (value: string): Value => ({ type: "text", value });

// A string says why the inputs are not valid.
const build = (kind: Kind, first: string, second: string): NewValue | string => {
  switch (kind) {
    case "string":
    case "list":
      return { type: kind, value: text(first) };
    case "hash":
      return { type: kind, field: text(first), value: text(second) };
    case "set":
      return { type: kind, member: text(first) };
    case "sortedSet": {
      const score = parseScore(second);
      return score ? { type: kind, member: text(first), score } : "The score is a number.";
    }
    case "stream": {
      const fields = parseFields(first);
      return fields ? { type: kind, fields } : INVALID_FIELDS;
    }
  }
};

/** Asks for a new key and its first content, and stays open if it fails. */
export function NewKeyDialog({ id, close }: { id: ConnectionId; close: () => void }) {
  const create = useRedis((state) => state.create);
  const [name, setName] = useState("");
  const [kind, setKind] = useState<Kind>("string");
  const [values, setValues] = useState(["", ""]);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const inputs = kinds.find(({ value }) => value === kind)?.inputs ?? [];

  const submit = async () => {
    const [first = "", second = ""] = values;
    const value = build(kind, first, second);
    if (typeof value === "string") return setError(value);
    setBusy(true);
    const failure = await create(id, text(name), value);
    setBusy(false);
    if (failure) setError(failure);
    else close();
  };

  return (
    <Dialog open disablePointerDismissal onOpenChange={(open) => !open && !busy && close()}>
      <DialogContent className="flex max-h-[80vh] flex-col sm:max-w-lg">
        <DialogHeader>
          <DialogTitle>New key</DialogTitle>
        </DialogHeader>
        <DialogBody className="flex flex-col gap-3">
          <Label className="flex flex-col items-stretch gap-1">
            Name
            <Textarea
              className="max-h-24 font-mono"
              value={name}
              onChange={(event) => setName(event.target.value)}
            />
          </Label>
          <Select
            items={kinds}
            value={kind}
            onValueChange={(next) => {
              if (next === null) return;
              setKind(next);
              setValues(["", ""]);
              setError(null);
            }}
          >
            <SelectTrigger aria-label="Type" className="w-full">
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              {kinds.map(({ value, label }) => (
                <SelectItem key={value} value={value}>
                  {label}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
          {inputs.map((label, index) => (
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
          <Button disabled={busy || name === ""} onClick={() => void submit()}>
            Create
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
