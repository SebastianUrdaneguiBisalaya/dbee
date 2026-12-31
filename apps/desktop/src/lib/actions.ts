import { useConnections } from "../stores/connections";
import { useDefaultSchema } from "../stores/default-schema";
import { usePanels } from "../stores/panels";
import { activeTab, useTabs } from "../stores/tabs";

/** The selected connection, if it is connected and speaks SQL. */
export const sqlConnection = () => {
  const { connections, selected, links } = useConnections.getState();
  const connection = connections.find(({ id }) => id === selected);
  if (!connection || connection.params.kind === "redis") return null;
  return links[connection.id]?.status === "connected" ? connection.id : null;
};

export const newQuery = () => {
  const connection = sqlConnection();
  if (connection) void useTabs.getState().newQuery(connection);
};

/** Shows the diagram of the default schema of the connection in use. */
export const openDiagram = () => {
  const connection = sqlConnection();
  if (!connection) return;
  const schema = useDefaultSchema.getState().schemas[connection] ?? null;
  useTabs.getState().openDiagram(connection, schema);
};

/** Closes the shown tab, asking first if it would lose something. */
export const closeTab = () => {
  // The tabs are behind the chat.
  if (usePanels.getState().chat) return;
  const connection = sqlConnection();
  const tabs = useTabs.getState();
  const tab = connection && activeTab(tabs, connection);
  if (!tab) return;
  tabs.guard(
    (other) => other.id === tab.id,
    () => tabs.close(tab.id),
  );
};

/** Whether a dialog is open, which shortcuts must not act behind. */
export const dialogOpen = () =>
  document.querySelector('[role="dialog"], [role="alertdialog"]') !== null;
