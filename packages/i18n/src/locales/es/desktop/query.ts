import type { Messages } from "../../../types";

/** El editor SQL de una pestaña, su transacción y las filas de una sentencia. */
export const query: Messages["desktop"]["query"] = {
  placeholder: "Escribe SQL…",
  run: "Ejecutar",
  runHint: "Ejecutar la selección o todo",
  begin: "Iniciar",
  commit: "Confirmar",
  rollback: "Revertir",
  transaction: {
    active: "En transacción",
    failed: "Transacción fallida",
  },
  timeout: "Tiempo límite de la sentencia",
  noLimit: "Sin límite",
  connectionTimeout: (limit) => `${limit} (conexión)`,
  split: {
    label: "Distribución",
    editor: "Solo el editor",
    both: "Editor y filas",
    results: "Solo las filas",
  },
  statementRows: "Filas de la sentencia",
  back: (table) => `Volver a ${table}`,
  confirmTitle: "¿Ejecutar esta sentencia?",
  destroys: {
    delete: "Elimina filas.",
    drop: "Elimina una tabla u otro objeto.",
    truncate: "Vacía una tabla.",
    updateAll: "Actualiza todas las filas, porque no tiene WHERE.",
    alterDrop: "Elimina parte de un objeto.",
    replace: "Reemplaza filas existentes.",
    script: "Tiene varias sentencias, que no se revisan una a una.",
    server: "Afecta al servidor.",
  },
};
