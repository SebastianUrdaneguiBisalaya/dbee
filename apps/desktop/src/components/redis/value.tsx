import { useVirtualizer } from "@tanstack/react-virtual";
import { Pencil, Plus, RefreshCw, Trash2 } from "lucide-react";
import { useRef, useState } from "react";

import { PromptDialog, type Prompt } from "#components/redis/dialog";
import { joinPieces, parseFields, parseScore, parseValue, showValue } from "#lib/redis";
import { Button } from "@dbee/ui/components/button";
import { Spinner } from "@dbee/ui/components/spinner";

import {
  cancelOperation,
  type ConnectionId,
  type Content,
  type Value,
  type ValueEdit,
} from "../../ipc";
import { useMessages } from "../../stores/locale";
import { useRedis, type Browser, type Loaded } from "../../stores/redis";

const ROW_HEIGHT = 28;
// Longer values are cut in the list, so a huge one cannot freeze it.
const MAX_TEXT = 1000;

type Messages = ReturnType<typeof useMessages>;

type Row = {
  id: string;
  /** Field, position or member. */
  name: string;
  /** Value or score, if the type has one. */
  value?: string;
  change?: Prompt;
  remove: Prompt;
};

type Send = (edit: ValueEdit | null) => Promise<string | null>;

const binary = (value: Value) => value.type === "bytes";

// One field holding a value, turned into an edit.
const one = (
  t: Messages,
  title: string,
  original: Value,
  send: Send,
  toEdit: (value: Value) => ValueEdit,
): Prompt => ({
  title,
  fields: [{ label: t.redis.inputs.value, initial: showValue(original) }],
  confirm: t.common.save,
  submit: async ([text = ""]) => {
    const value = parseValue(text, binary(original));
    return value ? send(toEdit(value)) : t.redis.invalidBinary;
  },
});

const removal = (t: Messages, name: string, edit: ValueEdit, send: Send): Prompt => ({
  title: t.redis.value.removeTitle,
  warning: name.slice(0, MAX_TEXT),
  fields: [],
  confirm: t.redis.value.remove,
  destructive: true,
  submit: () => send(edit),
});

// Pages of hashes and sets can repeat elements, and the last one wins.
const rowsOf = (t: Messages, pages: Content[], send: Send): Row[] => {
  const rows = new Map<string, Row>();
  let position = 0;
  for (const page of pages) {
    if (page.type === "hash") {
      for (const { field, value } of page.entries) {
        const id = JSON.stringify(field);
        const name = showValue(field);
        rows.set(id, {
          id,
          name,
          value: showValue(value),
          change: one(t, t.redis.value.editField(name.slice(0, 80)), value, send, (next) => ({
            type: "setField",
            field,
            expected: value,
            value: next,
          })),
          remove: removal(t, name, { type: "removeField", field, expected: value }, send),
        });
      }
    } else if (page.type === "list") {
      for (const item of page.items) {
        const index = position++;
        rows.set(String(index), {
          id: String(index),
          name: String(index),
          value: showValue(item),
          change: one(t, t.redis.value.editElement(index), item, send, (next) => ({
            type: "setItem",
            index,
            expected: item,
            value: next,
          })),
          remove: removal(t, showValue(item), { type: "removeItem", index, expected: item }, send),
        });
      }
    } else if (page.type === "set") {
      for (const member of page.members) {
        const id = JSON.stringify(member);
        const name = showValue(member);
        rows.set(id, {
          id,
          name,
          remove: removal(t, name, { type: "removeMember", member }, send),
        });
      }
    } else if (page.type === "sortedSet") {
      for (const { member, score: current } of page.members) {
        const id = JSON.stringify(member);
        const name = showValue(member);
        rows.set(id, {
          id,
          name,
          value: showValue(current),
          change: {
            title: t.redis.value.editScore,
            warning: name.slice(0, MAX_TEXT),
            fields: [{ label: t.redis.inputs.score, initial: showValue(current) }],
            confirm: t.common.save,
            submit: async ([text = ""]) => {
              const next = parseScore(text);
              if (!next) return t.redis.invalidScore;
              return send({ type: "setScore", member, expected: current, score: next });
            },
          },
          remove: removal(t, name, { type: "removeScored", member }, send),
        });
      }
    } else if (page.type === "stream") {
      for (const { id, fields } of page.entries) {
        const shown = fields
          .map(({ field, value }) => `${showValue(field)}=${showValue(value)}`)
          .join("  ");
        rows.set(id, {
          id,
          name: id,
          value: shown,
          remove: removal(t, `${id}  ${shown}`, { type: "removeEntry", id }, send),
        });
      }
    }
  }
  return [...rows.values()];
};

const asText = (value = ""): Value => ({ type: "text", value });

