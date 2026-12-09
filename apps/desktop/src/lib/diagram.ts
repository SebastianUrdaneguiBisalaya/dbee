// Geometry, layout and image export of entity-relationship diagrams. Nodes have
// a fixed size, so the layout and the exported image need no measuring.

import { graphlib, layout } from "@dagrejs/dagre";

import type { DiagramRelation, DiagramTable, SchemaDiagram } from "../ipc";

export type Point = { x: number; y: number };
/** Top left corner of each table, by name. */
export type Positions = Partial<Record<string, Point>>;

export const NODE_WIDTH = 248;
export const HEADER_HEIGHT = 34;
export const ROW_HEIGHT = 24;
const GAP = 48;

export const nodeHeight = (table: DiagramTable) =>
  HEADER_HEIGHT + Math.max(table.columns.length, 1) * ROW_HEIGHT;

/** Columns of each table that are part of a foreign key. */
export const foreignColumns = (relations: DiagramRelation[]) => {
  const columns = new Map<string, Set<string>>();
  for (const relation of relations) {
    const set = columns.get(relation.table.name) ?? new Set();
    for (const column of relation.columns) set.add(column);
    columns.set(relation.table.name, set);
  }
  return columns;
};

// Tables in rows below `top`, as close to a square as they fit.
const grid = (tables: DiagramTable[], left: number, top: number, positions: Positions) => {
  const perRow = Math.max(1, Math.ceil(Math.sqrt(tables.length)));
  let y = top;
  for (let start = 0; start < tables.length; start += perRow) {
    const row = tables.slice(start, start + perRow);
    row.forEach((table, index) => {
      positions[table.table.name] = { x: left + index * (NODE_WIDTH + GAP), y };
    });
    y += Math.max(...row.map(nodeHeight)) + GAP;
  }
};

const bottomOf = (diagram: SchemaDiagram, positions: Positions) => {
  let bottom = Number.NEGATIVE_INFINITY;
  let left = Number.POSITIVE_INFINITY;
  for (const table of diagram.tables) {
    const at = positions[table.table.name];
    if (!at) continue;
    bottom = Math.max(bottom, at.y + nodeHeight(table));
    left = Math.min(left, at.x);
  }
  return Number.isFinite(bottom) ? { left, bottom: bottom + GAP * 2 } : { left: 0, bottom: 0 };
};

/**
 * Lays out the related tables from left to right, each key pointing at the
 * table it references, and the tables without relations in a grid below, so
 * they do not stretch the layout into one long column.
 */
export const autoLayout = (diagram: SchemaDiagram): Positions => {
  const related = new Set<string>();
  for (const { table, referencedTable } of diagram.relations) {
    if (table.name === referencedTable.name) continue;
    related.add(table.name);
    related.add(referencedTable.name);
  }
  const graph = new graphlib.Graph<
    object,
    { width: number; height: number; x?: number; y?: number }
  >({
    multigraph: true,
  });
  graph.setGraph({ rankdir: "LR", nodesep: 32, ranksep: 96, marginx: 0, marginy: 0 });
  graph.setDefaultEdgeLabel(() => ({}));
  for (const table of diagram.tables) {
    if (related.has(table.table.name)) {
      graph.setNode(table.table.name, { width: NODE_WIDTH, height: nodeHeight(table) });
    }
  }
  diagram.relations.forEach(({ table, referencedTable }, index) => {
    if (table.name !== referencedTable.name) {
      graph.setEdge(table.name, referencedTable.name, {}, String(index));
    }
  });
  layout(graph);
  const positions: Positions = {};
  for (const table of diagram.tables) {
    const node = related.has(table.table.name) ? graph.node(table.table.name) : undefined;
    // Dagre gives the center.
    if (node?.x !== undefined && node.y !== undefined) {
      positions[table.table.name] = {
        x: node.x - NODE_WIDTH / 2,
        y: node.y - nodeHeight(table) / 2,
      };
    }
  }
  const { left, bottom } = bottomOf(diagram, positions);
  grid(
    diagram.tables.filter((table) => !related.has(table.table.name)),
    left,
    bottom,
    positions,
  );
  return positions;
};

/**
 * Keeps where the user left each table. Tables new to the schema go in a grid
 * below the others; with nothing kept, the whole diagram is laid out again.
 */
export const placeTables = (diagram: SchemaDiagram, kept: Positions): Positions => {
  const positions: Positions = {};
  const fresh: DiagramTable[] = [];
  for (const table of diagram.tables) {
    const at = kept[table.table.name];
    if (at) positions[table.table.name] = at;
    else fresh.push(table);
  }
  if (fresh.length === diagram.tables.length) return autoLayout(diagram);
  const { left, bottom } = bottomOf(diagram, positions);
  grid(fresh, left, bottom, positions);
  return positions;
};

