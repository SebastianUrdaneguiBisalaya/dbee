export const isMac = navigator.userAgent.includes("Mac");

/** Label of the main shortcut modifier. */
export const modifier = isMac ? "⌘" : "Ctrl+";
