import { formatHotkey, type Keymap } from "@usehotkeys/core";

/** Every shortcut of the app, listed in the help even while its view is closed. */
export const keymap = {
  search: { keys: "mod+k", label: "Search connections and actions", group: "General" },
  history: { keys: "mod+shift+h", label: "Show or hide the history", group: "General" },
  shortcuts: { keys: "mod+.", label: "Show the keyboard shortcuts", group: "General" },
  newConnection: { keys: "mod+n", label: "New connection", group: "Connections" },
  newQuery: { keys: "mod+t", label: "New query", group: "Tabs" },
  // `mod+w` belongs to the window.
  closeTab: { keys: "mod+shift+w", label: "Close the tab", group: "Tabs" },
  reload: { keys: "mod+r", label: "Reload the table", group: "Tabs" },
  run: { keys: "mod+enter", label: "Run the SQL", group: "Tabs" },
  toggleEditor: { keys: "mod+shift+e", label: "Show or hide the SQL editor", group: "Tabs" },
  toggleResults: { keys: "mod+shift+r", label: "Show or hide the rows", group: "Tabs" },
} satisfies Keymap;

/** The keys of an action as this platform writes them. */
export const keysOf = (action: keyof typeof keymap) => formatHotkey(keymap[action].keys);