// New elements of a collection.
const additions = (
  t: Messages,
  type: Content["type"],
  send: Send,
): { label: string; prompt: Prompt }[] => {
  const { inputs, value: v } = t.redis;
  const add = (
    label: string,
    fields: string[],
    toEdit: (values: string[]) => ValueEdit | null,
    invalid = t.redis.invalidScore,
  ) => ({
    label,
    prompt: {
      title: label,
      fields: fields.map((field) => ({ label: field, initial: "" })),
      confirm: v.add,
      submit: async (values: string[]) => {
        const edit = toEdit(values);
        return edit ? send(edit) : invalid;
      },
    },
  });
  switch (type) {
    case "hash":
      return [
        add(v.addField, [inputs.field, inputs.value], ([field, value]) => ({
          type: "setField",
          field: asText(field),
          expected: null,
          value: asText(value),
        })),
      ];
    case "list":
      return [true, false].map((front) =>
        add(front ? v.addFirst : v.addLast, [inputs.value], ([value]) => ({
          type: "pushItem",
          value: asText(value),
          front,
        })),
      );
    case "set":
      return [
        add(v.addMember, [inputs.member], ([member]) => ({
          type: "addMember",
          member: asText(member),
        })),
      ];
    case "sortedSet":
      return [
        add(v.addMember, [inputs.member, inputs.score], ([member, number = ""]) => {
          const next = parseScore(number);
          return next && { type: "setScore", member: asText(member), expected: null, score: next };
        }),
      ];
    case "stream":
      return [
        add(
          v.addEntry,
          [inputs.fields],
          ([text = ""]) => {
            const fields = parseFields(text);
            return fields && { type: "addEntry", fields };
          },
          t.redis.invalidFields,
        ),
      ];
    case "string":
      return [];
  }
};

function Rows({ rows, ask }: { rows: Row[]; ask?: ((prompt: Prompt) => void) | undefined }) {
  const scroller = useRef<HTMLDivElement>(null);
  const t = useMessages();
  // The React Compiler is not used, so nothing memoizes what it returns.
  // oxlint-disable-next-line react/incompatible-library
  const virtualizer = useVirtualizer({
    count: rows.length,
    getScrollElement: () => scroller.current,
    estimateSize: () => ROW_HEIGHT,
    overscan: 10,
  });

  return (
    <div ref={scroller} className="min-h-0 flex-1 overflow-auto font-mono text-xs select-text">
      <ul className="relative" style={{ height: virtualizer.getTotalSize() }}>
        {virtualizer.getVirtualItems().map(({ index, start }) => {
          const row = rows[index];
          if (!row) return null;
          const { change, remove } = row;
          return (
            <li
              key={row.id}
              className="absolute inset-x-0 top-0 flex items-center gap-3 border-b px-3 hover:bg-muted/50"
              style={{ height: ROW_HEIGHT, transform: `translateY(${start}px)` }}
            >
              <span className={row.value === undefined ? "flex-1 truncate" : "w-1/3 truncate"}>
                {row.name.slice(0, MAX_TEXT)}
              </span>
              {row.value !== undefined && (
                <span className="flex-1 truncate">{row.value.slice(0, MAX_TEXT)}</span>
              )}
              {ask && change && (
                <Button
                  variant="ghost"
                  size="icon-xs"
                  aria-label={t.common.edit}
                  title={t.common.edit}
                  onClick={() => ask(change)}
                >
                  <Pencil />
                </Button>
              )}
              {ask && (
                <Button
                  variant="ghost"
                  size="icon-xs"
                  aria-label={t.redis.value.remove}
                  title={t.redis.value.remove}
                  onClick={() => ask(remove)}
                >
                  <Trash2 />
                </Button>
              )}
            </li>
          );
        })}
      </ul>
    </div>
  );
}

function Text({ value, send, editable }: { value: Loaded; send: Send; editable: boolean }) {
  const whole = joinPieces(
    value.pages.flatMap((page) => (page.type === "string" ? [page.value] : [])),
  );
  const initial = showValue(whole);
  const [draft, setDraft] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const t = useMessages();
  // Saving part of a string would cut the rest of it.
  const canEdit = editable && value.cursor === null;

  const save = async () => {
    const next = parseValue(draft ?? initial, binary(whole));
    const failure = next
      ? await send({ type: "setString", expected: whole, value: next })
      : t.redis.invalidBinary;
    setError(failure);
    if (!failure) setDraft(null);
  };

  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <textarea
        aria-label={t.redis.inputs.value}
        readOnly={!canEdit}
        value={draft ?? initial}
        onChange={(event) => setDraft(event.target.value)}
        className="min-h-0 flex-1 resize-none bg-background p-3 font-mono text-xs outline-none select-text"
      />
      {error && <p className="px-3 text-sm text-destructive select-text">{error}</p>}
      {draft !== null && (
        <div className="flex justify-end gap-2 border-t p-2">
          <Button variant="ghost" size="sm" onClick={() => setDraft(null)}>
            {t.redis.value.discard}
          </Button>
          <Button size="sm" onClick={() => void save()}>
            {t.common.save}
          </Button>
        </div>
      )}
    </div>
  );
}

