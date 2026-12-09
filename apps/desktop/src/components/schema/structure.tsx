import type { ReactNode } from "react";

import { Badge } from "@dbee/ui/components/badge";
import { Button } from "@dbee/ui/components/button";
import { Spinner } from "@dbee/ui/components/spinner";
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@dbee/ui/components/table";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@dbee/ui/components/tabs";

import { cancelOperation, type ConnectionId, type TableRef } from "../../ipc";
import { useSchema, type Details, type Explorer } from "../../stores/schema";

const fullName = ({ schema, name }: TableRef) => (schema ? `${schema}.${name}` : name);

type GridRow = { key: string; cells: ReactNode[] };

function Grid({ headers, rows }: { headers: string[]; rows: GridRow[] }) {
  if (rows.length === 0) return <p className="p-3 text-sm text-muted-foreground">None.</p>;
  return (
    <Table className="select-text">
      <TableHeader>
        <TableRow>
          {headers.map((header) => (
            <TableHead key={header}>{header}</TableHead>
          ))}
        </TableRow>
      </TableHeader>
      <TableBody>
        {rows.map(({ key, cells }) => (
          <TableRow key={key}>
            {cells.map((cell, column) => (
              <TableCell key={headers[column]}>{cell}</TableCell>
            ))}
          </TableRow>
        ))}
      </TableBody>
    </Table>
  );
}

function StructureTabs({ columns, indexes, foreignKeys, referencingKeys }: Details) {
  return (
    <Tabs defaultValue="columns" className="min-h-0 flex-1 px-3 pt-2">
      <TabsList>
        <TabsTrigger value="columns">Columns ({columns.length})</TabsTrigger>
        <TabsTrigger value="indexes">Indexes ({indexes.length})</TabsTrigger>
        <TabsTrigger value="relations">
          Relations ({foreignKeys.length + referencingKeys.length})
        </TabsTrigger>
      </TabsList>
      <TabsContent value="columns" className="min-h-0 overflow-auto">
        <Grid
          headers={["Name", "Type", "Nullable", "Default", "Key"]}
          rows={columns.map((column) => ({
            key: column.name,
            cells: [
              column.name,
              column.typeName,
              column.nullable ? "Yes" : "No",
              column.default,
              column.primaryKeyPosition !== null && <Badge variant="outline">Primary</Badge>,
            ],
          }))}
        />
      </TabsContent>
      <TabsContent value="indexes" className="min-h-0 overflow-auto">
        <Grid
          headers={["Name", "Columns", "Properties"]}
          rows={indexes.map((index) => ({
            key: index.name,
            cells: [
              index.name,
              index.columns.join(", "),
              [index.primary && "Primary", index.unique && "Unique", index.partial && "Partial"]
                .filter(Boolean)
                .join(", "),
            ],
          }))}
        />
      </TabsContent>
      <TabsContent value="relations" className="min-h-0 overflow-auto">
        <h2 className="px-2 py-2 text-sm font-medium">Outgoing</h2>
        <Grid
          headers={["Name", "Columns", "References"]}
          rows={foreignKeys.map((key) => ({
            key: JSON.stringify(key),
            cells: [
              key.name,
              key.columns.join(", "),
              `${fullName(key.referencedTable)} (${key.referencedColumns.join(", ")})`,
            ],
          }))}
        />
        <h2 className="px-2 pt-6 pb-2 text-sm font-medium">Incoming</h2>
        <Grid
          headers={["Name", "From", "References"]}
          rows={referencingKeys.map((key) => ({
            key: JSON.stringify(key),
            cells: [
              key.name,
              `${fullName(key.table)} (${key.columns.join(", ")})`,
              key.referencedColumns.join(", "),
            ],
          }))}
        />
      </TabsContent>
    </Tabs>
  );
}

/** Columns, indexes and relations of the selected table. */
export function Structure({
  id,
  table,
  structure,
}: {
  id: ConnectionId;
  table: TableRef;
  structure: NonNullable<Explorer["structure"]>;
}) {
  return (
    <section aria-label="Structure" className="flex min-h-0 flex-1 flex-col">
      <h1 className="truncate border-b px-3 py-2 text-sm font-medium select-text">
        {fullName(table)}
      </h1>
      {structure.status === "ready" ? (
        // A new table starts on its columns.
        <StructureTabs key={fullName(table)} {...structure.data} />
      ) : (
        <div className="flex flex-col items-start gap-2 p-3 text-sm text-muted-foreground">
          {structure.status === "loading" ? (
            <>
              <Spinner />
              <Button
                variant="outline"
                size="sm"
                onClick={() => void cancelOperation(structure.operation)}
              >
                Cancel
              </Button>
            </>
          ) : (
            <>
              <p className="select-text">{structure.message}</p>
              <Button size="sm" onClick={() => void useSchema.getState().select(id, table)}>
                Retry
              </Button>
            </>
          )}
        </div>
      )}
    </section>
  );
}
