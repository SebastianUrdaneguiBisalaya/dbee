import type { Messages } from "../../../types";

/** Pestañas de una conexión SQL: la barra, las filas de una tabla y sus cambios. */
export const tabs: Messages["desktop"]["tabs"] = {
  queryTitle: (number) => `Consulta ${number}`,
  unapplied: "Tienes cambios sin aplicar",
  unappliedAction: "Aplícalos o descártalos para realizar esta acción.",
  discardChanges: "Descartar cambios",
  bar: {
    label: "Pestañas",
    unsaved: "tiene cambios sin guardar",
    close: (name) => `Cerrar ${name}`,
  },
  failure: {
    title: "No se pudo mostrar esta vista",
    description: "El resto de la aplicación sigue funcionando.",
  },
  view: {
    label: "Vista",
    data: "Datos",
    structure: "Estructura",
    addRow: "Añadir fila",
    refresh: "Actualizar",
    noKey: "Sin clave primaria ni índice único, solo se pueden añadir filas.",
  },
  grid: {
    rowNumber: "Número de fila",
    sortHint: (column) => `${column}. Mayús para ordenar por varias.`,
    keepRow: "Conservar fila",
    deleteRow: "Eliminar fila",
    openReferenced: (table) => `Abrir la fila referenciada de ${table}`,
    referencedBy: "Filas que hacen referencia a esta",
  },
  cell: {
    editor: "Valor. Intro para guardar, Mayús e Intro para una nueva línea.",
    loadFile: "Cargar un archivo",
    file: "Archivo",
    setNull: "Poner NULL",
  },
  changes: {
    pending: (count) => `${count} ${count === 1 ? "cambio pendiente" : "cambios pendientes"}`,
    preview: "Ver SQL",
    discard: "Descartar",
    commit: "Confirmar",
    rows: {
      insert: (count, formatted) =>
        `${formatted} ${count === 1 ? "fila se insertará" : "filas se insertarán"}`,
      update: (count, formatted) =>
        `${formatted} ${count === 1 ? "fila se actualizará" : "filas se actualizarán"}`,
      delete: (count, formatted) =>
        `${formatted} ${count === 1 ? "fila se eliminará" : "filas se eliminarán"}`,
    },
    oneRow:
      "Cada actualización o eliminación debe afectar exactamente una fila. Si no, no se aplica nada.",
  },
  discard: {
    title: "¿Descartar el trabajo sin guardar?",
    body: "Los cambios pendientes y las transacciones abiertas no están guardados en la base de datos y se perderán.",
    confirm: "Descartar",
  },
  filters: {
    add: "Añadir filtro",
    column: "Columna",
    operator: "Operador",
    value: "Valor",
    values: "Valores separados por comas",
    remove: (filter) => `Quitar filtro ${filter}`,
    match: "Coincidencia",
    matchAll: "Cumplir todos",
    matchAny: "alguno",
    operators: {
      equals: "=",
      notEquals: "≠",
      lessThan: "<",
      lessOrEqual: "≤",
      greaterThan: ">",
      greaterOrEqual: "≥",
      contains: "contiene",
      startsWith: "empieza por",
      endsWith: "termina en",
      in: "en",
      isNull: "es nulo",
      isNotNull: "no es nulo",
    },
  },
  sort: {
    label: "Ordenar",
    by: "Ordenar por",
    ascending: "Ascendente",
    descending: "Descendente",
    clear: "Quitar orden",
  },
  export: {
    label: "Exportar",
    download: (format) => `Descargar ${format}`,
    busy: "Espera a que termine la exportación o cancélala.",
    fileName: "consulta",
    exported: (count) => `${count} ${count === 1 ? "fila exportada" : "filas exportadas"}`,
  },
  import: {
    button: "Importar CSV",
    title: (table) => `Importar en ${table}`,
    header: "La primera línea tiene los nombres",
    skip: "No importar",
    field: (number) => `Campo ${number}`,
    column: (field) => `Columna para ${field}`,
    confirm: "Importar",
    imported: (count) => `${count} ${count === 1 ? "fila importada" : "filas importadas"}`,
    unapplied: "Aplícalos o descártalos antes de importar.",
  },
};
