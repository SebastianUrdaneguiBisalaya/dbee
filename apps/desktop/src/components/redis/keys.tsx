import { useVirtualizer } from "@tanstack/react-virtual";
import { Plus, RefreshCw } from "lucide-react";
import { useEffect, useRef, useState } from "react";

import { NewKeyDialog } from "#components/redis/new-key";
import { showValue } from "#lib/redis";
import { Button } from "@dbee/ui/components/button";
import { Input } from "@dbee/ui/components/input";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@dbee/ui/components/select";
import { Spinner } from "@dbee/ui/components/spinner";

import { cancelOperation, type ConnectionId, type KeyKind } from "../../ipc";
import { useMessages } from "../../stores/locale";
import { sameKey, useRedis, type Browser } from "../../stores/redis";

const ROW_HEIGHT = 28;
// Offered when the server does not say how many it has.
const DATABASES = 16;

const kinds: Record<KeyKind, string> = {
  string: "str",
  list: "list",
  set: "set",
  sortedSet: "zset",
  hash: "hash",
  stream: "strm",
  other: "?",
};

function KeyList({ id, browser }: { id: ConnectionId; browser: Browser }) {
  const open = useRedis((state) => state.open);
  const scroller = useRef<HTMLDivElement>(null);
  const { keys, selected } = browser;
  // The React Compiler is not used, so nothing memoizes what it returns.
  // oxlint-disable-next-line react/incompatible-library
  const virtualizer = useVirtualizer({
    count: keys.length,
    getScrollElement: () => scroller.current,
    estimateSize: () => ROW_HEIGHT,
    overscan: 10,
  });

  return (
    <div ref={scroller} className="min-h-0 flex-1 overflow-auto">
      <ul className="relative" style={{ height: virtualizer.getTotalSize() }}>
        {virtualizer.getVirtualItems().map(({ index, start }) => {
          const entry = keys[index];
          if (!entry) return null;
          const name = showValue(entry.name);
          return (
            <li
              key={JSON.stringify(entry.name)}
              className="absolute inset-x-0 top-0 px-1"
              style={{ height: ROW_HEIGHT, transform: `translateY(${start}px)` }}
            >
              <button
                type="button"
                title={name}
                aria-current={sameKey(selected, entry.name)}
                onClick={() => void open(id, entry.name)}
                className="flex size-full items-center gap-2 rounded-md px-2 text-left text-sm outline-none hover:bg-muted focus-visible:ring-3 focus-visible:ring-ring/50 aria-current:bg-muted aria-current:font-medium"
              >
                <span className="w-8 shrink-0 text-xs text-muted-foreground">
                  {kinds[entry.kind]}
                </span>
                <span className="truncate">{name}</span>
              </button>
            </li>
          );
        })}
      </ul>
    </div>
  );
}

/** Keys of a Redis database, found by pattern. */
export function RedisKeys({
  id,
  session,
  database,
  editable,
}: {
  id: ConnectionId;
  session: string;
  /** The database of the connection. */
  database: number;
  editable: boolean;
}) {
  const browser = useRedis((state) => state.browsers[id]);
  const start = useRedis((state) => state.start);
  const select = useRedis((state) => state.select);
  const scan = useRedis((state) => state.scan);
  const setPattern = useRedis((state) => state.setPattern);
  const [creating, setCreating] = useState(false);
  const t = useMessages();
  const k = t.redis.keys;
  useEffect(() => {
    if (!useRedis.getState().browsers[id]) start(id, session);
  }, [id, session, start]);
  if (!browser) return null;
  const { pattern, keys, cursor, scanning, scanError } = browser;

  const count = Math.max(browser.databases ?? DATABASES, database + 1);
  const numbers = Array.from({ length: count }, (_, index) => index);
  const items = numbers.map((number) => ({ value: number, label: k.database(number) }));

  return (
    <>
      <div className="flex flex-col gap-2 border-b p-2">
        <Select
          items={items}
          value={browser.database ?? database}
          onValueChange={(next) => {
            if (next !== null) void select(id, next === database ? null : next, session);
          }}
        >
          <SelectTrigger aria-label={k.databaseLabel} className="w-full">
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
        <form
          className="flex gap-1"
          onSubmit={(event) => {
            event.preventDefault();
            void scan(id, false);
          }}
        >
          <Input
            aria-label={k.patternLabel}
            placeholder={k.pattern}
            value={pattern}
            onChange={(event) => setPattern(id, event.target.value)}
          />
          <Button type="submit" variant="ghost" size="icon" aria-label={k.search} title={k.search}>
            <RefreshCw />
          </Button>
          {editable && (
            <Button
              type="button"
              variant="ghost"
              size="icon"
              aria-label={k.newKey}
              title={k.newKey}
              disabled={!browser.session}
              onClick={() => setCreating(true)}
            >
              <Plus />
            </Button>
          )}
        </form>
      </div>
      {scanError && <p className="p-3 text-sm text-destructive select-text">{scanError}</p>}
      <KeyList id={id} browser={browser} />
      <footer className="flex items-center gap-2 border-t p-2 text-xs text-muted-foreground">
        <span className="mr-auto">{k.count(keys.length)}</span>
        {scanning ? (
          <>
            <Spinner />
            <Button variant="outline" size="xs" onClick={() => void cancelOperation(scanning)}>
              {t.common.cancel}
            </Button>
          </>
        ) : (
          cursor !== null && (
            <Button variant="outline" size="xs" onClick={() => void scan(id, true)}>
              {t.common.loadMore}
            </Button>
          )
        )}
      </footer>
      {creating && <NewKeyDialog id={id} close={() => setCreating(false)} />}
    </>
  );
}
