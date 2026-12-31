import { Network, RefreshCw } from "lucide-react";
import { useEffect } from "react";

import { RedisKeys } from "#components/redis/keys";
import { SchemaPicker } from "#components/schema/picker";
import { StructurePanel } from "#components/schema/structure-panel";
import { SchemaTree } from "#components/schema/tree";
import { Spinner } from "#components/spinner";
import { openDiagram } from "#lib/actions";
import { Button } from "@dbee/ui/components/button";
import { Input } from "@dbee/ui/components/input";
import { Label } from "@dbee/ui/components/label";
import { Switch } from "@dbee/ui/components/switch";
import { cn } from "@dbee/ui/lib/utils";

import { cancelOperation, type ConnectionId } from "../../ipc";
import { useConnections } from "../../stores/connections";
import { useMessages } from "../../stores/locale";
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
  const t = useMessages();
  const stale = explorer?.session !== session || explorer.system !== showSystem;
  useEffect(() => {
    if (stale) void load(id, session);
  }, [stale, load, id, session]);
  if (!explorer || explorer.session !== session) return null;
  const { objects, search } = explorer;

  return (
    <>
      <div className="flex flex-col gap-2 px-2 pt-3">
        <div className="flex items-center justify-between gap-2">
          <h2 className="px-1 text-sm font-medium">{t.schema.sidebar.title}</h2>
          <Button variant="ghost" size="sm" title={t.diagram.openHint} onClick={openDiagram}>
            <Network data-icon="inline-start" />
            {t.diagram.open}
          </Button>
        </div>
        {postgres && <SchemaPicker connection={id} place="sidebar" />}
      </div>
      <div className="flex gap-1 border-b p-2">
        <Input
          type="search"
          aria-label={t.schema.sidebar.searchLabel}
          placeholder={t.schema.sidebar.search}
          value={search}
          onChange={(event) => setSearch(id, event.target.value)}
        />
        <Button
          variant="ghost"
          size="icon"
          aria-label={t.schema.sidebar.refresh}
          title={t.schema.sidebar.refresh}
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
                {t.common.cancel}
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
          {t.schema.sidebar.system}
        </Label>
      )}
      {tab && <StructurePanel key={tab.id} tab={tab} />}
    </>
  );
}

/** Objects of the connected database, or its keys for Redis. */
export function Sidebar({ className }: { className?: string }) {
  const connection = useConnections((state) =>
    state.connections.find(({ id }) => id === state.selected),
  );
  const link = useConnections((state) => connection && state.links[connection.id]);
  const kind = connection?.params.kind;
  const t = useMessages().schema.sidebar;

  return (
    <aside
      aria-label={t.title}
      className={cn("flex w-64 shrink-0 flex-col border-r bg-sidebar", className)}
    >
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
