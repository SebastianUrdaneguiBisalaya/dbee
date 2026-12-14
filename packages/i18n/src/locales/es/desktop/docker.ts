import type { Messages } from "../../../types";

/** El diálogo que crea una base de datos: un archivo, o una que corre en Docker. */
export const docker: Messages["desktop"]["docker"] = {
  title: "Nueva base de datos",
  looking: "Buscando Docker…",
  notFound: "No se encontró Docker. Instálalo o elige dónde está su programa de línea de comandos.",
  notRunning: "Docker está instalado pero no se está ejecutando. Inícialo y vuelve a intentarlo.",
  choose: "Elegir Docker…",
  automatic: "Detectar automáticamente",
  password: "Contraseña",
  generate: "Generar una aleatoria",
  own: "Escribir la mía",
  mysqlPassword: "Una contraseña de MySQL no puede tener comillas ni barras invertidas.",
  keepData: "Conservar los datos al detener el contenedor",
  create: "Crear",
  stages: {
    checking: "Comprobando la imagen…",
    pulling: "Descargando la imagen…",
    starting: "Iniciando el contenedor…",
    waiting: "Esperando a que la base de datos responda…",
  },
  pull: {
    title: "¿Descargar la imagen?",
    body: (image) =>
      `La imagen ${image} no está en este equipo. Docker la descargará, lo que puede tardar varios minutos.`,
    download: "Descargar",
  },
  manage: {
    title: "Bases de datos locales",
    loading: "Cargando…",
    empty: "dbee todavía no ha creado ninguna base de datos.",
    docker: "Docker",
    files: "Archivos",
    unavailable: (reason) => `No se pudo consultar Docker: ${reason}`,
    status: {
      running: "En ejecución",
      stopped: "Detenida",
      missing: "No existe",
      unknown: "Desconocido",
    },
    start: "Iniciar",
    stop: "Detener",
    remove: "Eliminar",
    removeTitle: (name) => `¿Eliminar «${name}»?`,
    willDelete: "Se borra definitivamente:",
    nothingLeft: "No queda nada de ella. Al eliminarla solo desaparece de esta lista.",
    remaining: "Todavía queda:",
    removing: "Eliminando…",
    checkAgain: "Comprobar de nuevo",
    open: (names) =>
      `La base de datos está abierta en ${names.map((name) => `«${name}»`).join(", ")}. Desconecta para continuar.`,
    orphaned: (names) => {
      const list = names.map((name) => `«${name}»`).join(", ");
      return names.length === 1
        ? `La conexión ${list} también usa este archivo. Se conserva, pero el archivo se borrará.`
        : `Las conexiones ${list} también usan este archivo. Se conservan, pero el archivo se borrará.`;
    },
    kinds: {
      connection: "Conexión",
      container: "Contenedor",
      volume: "Volumen y sus datos",
      image: "Imagen",
      file: "Archivo",
    },
  },
};
