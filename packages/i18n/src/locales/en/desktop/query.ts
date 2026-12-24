/** The SQL editor of a tab, its transaction and the rows of a statement. */
export const query = {
  placeholder: "Write SQL…",
  run: "Run",
  runHint: "Run the selection or everything",
  parameters: {
    title: "Values of the parameters",
    description: "They are sent apart from the SQL, as text the database converts.",
  },
  save: {
    label: "Save",
    hint: "Save the SQL under a name, to open it again from the palette",
    name: "Name",
    replaces: "A saved query with this name is replaced.",
    replace: "Replace",
    saved: (name: string) => `Saved ${name}`,
  },
  begin: "Begin",
  commit: "Commit",
  rollback: "Rollback",
  transaction: {
    active: "In transaction",
    failed: "Transaction failed",
  },
  timeout: "Statement timeout",
  noLimit: "No limit",
  connectionTimeout: (limit: string) => `${limit} (connection)`,
  split: {
    label: "Layout",
    editor: "Editor only",
    both: "Editor and rows",
    results: "Rows only",
  },
  statementRows: "Rows of the statement",
  back: (table: string) => `Back to ${table}`,
  confirmTitle: "Run this statement?",
  destroys: {
    delete: "It removes rows.",
    drop: "It removes a table or another object.",
    truncate: "It empties a table.",
    update: "It updates the rows that match its WHERE.",
    updateAll: "It updates every row, because it has no WHERE.",
    alterDrop: "It removes part of an object.",
    replace: "It replaces existing rows.",
    script: "It has several statements, which are not checked one by one.",
    server: "It affects the server.",
  },
  affects: {
    rows: (count: number, formatted: string) =>
      `It will affect ${formatted} ${count === 1 ? "row" : "rows"}.`,
    unknown: "The number of rows it will affect could not be obtained.",
    changed: "The number changed since you were asked, so nothing was applied.",
  },
  script: {
    label: "Statements of the script",
    confirmTitle: "Run this script?",
    confirmBody: (count: number) =>
      count === 1
        ? "One of its statements destroys or replaces data:"
        : `${count} of its statements destroy or replace data:`,
    stops: "It stops at the first error. What ran outside a transaction is not undone.",
    progress: (done: number, total: number) => `${done} of ${total} statements ran`,
    failed: (position: number, total: number) => `Statement ${position} of ${total} failed`,
    ranBefore: (count: number) =>
      count === 0
        ? "None ran before it."
        : count === 1
          ? "The one before it ran."
          : `The ${count} before it ran.`,
    notRun: (count: number) =>
      count === 1 ? "The one after it did not run." : `The ${count} after it did not run.`,
    transaction: {
      idle: "No transaction is open, so there is nothing left to commit or roll back.",
      active: "A transaction is still open: commit it to keep its changes, or roll it back.",
      failed: "The transaction failed and can only be rolled back.",
    },
    status: {
      done: "Ran",
      running: "Running",
      failed: "Failed",
      waiting: "Waiting",
      skipped: "Not run",
    },
    affected: (count: number, formatted: string) => `${formatted} ${count === 1 ? "row" : "rows"}`,
    shown: "Rows shown",
  },
};
