import { lazy, Suspense } from "react";

import { TabBar } from "#components/tabs/bar";
import { ViewBoundary } from "#components/tabs/boundary";
import { Button } from "@dbee/ui/components/button";
import {
  Empty,
  EmptyContent,
  EmptyDescription,
  EmptyHeader,
  EmptyTitle,
} from "@dbee/ui/components/empty";
import { Spinner } from "@dbee/ui/components/spinner";

import { useConnections } from "../../stores/connections";
import { useDocker } from "../../stores/docker";
import { useMessages } from "../../stores/locale";
import { activeTab, useTabs } from "../../stores/tabs";

// The editor and its libraries load with the first tab.
const QueryView = lazy(async () => {
  const query = await import("#components/query/view");
  return { default: query.QueryView };
});

// React Flow and the layout load with the first diagram.
const DiagramView = lazy(async () => {
  const diagram = await import("#components/diagram/view");
  return { default: diagram.DiagramView };
});

const RedisView = lazy(async () => {
  const redis = await import("#components/redis/view");
  return { default: redis.RedisView };
});

/** What the content area shows about the selected connection. */
export function Workspace() {
  const { connections, loadError, selected, links, load, open, disconnect } = useConnections();
  const connection = connections.find(({ id }) => id === selected);
  const link = connection && links[connection.id];
  const tab = useTabs((state) => connection && activeTab(state, connection.id));
  const t = useMessages();
  const w = t.connections.workspace;

  if (connection?.params.kind === "redis" && link?.status === "connected") {
    return (
      <ViewBoundary key={connection.id}>
        <Suspense fallback={<Spinner className="m-3" />}>
          <RedisView connection={connection} />
        </Suspense>
      </ViewBoundary>
    );
  }

  if (connection && link?.status === "connected" && tab) {
    return (
      <>
        <TabBar connection={connection.id} />
        {/* The bar stays outside, so a tab that fails can still be closed. */}
        <ViewBoundary key={tab.id}>
          <Suspense fallback={<Spinner className="m-3" />}>
            {tab.diagram ? <DiagramView tab={tab} /> : <QueryView tab={tab} editor={tab.editor} />}
          </Suspense>
        </ViewBoundary>
      </>
    );
  }

  let title = w.noneOpen;
  let description = w.choose;
  let action = null;
  if (loadError) {
    title = w.loadFailed;
    description = loadError;
    action = <Button onClick={() => void load()}>{t.common.retry}</Button>;
  } else if (connections.length === 0) {
    title = w.noneYet;
    description = w.add;
    action = (
      <div className="flex flex-wrap justify-center gap-2">
        <Button onClick={() => useConnections.setState({ editing: "new" })}>
          {t.common.newConnection}
        </Button>
        <Button variant="outline" onClick={() => void useDocker.getState().show()}>
          {t.common.newDatabase}
        </Button>
      </div>
    );
  } else if (connection) {
    title = connection.name;
    description = w.disconnected;
    action = <Button onClick={() => void open(connection.id)}>{t.common.connect}</Button>;
    if (link?.status === "connected") {
      description = w.select;
      action = (
        <Button onClick={() => void useTabs.getState().newQuery(connection.id)}>
          {t.common.newQuery}
        </Button>
      );
    } else if (link?.status === "connecting") {
      description = w.connecting;
      action = (
        <Button variant="outline" onClick={() => void disconnect(connection.id)}>
          <Spinner data-icon="inline-start" />
          {t.common.cancel}
        </Button>
      );
    } else if (link?.status === "failed") {
      description = link.message;
      action = <Button onClick={() => void open(connection.id)}>{t.common.retry}</Button>;
    }
  }

  return (
    <Empty>
      <EmptyHeader>
        <EmptyTitle>{title}</EmptyTitle>
        <EmptyDescription className="select-text">{description}</EmptyDescription>
      </EmptyHeader>
      {action && <EmptyContent>{action}</EmptyContent>}
    </Empty>
  );
}
