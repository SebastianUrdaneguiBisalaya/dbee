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
};
