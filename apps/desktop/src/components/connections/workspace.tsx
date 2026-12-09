import { Structure } from "#components/schema/structure";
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
import { useSchema } from "../../stores/schema";

/** What the content area shows about the selected connection. */
export function Workspace() {
  const { connections, loadError, selected, links, load, open, disconnect } = useConnections();
  const connection = connections.find(({ id }) => id === selected);
  const link = connection && links[connection.id];
  const explorer = useSchema((state) => connection && state.explorers[connection.id]);

  if (
    connection &&
    link?.status === "connected" &&
    explorer?.session === link.session &&
    explorer.selected &&
    explorer.structure
  ) {
    return (
      <Structure id={connection.id} table={explorer.selected} structure={explorer.structure} />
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
      description =
        connection.params.kind === "redis"
          ? "Connected."
          : "Select a table or view to see its structure.";
      action = null;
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
