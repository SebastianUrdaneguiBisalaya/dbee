import { useHotkeyAction } from "@usehotkeys/react";
import {
  Background,
  BackgroundVariant,
  Controls,
  MiniMap,
  ReactFlow,
  ReactFlowProvider,
  type Edge,
  type OnNodeDrag,
  type OnNodesChange,
} from "@xyflow/react";
import { ChevronDown, Download, LayoutGrid, RefreshCw, TriangleAlert } from "lucide-react";
import { useCallback, useEffect, useMemo, useState } from "react";

import { handleId, TableNodeView, type TableNode } from "#components/diagram/node";
import { dialogOpen } from "#lib/actions";
import { foreignColumns, sceneToPng, sceneToSvg, toScene, type Positions } from "#lib/diagram";
import { errorMessage } from "#lib/errors";
import { Button } from "@dbee/ui/components/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@dbee/ui/components/dropdown-menu";
import { Empty, EmptyContent, EmptyDescription, EmptyHeader } from "@dbee/ui/components/empty";
import { toast } from "@dbee/ui/components/sonner";
import { Spinner } from "@dbee/ui/components/spinner";

import {
  cancelOperation,
  saveDiagramImage,
  type DiagramTable,
  type SchemaDiagram,
} from "../../ipc";
import { useConnections } from "../../stores/connections";
import {
  diagramKey,
  loadDiagram,
  moveTables,
  resetLayout,
  useDiagrams,
} from "../../stores/diagram";
import { useMessages } from "../../stores/locale";
import type { Tab } from "../../stores/tabs";
import { useTheme } from "../../stores/theme";

import "@xyflow/react/style.css";
import "./diagram.css";

const nodeTypes = { table: TableNodeView };

const buildNodes = (
  diagram: SchemaDiagram,
  positions: Positions,
  selected: ReadonlySet<string>,
): TableNode[] => {
  const foreign = foreignColumns(diagram.relations);
  const none = new Set<string>();
  return diagram.tables.map((table) => ({
    id: table.table.name,
    type: "table",
    position: positions[table.table.name] ?? { x: 0, y: 0 },
    data: { table, foreign: foreign.get(table.table.name) ?? none },
    selected: selected.has(table.table.name),
  }));
};

// An edge meets the column it names, or the header when there is none.
const columnOf = (table: DiagramTable | undefined, column: string | undefined) =>
  table?.columns.some(({ name }) => name === column)
    ? (column ?? "")
    : (table?.columns[0]?.name ?? "");

/** Leaves on the side that faces the other table, so edges do not loop around. */
const buildEdges = (
  diagram: SchemaDiagram,
  positions: Positions,
  selected: ReadonlySet<string>,
): Edge[] => {
  const byName = new Map(diagram.tables.map((table) => [table.table.name, table]));
  return diagram.relations.flatMap((relation, index) => {
    const from = relation.table.name;
    const to = relation.referencedTable.name;
    const fromAt = positions[from];
    const toAt = positions[to];
    if (!fromAt || !toAt) return [];
    const self = from === to;
    const rightward = self || toAt.x >= fromAt.x;
    const highlighted = selected.has(from) || selected.has(to);
    return [
      {
        id: String(index),
        source: from,
        target: to,
        sourceHandle: handleId(
          "source",
          rightward ? "right" : "left",
          columnOf(byName.get(from), relation.columns[0]),
        ),
        targetHandle: handleId(
          "target",
          self ? "right" : rightward ? "left" : "right",
          columnOf(byName.get(to), relation.referencedColumns[0]),
        ),
        type: "smoothstep",
        selectable: false,
        focusable: false,
        className: highlighted ? "dbee-edge-highlight" : undefined,
        zIndex: highlighted ? 1 : 0,
        ariaLabel: `${from} (${relation.columns.join(", ")}) → ${to} (${relation.referencedColumns.join(", ")})`,
      },
    ];
  });
};

// Whether the nodes already stand where `positions` puts them.
const placedAt = (nodes: TableNode[], diagram: SchemaDiagram, positions: Positions) =>
  nodes.length === diagram.tables.length &&
  nodes.every((node, index) => {
    const at = positions[node.id];
    return (
      node.data.table === diagram.tables[index] &&
      at?.x === node.position.x &&
      at.y === node.position.y
    );
  });

