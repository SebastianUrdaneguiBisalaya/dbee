import type { EditorView } from "@codemirror/view";

import { useTabs } from "../stores/tabs";
import { shownTab } from "./actions";

// Only the shown tab has its editor in the page.
let mounted: { tab: string; view: EditorView } | null = null;

/** Lets other views reach the editor of `tab`, until the returned function is called. */
export const registerEditor = (tab: string, view: EditorView) => {
  const registered = { tab, view };
  mounted = registered;
  return () => {
    if (mounted === registered) mounted = null;
  };
};

/** The editor that the user sees, or null in a diagram or without tabs. */
const activeEditor = () => {
  const tab = shownTab();
  return tab && mounted?.tab === tab.id ? { tab, view: mounted.view } : null;
};

export const focusEditor = () => activeEditor()?.view.focus();

/** The selected SQL of the active editor, or all of it if nothing is selected. */
export const attachableSql = () => {
  const active = activeEditor();
  if (!active) return "";
  const { state } = active.view;
  const { from, to } = state.selection.main;
  // A hidden editor shows no selection.
  const whole = from === to || active.tab.editor.split === "results";
  return (whole ? state.doc.toString() : state.sliceDoc(from, to)).trim();
};

/**
 * Adds `sql` after the cursor of the active editor, in lines of its own, and
 * selects it so that running runs only that. False if there is no editor.
 */
export const insertSql = (sql: string) => {
  const active = activeEditor();
  if (!active) return false;
  const { tab, view } = active;
  if (tab.editor.split === "results") useTabs.getState().arrange(tab.id, { split: "both" });
  const { doc, selection } = view.state;
  // At the end of the line, so what is written is never cut nor replaced.
  const line = doc.lineAt(selection.main.to);
  const before = line.text.trim() === "" ? "" : "\n";
  const after = line.number === doc.lines ? "" : "\n";
  const from = line.to + before.length;
  // The editor counts any line break as one character.
  const text = view.state.toText(sql.trim());
  view.dispatch({
    changes: { from: line.to, insert: view.state.toText(`${before}${sql.trim()}${after}`) },
    selection: { anchor: from, head: from + text.length },
    scrollIntoView: true,
    userEvent: "input.paste",
  });
  view.focus();
  return true;
};
