import { create } from "zustand";

import type { Positions } from "#lib/diagram";
import { errorMessage } from "#lib/errors";
import { toast } from "@dbee/ui/components/sonner";

import {
  cancelOperation,
  diagram as readDiagram,
  diagramPositions,
  saveDiagramPositions,
  type ConnectionId,
  type SchemaDiagram,
} from "../ipc";
import { messages } from "./locale";

/**
 * The diagrams of a connection, read and laid out once and kept after their tab
 * closes, so opening one again costs neither a catalog read nor a layout.
 */
export type DiagramLoad =
  | { status: "loading"; operation: string; previous: Ready | null }
  | { status: "failed"; message: string }
  | Ready;

type Ready = {
  status: "ready";
  diagram: SchemaDiagram;
  positions: Positions;
  /** Whether a statement may have changed the schema since it was read. */
  stale: boolean;
};

type State = { diagrams: Partial<Record<string, DiagramLoad>> };

export const useDiagrams = create<State>()(() => ({ diagrams: {} }));

/** Identifies a diagram; a null schema is the default one. */
export const diagramKey = (connection: ConnectionId, schema: string | null) =>
  `${connection}\u0000${schema ?? ""}`;

const setLoad = (key: string, load: DiagramLoad | undefined) =>
  useDiagrams.setState(({ diagrams }) => ({ diagrams: { ...diagrams, [key]: load } }));

// The layout and its library load with the first diagram, not with the app.
const layout = async () => (await import("#lib/diagram")).placeTables;

const readyOf = (load: DiagramLoad | undefined) =>
  load?.status === "ready" ? load : load?.status === "loading" ? load.previous : null;

/**
 * Reads the diagram unless it is read already. Refreshing reads it again and
 * keeps where each remaining table was.
 */
export const loadDiagram = async (
  connection: ConnectionId,
  session: string,
  schema: string | null,
  refresh = false,
) => {
  const key = diagramKey(connection, schema);
  const current = useDiagrams.getState().diagrams[key];
  if (!refresh && (current?.status === "ready" || current?.status === "loading")) return;
  if (current?.status === "loading") void cancelOperation(current.operation);
  const previous = readyOf(current);
  const operation = crypto.randomUUID();
  setLoad(key, { status: "loading", operation, previous });
  const isCurrent = () => {
    const load = useDiagrams.getState().diagrams[key];
    return load?.status === "loading" && load.operation === operation;
  };
  try {
    const diagram = await readDiagram({ operation, session, schema });
    let kept = previous?.positions;
    if (!kept) {
      const saved = await diagramPositions(connection, diagram.schema);
      kept = Object.fromEntries(saved.map(({ table, x, y }) => [table, { x, y }]));
    }
    const placeTables = await layout();
    if (!isCurrent()) return;
    setLoad(key, {
      status: "ready",
      diagram,
      positions: placeTables(diagram, kept),
      stale: false,
    });
  } catch (error) {
    if (isCurrent()) setLoad(key, { status: "failed", message: errorMessage(error) });
  }
};

// Saving on every drag would write for each table moved in a row.
const SAVE_DELAY_MS = 600;
const timers = new Map<string, ReturnType<typeof setTimeout>>();

const save = (connection: ConnectionId, key: string, immediately = false) => {
  const pending = timers.get(key);
  if (pending) clearTimeout(pending);
  const write = async () => {
    timers.delete(key);
    const load = useDiagrams.getState().diagrams[key];
    if (load?.status !== "ready") return;
    const { diagram, positions } = load;
    const list = diagram.tables.flatMap(({ table }) => {
      const at = positions[table.name];
      return at ? [{ table: table.name, x: at.x, y: at.y }] : [];
    });
    try {
      await saveDiagramPositions(connection, diagram.schema, list);
    } catch (error) {
      toast.error(messages().diagram.saveFailed, { description: errorMessage(error) });
    }
  };
  if (immediately) void write();
  else
    timers.set(
      key,
      setTimeout(() => void write(), SAVE_DELAY_MS),
    );
};

/** Moves tables where the user dropped them, and saves the layout. */
export const moveTables = (connection: ConnectionId, schema: string | null, moved: Positions) => {
  const key = diagramKey(connection, schema);
  const load = useDiagrams.getState().diagrams[key];
  if (load?.status !== "ready") return;
  setLoad(key, { ...load, positions: { ...load.positions, ...moved } });
  save(connection, key);
};

/** Lays the diagram out again, forgetting where the user placed its tables. */
export const resetLayout = async (connection: ConnectionId, schema: string | null) => {
  const key = diagramKey(connection, schema);
  const placeTables = await layout();
  const load = useDiagrams.getState().diagrams[key];
  if (load?.status !== "ready") return;
  setLoad(key, { ...load, positions: placeTables(load.diagram, {}) });
  save(connection, key, true);
};

/** Marks the diagrams of a connection as possibly out of date. */
export const schemaMayHaveChanged = (connection: ConnectionId) => {
  const prefix = diagramKey(connection, null);
  useDiagrams.setState(({ diagrams }) => {
    const next = { ...diagrams };
    for (const [key, load] of Object.entries(diagrams)) {
      if (key.startsWith(prefix) && load?.status === "ready" && !load.stale) {
        next[key] = { ...load, stale: true };
      }
    }
    return { diagrams: next };
  });
};

/** Drops the diagrams of a connection that closed. Saved layouts stay. */
export const forgetDiagrams = (connection: ConnectionId) => {
  const prefix = diagramKey(connection, null);
  // A move waiting to be saved is saved now, while its diagram is still known.
  for (const key of timers.keys()) if (key.startsWith(prefix)) save(connection, key, true);
  useDiagrams.setState(({ diagrams }) => {
    const next: State["diagrams"] = {};
    for (const [key, load] of Object.entries(diagrams)) {
      if (!key.startsWith(prefix)) next[key] = load;
      else if (load?.status === "loading") void cancelOperation(load.operation);
    }
    return { diagrams: next };
  });
};
