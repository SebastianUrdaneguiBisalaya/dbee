import type { Messages } from "../../../types";

/** El diagrama entidad-relación de un esquema. */
export const diagram: Messages["desktop"]["diagram"] = {
  open: "Diagrama",
  openHint: "Diagrama entidad-relación del esquema",
  label: (schema) => `Diagrama de ${schema}`,
  loading: "Leyendo el esquema",
  empty: "Este esquema no tiene tablas ni vistas.",
  truncated: (tables) =>
    `El esquema es demasiado grande para dibujarlo entero: se muestran sus primeras ${tables} tablas.`,
  stale: "Puede que el esquema haya cambiado.",
  refresh: "Actualizar",
  resetLayout: "Reordenar",
  export: "Exportar",
  exportSvg: "Exportar como SVG",
  exportPng: "Exportar como PNG",
  exported: "Diagrama exportado",
  exportFailed: "No se pudo exportar el diagrama",
  saveFailed: "No se pudo guardar la disposición del diagrama",
  view: "vista",
  primaryKey: "Clave primaria",
  foreignKey: "Clave foránea",
  tables: (count) => (count === 1 ? "1 tabla" : `${count} tablas`),
  relations: (count) => (count === 1 ? "1 relación" : `${count} relaciones`),
  controls: "Controles de zoom",
  minimap: "Vista general",
};