// Image export. Fixed colors, because the theme's own may not be understood by
// whatever opens the file. One scene is written as SVG or drawn on a canvas, so
// both images match without loading one into the other.
const palettes = {
  light: {
    background: "#ffffff",
    node: "#ffffff",
    header: "#f4f4f5",
    border: "#d4d4d8",
    divider: "#e4e4e7",
    text: "#18181b",
    muted: "#71717a",
    key: "#d97706",
    edge: "#a1a1aa",
  },
  dark: {
    background: "#09090b",
    node: "#18181b",
    header: "#27272a",
    border: "#3f3f46",
    divider: "#27272a",
    text: "#fafafa",
    muted: "#a1a1aa",
    key: "#fbbf24",
    edge: "#71717a",
  },
};

type Shape =
  | { kind: "path"; d: string; fill?: string; stroke?: string; width?: number }
  | { kind: "circle"; x: number; y: number; r: number; fill: string }
  | {
      kind: "text";
      x: number;
      y: number;
      text: string;
      size: number;
      fill: string;
      bold?: boolean;
      end?: boolean;
    };

/** What an image of the diagram draws, in order. */
export type Scene = { width: number; height: number; shapes: Shape[] };

const FONT = "ui-sans-serif, system-ui, -apple-system, 'Segoe UI', sans-serif";
const MARGIN = 32;

// Long names are cut, as on screen; text in an image does not clip by itself.
const cut = (text: string, max: number) =>
  text.length > max ? `${text.slice(0, max - 1)}…` : text;

const roundedRect = (x: number, y: number, w: number, h: number, r: number) =>
  `M${x + r},${y} H${x + w - r} A${r},${r} 0 0 1 ${x + w},${y + r} V${y + h - r} A${r},${r} 0 0 1 ${x + w - r},${y + h} H${x + r} A${r},${r} 0 0 1 ${x},${y + h - r} V${y + r} A${r},${r} 0 0 1 ${x + r},${y} Z`;

// The middle of the row of a column, or of the header if it has none.
const rowY = (table: DiagramTable, at: Point, column: string | undefined) => {
  const index = column ? table.columns.findIndex(({ name }) => name === column) : -1;
  return index < 0
    ? at.y + HEADER_HEIGHT / 2
    : at.y + HEADER_HEIGHT + index * ROW_HEIGHT + ROW_HEIGHT / 2;
};

/** Lays out an image of the diagram in the light or dark colors. */
export const toScene = (diagram: SchemaDiagram, positions: Positions, dark: boolean): Scene => {
  const colors = dark ? palettes.dark : palettes.light;
  const placed = diagram.tables.flatMap((table) => {
    const at = positions[table.table.name];
    return at ? [{ table, at }] : [];
  });
  const byName = new Map(placed.map((entry) => [entry.table.table.name, entry]));
  let minX = 0;
  let minY = 0;
  let maxX = 0;
  let maxY = 0;
  if (placed.length > 0) {
    minX = Math.min(...placed.map(({ at }) => at.x));
    minY = Math.min(...placed.map(({ at }) => at.y));
    maxX = Math.max(...placed.map(({ at }) => at.x + NODE_WIDTH));
    maxY = Math.max(...placed.map(({ table, at }) => at.y + nodeHeight(table)));
  }
  const dx = MARGIN - minX;
  const dy = MARGIN - minY;
  const shapes: Shape[] = [];

  for (const relation of diagram.relations) {
    const from = byName.get(relation.table.name);
    const to = byName.get(relation.referencedTable.name);
    if (!from || !to) continue;
    const y1 = rowY(from.table, from.at, relation.columns[0]) + dy;
    const y2 = rowY(to.table, to.at, relation.referencedColumns[0]) + dy;
    // Leaves on the side that faces the target, as on screen.
    const rightward = to.at.x >= from.at.x;
    const x1 = (rightward ? from.at.x + NODE_WIDTH : from.at.x) + dx;
    const x2 = (rightward ? to.at.x : to.at.x + NODE_WIDTH) + dx;
    const bend = Math.max(40, Math.abs(x2 - x1) / 2) * (rightward ? 1 : -1);
    shapes.push({
      kind: "path",
      d: `M${x1},${y1} C${x1 + bend},${y1} ${x2 - bend},${y2} ${x2},${y2}`,
      stroke: colors.edge,
      width: 1.25,
    });
    shapes.push({ kind: "circle", x: x2, y: y2, r: 3, fill: colors.edge });
  }

  const foreign = foreignColumns(diagram.relations);
  for (const { table, at } of placed) {
    const x = at.x + dx;
    const y = at.y + dy;
    const h = nodeHeight(table);
    const keys = foreign.get(table.table.name);
    shapes.push({
      kind: "path",
      d: roundedRect(x, y, NODE_WIDTH, h, 6),
      fill: colors.node,
      stroke: colors.border,
      width: 1,
    });
    shapes.push({
      kind: "path",
      d: `M${x},${y + HEADER_HEIGHT} V${y + 6} A6,6 0 0 1 ${x + 6},${y} H${x + NODE_WIDTH - 6} A6,6 0 0 1 ${x + NODE_WIDTH},${y + 6} V${y + HEADER_HEIGHT} Z`,
      fill: colors.header,
    });
    shapes.push({
      kind: "path",
      d: `M${x},${y + HEADER_HEIGHT} H${x + NODE_WIDTH}`,
      stroke: colors.border,
      width: 1,
    });
    const middle = y + HEADER_HEIGHT / 2 + 4.5;
    shapes.push({
      kind: "text",
      x: x + 10,
      y: middle,
      text: cut(table.table.name, table.kind === "view" ? 24 : 30),
      size: 13,
      fill: colors.text,
      bold: true,
    });
    if (table.kind === "view") {
      shapes.push({
        kind: "text",
        x: x + NODE_WIDTH - 10,
        y: middle,
        text: "view",
        size: 11,
        fill: colors.muted,
        end: true,
      });
    }
    table.columns.forEach((column, index) => {
      const top = y + HEADER_HEIGHT + index * ROW_HEIGHT;
      const baseline = top + ROW_HEIGHT / 2 + 4;
      if (index > 0) {
        shapes.push({
          kind: "path",
          d: `M${x + 1},${top} H${x + NODE_WIDTH - 1}`,
          stroke: colors.divider,
          width: 1,
        });
      }
      const marker = column.primaryKey ? "PK" : keys?.has(column.name) ? "FK" : null;
      if (marker) {
        shapes.push({
          kind: "text",
          x: x + 10,
          y: baseline,
          text: marker,
          size: 9,
          fill: colors.key,
          bold: true,
        });
      }
      shapes.push({
        kind: "text",
        x: x + 32,
        y: baseline,
        text: cut(column.name, 18),
        size: 12,
        fill: colors.text,
      });
      shapes.push({
        kind: "text",
        x: x + NODE_WIDTH - 10,
        y: baseline,
        text: cut(column.typeName, 14),
        size: 11,
        fill: colors.muted,
        end: true,
      });
    });
  }

  return {
    width: Math.ceil(maxX - minX + MARGIN * 2),
    height: Math.ceil(maxY - minY + MARGIN * 2),
    shapes: [
      {
        kind: "path",
        d: `M0,0 H${maxX - minX + MARGIN * 2} V${maxY - minY + MARGIN * 2} H0 Z`,
        fill: colors.background,
      },
      ...shapes,
    ],
  };
};

