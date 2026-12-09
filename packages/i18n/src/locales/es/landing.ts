import type { Messages } from "../../types";

/** Spanish copy of the landing page. */
export const landing: Messages["landing"] = {
  meta: {
    title: "dbee: un cliente de bases de datos minimalista",
    description:
      "Un cliente de escritorio minimalista, rápido y local para PostgreSQL, SQLite y Redis.",
  },
  nav: {
    anatomy: "anatomía",
    window: "la ventana",
    limits: "límites",
    github: "github",
    download: "Descargar",
    language: "Idioma",
  },
  hero: {
    title: "Primero, la query.",
    subtitle: "Todo lo demás, después.",
    lead: "Un cliente de escritorio minimalista para PostgreSQL, SQLite y Redis. Local primero, con núcleo en Rust.",
    download: "Descargar dbee",
    source: "Ver el código",
  },
  anatomy: {
    label: "ANATOMÍA DE UNA QUERY",
    title: "Cinco pasos. Cada uno hecho para que no te haga daño.",
    steps: [
      {
        title: "Conectar",
        body: "Las contraseñas van al llavero del sistema y a ningún otro lugar. TLS y túneles SSH ya vienen incluidos.",
      },
      {
        title: "Escribir",
        body: "Un editor SQL que completa nombres de tablas y columnas a partir de tu esquema.",
      },
      {
        title: "Ejecutar",
        body: "Toda operación se puede cancelar. Agrupa sentencias en una transacción y confirma o revierte.",
      },
      {
        title: "Leer",
        body: "Una grilla virtualizada dibuja solo lo que se ve. Filtra, ordena y exporta una tabla completa.",
      },
      {
        title: "Cambiar",
        body: "Edita celdas en su sitio, revisa el SQL y luego aplica. Las sentencias destructivas preguntan antes, y las conexiones de solo lectura rechazan escrituras.",
      },
    ],
  },
  window: {
    label: "LA VENTANA",
    title: "Esto es todo.",
  },
  limits: {
    label: "LÍMITES",
    title: "Una lista corta de negativas.",
    neverLabel: "NUNCA",
    alwaysLabel: "SIEMPRE",
    never: [
      "Pedirte que te registres",
      "Guardar una contraseña en un archivo",
      "Cargar una tabla entera en memoria",
      "Ejecutar una sentencia destructiva sin preguntar",
    ],
    always: [
      "Guardar los secretos en el llavero del sistema",
      "Cargar los resultados de a una página",
      "Funcionar desde el teclado",
      "Buscar actualizaciones, y solo eso",
    ],
  },
  cta: {
    title: "Empieza con",
    accent: "una query.",
    download: "Descargar dbee",
    platforms: "macOS · Windows · Linux",
  },
  footer: {
    github: "GitHub",
    releases: "Versiones",
    license: "Licencia",
  },
};
