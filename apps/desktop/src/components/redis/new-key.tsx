import { useState } from "react";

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
import { useMessages } from "../../stores/locale";
import { useRedis } from "../../stores/redis";

type Kind = NewValue["type"];

type RedisMessages = ReturnType<typeof useMessages>["redis"];
type Input = keyof RedisMessages["inputs"];

const kinds: { value: Kind; inputs: Input[] }[] = [
  { value: "string", inputs: ["value"] },
  { value: "hash", inputs: ["field", "value"] },
  { value: "list", inputs: ["element"] },
  { value: "set", inputs: ["member"] },
  { value: "sortedSet", inputs: ["member", "score"] },
  { value: "stream", inputs: ["fields"] },
];

const text = (value: string): Value => ({ type: "text", value });

// A string says why the inputs are not valid.
const build = (kind: Kind, first: string, second: string, t: RedisMessages): NewValue | string => {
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
      return score ? { type: kind, member: text(first), score } : t.invalidScore;
    }
    case "stream": {
      const fields = parseFields(first);
      return fields ? { type: kind, fields } : t.invalidFields;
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
  const t = useMessages();
  const r = t.redis;
  const inputs = kinds.find(({ value }) => value === kind)?.inputs ?? [];
  const items = kinds.map(({ value }) => ({ value, label: r.kinds[value] }));

  const submit = async () => {
    const [first = "", second = ""] = values;
    const value = build(kind, first, second, r);
    if (typeof value === "string") return setError(value);
    setBusy(true);
    const failure = await create(id, text(name), value);
    setBusy(false);
    if (failure) setError(failure);
    else close();
  };

  return (
    <Dialog open disablePointerDismissal onOpenChange={(open) => !open && !busy && close()}>
      <DialogContent closeLabel={t.common.close} className="flex max-h-[80vh] flex-col sm:max-w-lg">
        <DialogHeader>
          <DialogTitle>{r.keys.newKey}</DialogTitle>
        </DialogHeader>
        <DialogBody className="flex flex-col gap-3">
          <Label className="flex flex-col items-stretch gap-1">
            {r.name}
            <Textarea
              className="max-h-24 font-mono"
              value={name}
              onChange={(event) => setName(event.target.value)}
            />
          </Label>
          <Select
            items={items}
            value={kind}
            onValueChange={(next) => {
              if (next === null) return;
              setKind(next);
              setValues(["", ""]);
              setError(null);
            }}
          >
            <SelectTrigger aria-label={r.type} className="w-full">
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              {items.map(({ value, label }) => (
                <SelectItem key={value} value={value}>
                  {label}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
          {inputs.map((input, index) => (
            <Label key={input} className="flex flex-col items-stretch gap-1">
              {r.inputs[input]}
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
            {t.common.cancel}
          </Button>
          <Button disabled={busy || name === ""} onClick={() => void submit()}>
            {r.create}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
