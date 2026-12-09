import { RedisConsole } from "#components/redis/console";
import { RedisValue } from "#components/redis/value";
import { ToggleGroup, ToggleGroupItem } from "@dbee/ui/components/toggle-group";

import type { Connection } from "../../ipc";
import { useRedis } from "../../stores/redis";

/** The selected key or the console of a Redis connection. */
export function RedisView({ connection }: { connection: Connection }) {
  const { id, readOnly } = connection;
  const browser = useRedis((state) => state.browsers[id]);
  const show = useRedis((state) => state.show);
  if (!browser) return null;

  return (
    <>
      <div className="flex shrink-0 border-b px-3 py-1">
        <ToggleGroup
          size="sm"
          aria-label="View"
          value={[browser.panel]}
          onValueChange={([next]) => {
            if (next === "value" || next === "console") show(id, next);
          }}
        >
          <ToggleGroupItem value="value">Value</ToggleGroupItem>
          <ToggleGroupItem value="console">Console</ToggleGroupItem>
        </ToggleGroup>
      </div>
      {browser.panel === "console" ? (
        <RedisConsole key={browser.database} id={id} browser={browser} />
      ) : (
        // Another key starts without the questions or edits of the last one.
        <RedisValue
          key={JSON.stringify([browser.database, browser.selected])}
          id={id}
          browser={browser}
          editable={!readOnly}
        />
      )}
    </>
  );
}
