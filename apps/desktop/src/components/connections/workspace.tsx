import { lazy, Suspense } from "react";

import { TabBar } from "#components/tabs/bar";
import { TabView } from "#components/tabs/view";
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
import { activeTab, useTabs } from "../../stores/tabs";

// The editor and its libraries load with the first query tab.
const QueryView = lazy(async () => {
  const query = await import("#components/query/view");
  return { default: query.QueryView };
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

  if (connection?.params.kind === "redis" && link?.status === "connected") {
    return (
      <Suspense fallback={<Spinner className="m-3" />}>
        <RedisView key={connection.id} connection={connection} />
      </Suspense>
    );
  }

  if (connection && link?.status === "connected" && tab) {
    return (
      <>
        <TabBar connection={connection.id} />
        {tab.editor ? (
          <Suspense fallback={<Spinner className="m-3" />}>
            <QueryView key={tab.id} tab={tab} editor={tab.editor} />
          </Suspense>
        ) : (
          <TabView key={tab.id} tab={tab} />
        )}
      </>
    );
  }

  let title = "No connection open";
  let description = "Choose a connection on the left.";
  let action = null;
  if (loadError) {
    title = "Connections could not be loaded";
    description = loadError;
    action = <Button onClick={() => void load()}>Retry</Button>;
  } else if (connections.length === 0) {
    title = "No connections yet";
    description = "Add a PostgreSQL, SQLite or Redis database.";
    action = (
      <Button onClick={() => useConnections.setState({ editing: "new" })}>New connection</Button>
    );
  } else if (connection) {
    title = connection.name;
    description = "Disconnected.";
    action = <Button onClick={() => void open(connection.id)}>Connect</Button>;
    if (link?.status === "connected") {
      description = "Select a table or view to open it.";
      action = (
        <Button onClick={() => void useTabs.getState().newQuery(connection.id)}>New query</Button>
      );
    } else if (link?.status === "connecting") {
      description = "Connecting…";
      action = (
        <Button variant="outline" onClick={() => void disconnect(connection.id)}>
          <Spinner data-icon="inline-start" />
          Cancel
        </Button>
      );
    } else if (link?.status === "failed") {
      description = link.message;
      action = <Button onClick={() => void open(connection.id)}>Retry</Button>;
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