const escape = (text: string) =>
  text.replace(
    /[&<>"']/g,
    (char) =>
      ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[char] ?? char,
  );

/** The scene as a standalone SVG document. */
export const sceneToSvg = ({ width, height, shapes }: Scene) => {
  const body = shapes.map((shape) => {
    switch (shape.kind) {
      case "path":
        return `<path d="${shape.d}" fill="${shape.fill ?? "none"}"${shape.stroke ? ` stroke="${shape.stroke}" stroke-width="${shape.width ?? 1}"` : ""}/>`;
      case "circle":
        return `<circle cx="${shape.x}" cy="${shape.y}" r="${shape.r}" fill="${shape.fill}"/>`;
      case "text":
        return `<text x="${shape.x}" y="${shape.y}" font-size="${shape.size}"${shape.bold ? ' font-weight="600"' : ""}${shape.end ? ' text-anchor="end"' : ""} fill="${shape.fill}">${escape(shape.text)}</text>`;
    }
  });
  return `<svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}" viewBox="0 0 ${width} ${height}" font-family="${FONT}">${body.join("")}</svg>`;
};

// Large diagrams are scaled down so the canvas stays within what browsers draw.
const MAX_CANVAS_SIDE = 16_384;
const MAX_CANVAS_AREA = 120_000_000;

/** Draws the scene on a canvas, at up to twice its size for sharp text. */
export const sceneToPng = async ({ width, height, shapes }: Scene) => {
  const scale = Math.min(
    2,
    MAX_CANVAS_SIDE / width,
    MAX_CANVAS_SIDE / height,
    Math.sqrt(MAX_CANVAS_AREA / (width * height)),
  );
  const canvas = document.createElement("canvas");
  canvas.width = Math.max(1, Math.floor(width * scale));
  canvas.height = Math.max(1, Math.floor(height * scale));
  const context = canvas.getContext("2d");
  if (!context) throw new Error("the image could not be drawn");
  context.scale(scale, scale);
  for (const shape of shapes) {
    if (shape.kind === "path") {
      const path = new Path2D(shape.d);
      if (shape.fill) {
        context.fillStyle = shape.fill;
        // oxlint-disable-next-line unicorn/no-array-fill-with-reference-type -- a canvas, not an array
        context.fill(path);
      }
      if (shape.stroke) {
        context.strokeStyle = shape.stroke;
        context.lineWidth = shape.width ?? 1;
        context.stroke(path);
      }
    } else if (shape.kind === "circle") {
      context.beginPath();
      context.arc(shape.x, shape.y, shape.r, 0, Math.PI * 2);
      context.fillStyle = shape.fill;
      context.fill();
    } else {
      context.font = `${shape.bold ? "600 " : ""}${shape.size}px ${FONT}`;
      context.textAlign = shape.end ? "end" : "start";
      context.fillStyle = shape.fill;
      context.fillText(shape.text, shape.x, shape.y);
    }
  }
  const blob = await new Promise<Blob | null>((resolve) => canvas.toBlob(resolve, "image/png"));
  if (!blob) throw new Error("the image could not be encoded");
  return new Uint8Array(await blob.arrayBuffer());
};
