import { RedisConsole } from "#components/redis/console";
import { RedisValue } from "#components/redis/value";
import { ToggleGroup, ToggleGroupItem } from "@dbee/ui/components/toggle-group";

import type { Connection } from "../../ipc";
import { useMessages } from "../../stores/locale";
import { useRedis } from "../../stores/redis";

/** The selected key or the console of a Redis connection. */
export function RedisView({ connection }: { connection: Connection }) {
  const { id, readOnly } = connection;
  const browser = useRedis((state) => state.browsers[id]);
  const show = useRedis((state) => state.show);
  const t = useMessages().redis.view;
  if (!browser) return null;

  return (
    <>
      <div className="flex shrink-0 border-b px-3 py-1">
        <ToggleGroup
          size="sm"
          aria-label={t.label}
          value={[browser.panel]}
          onValueChange={([next]) => {
            if (next === "value" || next === "console") show(id, next);
          }}
        >
          <ToggleGroupItem value="value">{t.value}</ToggleGroupItem>
          <ToggleGroupItem value="console">{t.console}</ToggleGroupItem>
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