const selectedOf = (nodes: TableNode[]) =>
  new Set(nodes.filter((node) => node.selected).map((node) => node.id));

function Canvas({
  diagram,
  positions,
  onMove,
}: {
  diagram: SchemaDiagram;
  positions: Positions;
  onMove: (moved: Positions) => void;
}) {
  const theme = useTheme((state) => state.theme);
  const t = useMessages().diagram;
  const [nodes, setNodes] = useState(() => buildNodes(diagram, positions, new Set()));
  const [synced, setSynced] = useState({ diagram, positions });

  // Takes positions from outside, as after a refresh or a reset; those the user
  // just dropped are already here.
  if (synced.diagram !== diagram || synced.positions !== positions) {
    setSynced({ diagram, positions });
    if (!placedAt(nodes, diagram, positions)) {
      setNodes(buildNodes(diagram, positions, selectedOf(nodes)));
    }
  }

  // Moves with the keyboard; a drag is saved once, when the tables are dropped.
  const onNodesChange: OnNodesChange<TableNode> = useCallback(
    (changes) => {
      setNodes((current) => changes.applyTo(current));
      const moved: Positions = {};
      for (const change of changes.getByType("position")) {
        if (change.position && change.dragging !== true) moved[change.id] = change.position;
      }
      if (Object.keys(moved).length > 0) onMove(moved);
    },
    [onMove],
  );

  const onNodeDragStop: OnNodeDrag<TableNode> = useCallback(
    (_event, _node, dropped) =>
      onMove(Object.fromEntries(dropped.map((node) => [node.id, { ...node.position }]))),
    [onMove],
  );

  // Edges change sides when a table is dropped, and stand out with a selection.
  const selectedKey = [...selectedOf(nodes)].join("\u0000");
  const edges = useMemo(
    () => buildEdges(diagram, positions, new Set(selectedKey ? selectedKey.split("\u0000") : [])),
    [diagram, positions, selectedKey],
  );

  return (
    <ReactFlow<TableNode>
      className="dbee-diagram"
      nodes={nodes}
      edges={edges}
      nodeTypes={nodeTypes}
      onNodesChange={onNodesChange}
      onNodeDragStop={onNodeDragStop}
      nodesConnectable={false}
      edgesFocusable={false}
      deleteKeyCode={null}
      onlyRenderVisibleElements
      fitView
      fitViewOptions={{ padding: 0.15, maxZoom: 1 }}
      minZoom={0.05}
      maxZoom={2}
      forceColorMode={theme ?? undefined}
      ariaLabelConfig={{ "minimap.ariaLabel": t.minimap, "controls.ariaLabel": t.controls }}
    >
      <Background variant={BackgroundVariant.Dots} gap={20} size={1} />
      <Controls showInteractive={false} position="bottom-left" />
      <MiniMap pannable zoomable position="bottom-right" nodeBorderRadius={4} />
    </ReactFlow>
  );
}

