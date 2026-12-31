import { formatHotkey, type Keymap } from "@usehotkeys/core";

/** Every shortcut of the app, listed in the help even while its view is closed. */
export const keymap = {
  search: { keys: "mod+k", group: "general" },
  history: { keys: "mod+shift+h", group: "general" },
  shortcuts: { keys: "mod+.", group: "general" },
  chat: { keys: "mod+j", group: "general" },
  assistant: { keys: "mod+shift+j", group: "general" },
  newConnection: { keys: "mod+n", group: "connections" },
  newQuery: { keys: "mod+t", group: "tabs" },
  // `mod+w` belongs to the window.
  closeTab: { keys: "mod+shift+w", group: "tabs" },
  reload: { keys: "mod+r", group: "tabs" },
  run: { keys: "mod+enter", group: "tabs" },
  saveQuery: { keys: "mod+s", group: "tabs" },
  toggleEditor: { keys: "mod+shift+e", group: "tabs" },
  toggleResults: { keys: "mod+shift+r", group: "tabs" },
} as const satisfies Keymap;

export type Action = keyof typeof keymap;
export type Group = (typeof keymap)[Action]["group"];

const groups = new Set<string>(Object.values(keymap).map(({ group }) => group));

/** Labels and groups are translated where they are shown, so the keymap holds ids. */
export const isAction = (action: string): action is Action => Object.hasOwn(keymap, action);
export const isGroup = (group: string): group is Group => groups.has(group);

/** The keys of an action as this platform writes them. */
export const keysOf = (action: Action) => formatHotkey(keymap[action].keys);