const showTtl = ({ ttl }: Loaded, t: Messages) =>
  ttl.type === "persistent"
    ? t.redis.value.noExpiry
    : t.redis.value.expiresIn(Math.ceil(ttl.milliseconds / 1000));

/** The value and expiration of the selected key. */
export function RedisValue({
  id,
  browser,
  editable,
}: {
  id: ConnectionId;
  browser: Browser;
  editable: boolean;
}) {
  const open = useRedis((state) => state.open);
  const loadMore = useRedis((state) => state.loadMore);
  const edit = useRedis((state) => state.edit);
  const expire = useRedis((state) => state.expire);
  const remove = useRedis((state) => state.remove);
  const [prompt, setPrompt] = useState<Prompt | null>(null);
  const { selected, value, reading, error } = browser;
  const t = useMessages();
  const v = t.redis.value;
  if (!selected) {
    return <p className="p-3 text-sm text-muted-foreground">{v.select}</p>;
  }

  const name = showValue(selected);
  const send: Send = (change) => (change ? edit(id, change) : Promise.resolve(null));
  const type = value?.pages[0]?.type;

  const askTtl = (loaded: Loaded) =>
    setPrompt({
      title: v.expiration,
      warning: v.expirationHint,
      fields: [
        {
          label: v.seconds,
          initial:
            loaded.ttl.type === "expiresIn"
              ? String(Math.ceil(loaded.ttl.milliseconds / 1000))
              : "",
        },
      ],
      confirm: t.common.save,
      submit: async ([text = ""]) => {
        const seconds = text.trim() === "" ? null : Number(text);
        if (seconds !== null && !(Number.isInteger(seconds) && seconds > 0 && seconds < 2 ** 32)) {
          return v.invalidSeconds;
        }
        return expire(id, seconds);
      },
    });

  const askDelete = () =>
    setPrompt({
      title: v.deleteTitle,
      warning: name.slice(0, MAX_TEXT),
      fields: [],
      confirm: t.common.delete,
      destructive: true,
      submit: () => remove(id),
    });

  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <div className="flex shrink-0 items-center gap-2 border-b px-3 py-1">
        <h1 className="mr-auto truncate text-sm font-medium select-text">{name}</h1>
        {value && (
          <>
            <span className="text-xs text-muted-foreground">
              {type === "string" ? v.bytes(value.length) : v.elements(value.length)} ·{" "}
              {showTtl(value, t)}
            </span>
            {editable && (
              <Button variant="ghost" size="sm" onClick={() => askTtl(value)}>
                {v.expiration}
              </Button>
            )}
            {editable &&
              type &&
              additions(t, type, send).map(({ label, prompt: next }) => (
                <Button key={label} variant="ghost" size="sm" onClick={() => setPrompt(next)}>
                  <Plus data-icon="inline-start" />
                  {label}
                </Button>
              ))}
          </>
        )}
        {editable && (
          <Button
            variant="ghost"
            size="icon-sm"
            aria-label={v.deleteKey}
            title={v.deleteKey}
            onClick={askDelete}
          >
            <Trash2 />
          </Button>
        )}
        <Button
          variant="ghost"
          size="icon-sm"
          aria-label={t.common.reload}
          title={t.common.reload}
          onClick={() => void open(id, selected)}
        >
          <RefreshCw />
        </Button>
      </div>
      {error && <p className="p-3 text-sm text-destructive select-text">{error}</p>}
      {value && type === "string" && (
        <Text key={name} value={value} send={send} editable={editable} />
      )}
      {value && type !== "string" && (
        <Rows rows={rowsOf(t, value.pages, send)} ask={editable ? setPrompt : undefined} />
      )}
      {(reading || value?.cursor) && (
        <footer className="flex shrink-0 items-center gap-2 border-t px-3 py-1">
          {reading ? (
            <>
              <Spinner />
              <Button variant="outline" size="xs" onClick={() => void cancelOperation(reading)}>
                {t.common.cancel}
              </Button>
            </>
          ) : (
            <Button variant="outline" size="xs" onClick={() => void loadMore(id)}>
              {t.common.loadMore}
            </Button>
          )}
        </footer>
      )}
      {prompt && <PromptDialog prompt={prompt} close={() => setPrompt(null)} />}
    </div>
  );
}
