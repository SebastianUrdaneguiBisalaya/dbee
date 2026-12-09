import type { Messages } from "../../../types";

/** La barra lateral de una base SQL: esquemas, tablas y su estructura. */
export const schema: Messages["desktop"]["schema"] = {
  useFailed: (name) => `No se pudo usar el esquema ${name}`,
  picker: {
    hint: "Esquema por defecto de los nombres sin calificar",
    label: "Esquema:",
    search: "Buscar esquemas…",
    empty: "No se encontró ningún esquema.",
  },
  sidebar: {
    title: "Base de datos",
    search: "Buscar…",
    searchLabel: "Buscar tablas y vistas",
    refresh: "Actualizar",
    system: "Esquemas del sistema",
  },
  tree: {
    notFound: "No se encontró nada.",
    empty: "No hay tablas ni vistas.",
    view: (name) => `${name} (vista)`,
  },
  structure: {
    title: "Estructura",
    loading: "Cargando estructura",
    columns: (count) => `Columnas (${count})`,
    indexes: (count) => `Índices (${count})`,
    relations: (count) => `Relaciones (${count})`,
    none: "Ninguno.",
    yes: "Sí",
    no: "No",
    primary: "Primaria",
    unique: "Único",
    partial: "Parcial",
    primaryShort: "primaria",
    uniqueShort: "único",
    outgoing: "Salientes",
    incoming: "Entrantes",
    headers: {
      name: "Nombre",
      type: "Tipo",
      nullable: "Admite nulos",
      default: "Por defecto",
      key: "Clave",
      columns: "Columnas",
      properties: "Propiedades",
      references: "Referencia",
      from: "Desde",
    },
  },
};
