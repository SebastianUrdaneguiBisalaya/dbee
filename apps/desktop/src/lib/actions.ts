import { useConnections } from "../stores/connections";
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

/** Closes the shown tab, asking first if it would lose something. */
export const closeTab = () => {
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
