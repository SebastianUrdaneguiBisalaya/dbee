import type { ReactNode } from "react";

import { EditDescription, type DescriptionTarget } from "#components/schema/description";
import { Spinner } from "#components/spinner";
import { Badge } from "@dbee/ui/components/badge";
import { Button } from "@dbee/ui/components/button";
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@dbee/ui/components/table";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@dbee/ui/components/tabs";

import { cancelOperation, type TableRef } from "../../ipc";
import { useMessages } from "../../stores/locale";
import type { Details, Load } from "../../stores/tabs";

export const fullName = ({ schema, name }: TableRef) => (schema ? `${schema}.${name}` : name);

type GridRow = { key: string; cells: ReactNode[] };

function Grid({ headers, rows }: { headers: string[]; rows: GridRow[] }) {
  const t = useMessages().schema.structure;
  if (rows.length === 0) return <p className="p-3 text-sm text-muted-foreground">{t.none}</p>;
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

/** A description and, if it can change, the button that edits it. */
function Description({
  text,
  column,
  target,
}: {
  text: string | null;
  column?: string;
  target: DescriptionTarget | null;
}) {
  return (
    <div className="flex items-start gap-1">
      {target && <EditDescription target={target} column={column} description={text} />}
      {text && <span className="py-0.5 break-words whitespace-pre-wrap select-text">{text}</span>}
    </div>
  );
}

function StructureTabs({
  details,
  target,
}: {
  details: Details;
  target: DescriptionTarget | null;
}) {
  const { comment, columns, indexes, foreignKeys, referencingKeys } = details;
  const messages = useMessages().schema;
  const t = messages.structure;
  const h = t.headers;
  return (
    <>
      {(comment || target) && (
        <div className="flex max-h-24 shrink-0 items-start gap-1 overflow-auto px-3 pt-2 text-sm">
          <Description text={comment} target={target} />
          {!comment && (
            <span className="py-0.5 text-muted-foreground">{messages.description.none}</span>
          )}
        </div>
      )}
      <Tabs defaultValue="columns" className="min-h-0 flex-1 px-3 pt-2">
        <TabsList>
          <TabsTrigger value="columns">{t.columns(columns.length)}</TabsTrigger>
          <TabsTrigger value="indexes">{t.indexes(indexes.length)}</TabsTrigger>
          <TabsTrigger value="relations">
            {t.relations(foreignKeys.length + referencingKeys.length)}
          </TabsTrigger>
        </TabsList>
        <TabsContent value="columns" className="min-h-0 overflow-auto">
          <Grid
            headers={[h.name, h.type, h.nullable, h.default, h.key, h.description]}
            rows={columns.map((column) => ({
              key: column.name,
              cells: [
                column.name,
                column.typeName,
                column.nullable ? t.yes : t.no,
                column.default,
                column.primaryKeyPosition !== null && <Badge variant="outline">{t.primary}</Badge>,
                <div key="description" className="max-w-md min-w-40">
                  <Description text={column.comment} column={column.name} target={target} />
                </div>,
              ],
            }))}
          />
        </TabsContent>
        <TabsContent value="indexes" className="min-h-0 overflow-auto">
          <Grid
            headers={[h.name, h.columns, h.properties]}
            rows={indexes.map((index) => ({
              key: index.name,
              cells: [
                index.name,
                index.columns.join(", "),
                [index.primary && t.primary, index.unique && t.unique, index.partial && t.partial]
                  .filter(Boolean)
                  .join(", "),
              ],
            }))}
          />
        </TabsContent>
        <TabsContent value="relations" className="min-h-0 overflow-auto">
          <h2 className="px-2 py-2 text-sm font-medium">{t.outgoing}</h2>
          <Grid
            headers={[h.name, h.columns, h.references]}
            rows={foreignKeys.map((key) => ({
              key: JSON.stringify(key),
              cells: [
                key.name,
                key.columns.join(", "),
                `${fullName(key.referencedTable)} (${key.referencedColumns.join(", ")})`,
              ],
            }))}
          />
          <h2 className="px-2 pt-6 pb-2 text-sm font-medium">{t.incoming}</h2>
          <Grid
            headers={[h.name, h.from, h.references]}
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
    </>
  );
}

/** Description, columns, indexes and relations of a table. */
export function Structure({
  structure,
  retry,
  target = null,
}: {
  structure: Load<Details>;
  retry: () => void;
  /** Where to save the descriptions, or null if they cannot change. */
  target?: DescriptionTarget | null;
}) {
  const t = useMessages().common;
  if (structure.status === "ready") {
    return <StructureTabs details={structure.data} target={target} />;
  }
  return (
    <div className="flex flex-col items-start gap-2 p-3 text-sm text-muted-foreground">
      {structure.status === "loading" ? (
        <>
          <Spinner />
          <Button
            variant="outline"
            size="sm"
            onClick={() => void cancelOperation(structure.operation)}
          >
            {t.cancel}
          </Button>
        </>
      ) : (
        <>
          <p className="select-text">{structure.message}</p>
          <Button size="sm" onClick={retry}>
            {t.retry}
          </Button>
        </>
      )}
    </div>
  );
}
