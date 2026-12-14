import type { Messages } from "../../../types";

/** El editor SQL de una pestaña, su transacción y las filas de una sentencia. */
export const query: Messages["desktop"]["query"] = {
  placeholder: "Escribe SQL…",
  run: "Ejecutar",
  runHint: "Ejecutar la selección o todo",
  parameters: {
    title: "Valores de los parámetros",
    description: "Se envían aparte del SQL, como texto que la base de datos convierte.",
  },
  save: {
    label: "Guardar",
    hint: "Guardar el SQL con un nombre, para abrirlo de nuevo desde la paleta",
    name: "Nombre",
    replaces: "Se reemplaza la consulta guardada con este nombre.",
    replace: "Reemplazar",
    saved: (name) => `${name} guardada`,
  },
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
    update: "Actualiza las filas que cumplen su WHERE.",
    updateAll: "Actualiza todas las filas, porque no tiene WHERE.",
    alterDrop: "Elimina parte de un objeto.",
    replace: "Reemplaza filas existentes.",
    script: "Tiene varias sentencias, que no se revisan una a una.",
    server: "Afecta al servidor.",
    external: "Accede a archivos, bases de datos o extensiones fuera de esta.",
  },
  affects: {
    rows: (count, formatted) => `Afectará ${formatted} ${count === 1 ? "fila" : "filas"}.`,
    unknown: "No se pudo obtener el número de filas que afectará.",
    changed: "El número cambió desde que se te preguntó, así que no se aplicó nada.",
  },
};
