import type { Field, RowChange, Value } from "../ipc";

type Values = Partial<Record<string, Value>>;

/** Edits not yet applied. Loaded rows are told apart by their position in the page. */
export type Pending = {
  updates: Partial<Record<number, Values>>;
  deletes: number[];
  inserts: { id: string; values: Values }[];
};

export const noChanges: Pending = { updates: {}, deletes: [], inserts: [] };

export const countChanges = ({ updates, deletes, inserts }: Pending) => {
  const updated = Object.keys(updates).filter((row) => !deletes.includes(Number(row)));
  return updated.length + deletes.length + inserts.length;
};

const fields = (values: Values): Field[] =>
  Object.entries(values).flatMap(([column, value]) => (value ? [{ column, value }] : []));

/**
 * The changes to send, with the loaded values that identify each row. Deletes go
 * first and inserts last, so freed unique values can be used again.
 */
export const toRowChanges = (
  { updates, deletes, inserts }: Pending,
  columns: string[],
  rows: Value[][],
  key: string[],
): RowChange[] => {
  const loaded = (row: number, names: string[]): Field[] =>
    names.flatMap((column) => {
      const value = rows[row]?.[columns.indexOf(column)];
      return value ? [{ column, value }] : [];
    });
  const others = columns.filter((column) => !key.includes(column));

  return [
    ...deletes.map((row): RowChange => {
      return { type: "delete", key: loaded(row, key), original: loaded(row, others) };
    }),
    ...Object.entries(updates).flatMap(([index, values]): RowChange[] => {
      const row = Number(index);
      if (!values || deletes.includes(row)) return [];
      return [
        {
          type: "update",
          key: loaded(row, key),
          original: loaded(row, Object.keys(values)),
          values: fields(values),
        },
      ];
    }),
    ...inserts.map(({ values }): RowChange => {
      return { type: "insert", values: fields(values) };
    }),
  ];
};
