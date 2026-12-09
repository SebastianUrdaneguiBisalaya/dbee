import type { Column, Filter, ForeignKey, ReferencingKey, TableRef, Value } from "../ipc";

/** A way from a row to the rows of another table that it is related to. */
export type Link = { table: TableRef; filters: Filter[] };

/** The foreign keys of a table and the keys of other tables that point at it. */
export type Relations = { outgoing: ForeignKey[]; incoming: ReferencingKey[] };

/**
 * Filters that match `to` against the values of `from` in a row, or null when
 * one of them is missing or NULL, since NULL references no row.
 */
const match = (columns: Column[], row: Value[], from: string[], to: string[]) => {
  const filters: Filter[] = [];
  for (const [position, source] of from.entries()) {
    const target = to[position];
    const value = row[columns.findIndex(({ name }) => name === source)];
    if (target === undefined || !value || value.type === "null" || value.type === "bytes") {
      return null;
    }
    // As text, like a typed filter: the database converts it to the column's type.
    filters.push({
      column: target,
      condition: { operator: "equals", operand: { type: "text", value: String(value.value) } },
    });
  }
  return filters.length > 0 ? filters : null;
};

/** The foreign key a column belongs to, if any. */
export const foreignKeyOf = (relations: Relations, column: string) =>
  relations.outgoing.find((key) => key.columns.includes(column));

/** The row a foreign key of this row points at. */
export const referenced = (key: ForeignKey, columns: Column[], row: Value[]): Link | null => {
  const filters = match(columns, row, key.columns, key.referencedColumns);
  return filters && { table: key.referencedTable, filters };
};

/** The rows of another table whose key points at this row. */
export const referencing = (key: ReferencingKey, columns: Column[], row: Value[]): Link | null => {
  const filters = match(columns, row, key.referencedColumns, key.columns);
  return filters && { table: key.table, filters };
};
