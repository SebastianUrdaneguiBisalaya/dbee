import { RefreshCw } from "lucide-react";
import { useEffect } from "react";

import { RedisKeys } from "#components/redis/keys";
import { SchemaPicker } from "#components/schema/picker";
import { StructurePanel } from "#components/schema/structure-panel";
import { SchemaTree } from "#components/schema/tree";
import { Button } from "@dbee/ui/components/button";
import { Input } from "@dbee/ui/components/input";
import { Label } from "@dbee/ui/components/label";
import { Spinner } from "@dbee/ui/components/spinner";
import { Switch } from "@dbee/ui/components/switch";

import { cancelOperation, type ConnectionId } from "../../ipc";
import { useConnections } from "../../stores/connections";
import { useSchema } from "../../stores/schema";
import { activeTab, useTabs } from "../../stores/tabs";

function Browser({
  id,
  session,
  postgres,
}: {
  id: ConnectionId;
  session: string;
  postgres: boolean;
}) {
  const showSystem = useSchema((state) => state.showSystem);
  const explorer = useSchema((state) => state.explorers[id]);
  const load = useSchema((state) => state.load);
  const setSearch = useSchema((state) => state.setSearch);
  const tab = useTabs((state) => activeTab(state, id));
  const stale = explorer?.session !== session || explorer.system !== showSystem;
  useEffect(() => {
    if (stale) void load(id, session);
  }, [stale, load, id, session]);
  if (!explorer || explorer.session !== session) return null;
  const { objects, search } = explorer;

  return (
    <>
      <div className="flex flex-col gap-2 px-2 pt-3">
        <h2 className="px-1 text-sm font-medium">Database</h2>
        {postgres && <SchemaPicker connection={id} place="sidebar" />}
      </div>
      <div className="flex gap-1 border-b p-2">
        <Input
          type="search"
          aria-label="Search tables and views"
          placeholder="Search…"
          value={search}
          onChange={(event) => setSearch(id, event.target.value)}
        />
        <Button
          variant="ghost"
          size="icon"
          aria-label="Refresh"
          title="Refresh"
          onClick={() => void load(id, session)}
        >
          <RefreshCw />
        </Button>
      </div>
      {objects.status === "ready" ? (
        <SchemaTree id={id} explorer={explorer} />
      ) : (
        <div className="flex min-h-0 flex-1 flex-col items-start gap-2 overflow-auto p-3 text-sm text-muted-foreground">
          {objects.status === "loading" ? (
            <>
              <Spinner />
              <Button
                variant="outline"
                size="sm"
                onClick={() => void cancelOperation(objects.operation)}
              >
                Cancel
              </Button>
            </>
          ) : (
            <p className="select-text">{objects.message}</p>
          )}
        </div>
      )}
      {postgres && (
        <Label className="border-t p-3">
          <Switch
            size="sm"
            checked={showSystem}
            onCheckedChange={(checked) => useSchema.setState({ showSystem: checked })}
          />
          System schemas
        </Label>
      )}
      {tab && <StructurePanel key={tab.id} tab={tab} />}
    </>
  );
}

/** Objects of the connected database, or its keys for Redis. */
export function Sidebar() {
  const connection = useConnections((state) =>
    state.connections.find(({ id }) => id === state.selected),
  );
  const link = useConnections((state) => connection && state.links[connection.id]);
  const kind = connection?.params.kind;

  return (
    <aside aria-label="Database" className="flex w-64 shrink-0 flex-col border-r bg-sidebar">
      {connection?.params.kind === "redis" && link?.status === "connected" && (
        <RedisKeys
          key={link.session}
          id={connection.id}
          session={link.session}
          database={connection.params.database}
          editable={!connection.readOnly}
        />
      )}
      {connection && link?.status === "connected" && kind !== "redis" && (
        <Browser
          key={connection.id}
          id={connection.id}
          session={link.session}
          postgres={kind === "postgres"}
        />
      )}
    </aside>
  );
}
