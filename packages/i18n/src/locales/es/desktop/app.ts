import type { Messages } from "../../../types";

/** La ventana alrededor de las vistas: cabecera, paleta, paneles, diálogos y errores. */
export const app: Messages["desktop"]["app"] = {
  header: {
    search: "Buscar",
    history: "Historial",
    theme: "Cambiar tema",
    updates: "Buscar actualizaciones",
    shortcuts: "Atajos de teclado",
    settings: "Ajustes",
  },
  palette: {
    placeholder: "Buscar conexiones y acciones…",
    empty: "No se encontró nada.",
    connections: "Conexiones",
    actions: "Acciones",
    newConnection: "Nueva conexión",
    newQuery: "Nueva consulta",
    history: "Mostrar u ocultar el historial",
    shortcuts: "Atajos de teclado",
    updates: "Buscar actualizaciones",
    theme: "Cambiar tema",
  },
  shortcuts: {
    title: "Atajos de teclado",
    groups: {
      general: "General",
      connections: "Conexiones",
      tabs: "Pestañas",
    },
    actions: {
      search: "Buscar conexiones y acciones",
      history: "Mostrar u ocultar el historial",
      shortcuts: "Mostrar los atajos de teclado",
      newConnection: "Nueva conexión",
      newQuery: "Nueva consulta",
      closeTab: "Cerrar la pestaña",
      reload: "Recargar la tabla",
      run: "Ejecutar el SQL",
      toggleEditor: "Mostrar u ocultar el editor SQL",
      toggleResults: "Mostrar u ocultar las filas",
    },
  },
  history: {
    title: "Historial",
    close: "Cerrar historial",
    reload: "Recargar historial",
    clear: "Vaciar historial",
    copy: "Copiar sentencia",
    empty: "Todavía no se ha ejecutado nada.",
    none: "Elige una conexión para ver su historial.",
    failed: "falló",
    confirmTitle: "¿Vaciar el historial?",
    confirmBody: (connection) =>
      `Se olvidan todas las sentencias de ${connection}. No se puede deshacer.`,
  },
  status: {
    rows: (count, formatted) => `${formatted} ${count === 1 ? "fila" : "filas"}`,
    affected: (count, formatted) =>
      `${formatted} ${count === 1 ? "fila afectada" : "filas afectadas"}`,
    first: "Primera página",
    previous: "Página anterior",
    next: "Página siguiente",
    last: "Última página",
    history: "Historial",
  },
  updates: {
    title: "Actualizaciones",
    installing: "Instalando…",
    downloading: (percent) => `Descargando… ${percent}%`,
    checking: "Buscando actualizaciones…",
    available: (version, current) => `La versión ${version} está disponible. Tienes la ${current}.`,
    latest: (current) => `Tienes la última versión, ${current}.`,
    install: "Instalar y reiniciar",
    checkAgain: "Buscar de nuevo",
  },
  errors: {
    cancelled: "Cancelado.",
    timeout: "La operación superó el tiempo límite.",
    hostKeyChanged: (host) => `La clave SSH del host ${host} cambió.`,
    unknownHostKey: (host) => `La clave SSH del host ${host} no fue aprobada.`,
  },
};
