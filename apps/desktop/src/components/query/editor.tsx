import {
  autocompletion,
  closeBrackets,
  closeBracketsKeymap,
  completionKeymap,
} from "@codemirror/autocomplete";
import { defaultKeymap, history, historyKeymap, indentWithTab } from "@codemirror/commands";
import { MySQL, PostgreSQL, sql, SQLite, type SQLNamespace } from "@codemirror/lang-sql";
import {
  bracketMatching,
  defaultHighlightStyle,
  HighlightStyle,
  syntaxHighlighting,
} from "@codemirror/language";
import { highlightSelectionMatches, searchKeymap } from "@codemirror/search";
import { Compartment, EditorState } from "@codemirror/state";
import { EditorView, keymap, lineNumbers, placeholder } from "@codemirror/view";
import { useEffect, useRef, type RefObject } from "react";

import type { Dialect, Metadata } from "../../ipc";
import { useMessages } from "../../stores/locale";

// The default colors are made for white, so dark mode lightens them.
const highlight = HighlightStyle.define(
  defaultHighlightStyle.specs.map((spec) =>
    typeof spec.color === "string"
      ? Object.assign({}, spec, {
          color: `light-dark(${spec.color}, color-mix(in oklab, ${spec.color}, white 55%))`,
        })
      : spec,
  ),
);

const theme = EditorView.theme({
  "&": { height: "100%", fontSize: "13px", backgroundColor: "var(--background)" },
  ".cm-scroller": { fontFamily: "ui-monospace, monospace" },
  ".cm-content": { caretColor: "var(--foreground)" },
  ".cm-gutters": {
    backgroundColor: "var(--muted)",
    color: "var(--muted-foreground)",
    border: "none",
  },
  ".cm-tooltip": {
    backgroundColor: "var(--popover)",
    color: "var(--popover-foreground)",
    border: "1px solid var(--border)",
  },
  "&.cm-focused .cm-selectionBackground, .cm-selectionBackground": {
    backgroundColor: "color-mix(in oklab, var(--primary), transparent 70%)",
  },
});

// A dot in a name would otherwise read as one more level.
const escape = (name: string) => name.replaceAll(".", "\\.");

const namespace = ({ schemas, tables }: Metadata): SQLNamespace => {
  const root: Record<string, string[] | Record<string, string[]>> = {};
  for (const schema of schemas) root[escape(schema)] = {};
  for (const { table, unqualified, columns } of tables) {
    const names = columns.map(({ name }) => name);
    const owner = table.schema === null ? undefined : root[escape(table.schema)];
    if (owner && !Array.isArray(owner)) owner[escape(table.name)] = names;
    if (unqualified) root[escape(table.name)] = names;
  }
  return root;
};

const dialects = { postgres: PostgreSQL, sqlite: SQLite, mysql: MySQL };

const build = (dialect: Dialect, metadata: Metadata | null) => {
  const config = {
    dialect: dialects[dialect],
    upperCaseKeywords: true,
  };
  if (!metadata) return sql(config);
  const support = sql({ ...config, schema: namespace(metadata) });
  const functions = metadata.functions.map(({ name }) => ({ label: name, type: "function" }));
  return [
    support,
    support.language.data.of({
      autocomplete: (context: { matchBefore: (expr: RegExp) => { from: number } | null }) => {
        const word = context.matchBefore(/\w+/);
        return word && { from: word.from, options: functions };
      },
    }),
  ];
};

// One completion source per set of names, shared by every editor that shows them:
// built per editor, each tab of a large database held its own copy.
const built = new WeakMap<Metadata, Partial<Record<Dialect, ReturnType<typeof build>>>>();
const plain: Partial<Record<Dialect, ReturnType<typeof build>>> = {};

const language = (dialect: Dialect, metadata: Metadata | null) => {
  const cache = metadata ? (built.get(metadata) ?? {}) : plain;
  if (metadata) built.set(metadata, cache);
  return (cache[dialect] ??= build(dialect, metadata));
};

/** The SQL being written, with the names of the database to complete. */
export function Editor({
  initial,
  dialect,
  metadata,
  onChange,
  viewRef,
}: {
  initial: string;
  dialect: Dialect;
  metadata: Metadata | null;
  onChange: (text: string) => void;
  /** Set to the editor, to read the selection from outside. */
  viewRef: RefObject<EditorView | null>;
}) {
  const parent = useRef<HTMLDivElement>(null);
  const names = useRef(new Compartment());
  const hint = useRef(new Compartment());
  const placeholderText = useMessages().query.placeholder;
  const startHint = useRef(placeholderText);
  // Kept in refs so the editor is created only once.
  const changed = useRef(onChange);
  const start = useRef(initial);
  useEffect(() => {
    changed.current = onChange;
  }, [onChange]);

  useEffect(() => {
    if (!parent.current) return;
    const editor = new EditorView({
      parent: parent.current,
      state: EditorState.create({
        doc: start.current,
        extensions: [
          lineNumbers(),
          history(),
          bracketMatching(),
          closeBrackets(),
          autocompletion(),
          highlightSelectionMatches(),
          syntaxHighlighting(highlight),
          names.current.of([]),
          keymap.of([
            ...closeBracketsKeymap,
            ...completionKeymap,
            // Mod and Enter runs the statement instead of adding a line.
            ...defaultKeymap.filter(({ key }) => key !== "Mod-Enter"),
            ...historyKeymap,
            ...searchKeymap,
            indentWithTab,
          ]),
          hint.current.of(placeholder(startHint.current)),
          EditorView.contentAttributes.of({ "aria-label": "SQL" }),
          EditorView.updateListener.of((update) => {
            if (update.docChanged) changed.current(update.state.doc.toString());
          }),
          theme,
        ],
      }),
    });
    viewRef.current = editor;
    editor.focus();
    return () => {
      viewRef.current = null;
      editor.destroy();
    };
  }, [viewRef]);

  useEffect(() => {
    viewRef.current?.dispatch({
      effects: names.current.reconfigure(language(dialect, metadata)),
    });
  }, [viewRef, dialect, metadata]);

  // The placeholder follows the language without recreating the editor.
  useEffect(() => {
    viewRef.current?.dispatch({ effects: hint.current.reconfigure(placeholder(placeholderText)) });
  }, [viewRef, placeholderText]);

  return <div ref={parent} className="h-full overflow-hidden text-foreground select-text" />;
}