/** The entity-relationship diagram of a schema, filling the content area. */
export function DiagramView({ tab }: { tab: Tab }) {
  const { connection } = tab;
  const schema = tab.diagram?.schema ?? null;
  const session = useConnections((state) => {
    const link = state.links[connection];
    return link?.status === "connected" ? link.session : null;
  });
  const load = useDiagrams((state) => state.diagrams[diagramKey(connection, schema)]);
  const messages = useMessages();
  const t = messages.diagram;
  const cancel = messages.common.cancel;
  const [exporting, setExporting] = useState(false);

  useEffect(() => {
    if (session) void loadDiagram(connection, session, schema);
  }, [connection, session, schema]);

  const ready = load?.status === "ready" ? load : load?.status === "loading" ? load.previous : null;
  const loading = load?.status === "loading" ? load : null;

  const refresh = () => {
    if (session) void loadDiagram(connection, session, schema, true);
  };
  useHotkeyAction("reload", refresh, {
    enabled: () => !dialogOpen(),
    preventDefault: true,
    priority: 1,
  });

  const onMove = useCallback(
    (moved: Positions) => moveTables(connection, schema, moved),
    [connection, schema],
  );

  const exportAs = async (format: "svg" | "png") => {
    if (!ready) return;
    setExporting(true);
    try {
      const scene = toScene(
        ready.diagram,
        ready.positions,
        document.documentElement.classList.contains("dark"),
      );
      const bytes =
        format === "svg" ? new TextEncoder().encode(sceneToSvg(scene)) : await sceneToPng(scene);
      if (await saveDiagramImage(format, bytes)) toast.success(t.exported);
    } catch (error) {
      toast.error(t.exportFailed, { description: errorMessage(error) });
    } finally {
      setExporting(false);
    }
  };

  const title = ready?.diagram.schema ?? schema;

  return (
    <section aria-label={title ? t.label(title) : t.open} className="flex min-h-0 flex-1 flex-col">
      <div className="flex shrink-0 items-center gap-2 border-b px-3 py-1">
        <h1 className="truncate text-sm font-medium">{title ? t.label(title) : t.open}</h1>
        {ready && (
          <span className="truncate text-xs text-muted-foreground">
            {t.tables(ready.diagram.tables.length)} · {t.relations(ready.diagram.relations.length)}
          </span>
        )}
        <span className="mr-auto" />
        {ready?.stale && !loading && (
          <span className="flex items-center gap-1 text-xs text-muted-foreground">
            <TriangleAlert aria-hidden className="size-3.5" />
            {t.stale}
          </span>
        )}
        <Button
          variant="ghost"
          size="sm"
          disabled={!ready || loading !== null}
          onClick={() => void resetLayout(connection, schema)}
        >
          <LayoutGrid data-icon="inline-start" />
          {t.resetLayout}
        </Button>
        <DropdownMenu>
          <DropdownMenuTrigger
            render={<Button variant="ghost" size="sm" disabled={!ready || exporting} />}
          >
            {exporting ? (
              <Spinner data-icon="inline-start" />
            ) : (
              <Download data-icon="inline-start" />
            )}
            {t.export}
            <ChevronDown data-icon="inline-end" />
          </DropdownMenuTrigger>
          <DropdownMenuContent>
            <DropdownMenuItem onClick={() => void exportAs("svg")}>{t.exportSvg}</DropdownMenuItem>
            <DropdownMenuItem onClick={() => void exportAs("png")}>{t.exportPng}</DropdownMenuItem>
          </DropdownMenuContent>
        </DropdownMenu>
        <Button
          variant={ready?.stale ? "outline" : "ghost"}
          size="icon-sm"
          aria-label={t.refresh}
          title={t.refresh}
          disabled={!session || loading !== null}
          onClick={refresh}
        >
          {loading && ready ? <Spinner /> : <RefreshCw />}
        </Button>
      </div>
      {ready?.diagram.truncated && (
        <p className="border-b px-3 py-1 text-xs text-muted-foreground">
          {t.truncated(ready.diagram.tables.length)}
        </p>
      )}
      <div className="relative min-h-0 flex-1">
        {ready && ready.diagram.tables.length > 0 ? (
          <ReactFlowProvider>
            <Canvas diagram={ready.diagram} positions={ready.positions} onMove={onMove} />
          </ReactFlowProvider>
        ) : (
          <Empty>
            <EmptyHeader>
              {loading ? (
                <Spinner aria-label={t.loading} />
              ) : (
                <EmptyDescription className="select-text">
                  {load?.status === "failed" ? load.message : ready ? t.empty : null}
                </EmptyDescription>
              )}
            </EmptyHeader>
            {loading ? (
              <EmptyContent>
                <Button
                  variant="outline"
                  size="sm"
                  onClick={() => void cancelOperation(loading.operation)}
                >
                  {cancel}
                </Button>
              </EmptyContent>
            ) : (
              load?.status === "failed" && (
                <EmptyContent>
                  <Button onClick={refresh}>{t.refresh}</Button>
                </EmptyContent>
              )
            )}
          </Empty>
        )}
      </div>
    </section>
  );
}
