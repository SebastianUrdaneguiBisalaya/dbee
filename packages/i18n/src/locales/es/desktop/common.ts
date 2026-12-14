import type { Messages } from "../../../types";

/** Palabras que comparten muchas vistas de la app de escritorio. */
export const common: Messages["desktop"]["common"] = {
  cancel: "Cancelar",
  close: "Cerrar",
  loading: "Cargando",
  notifications: "Notificaciones",
  save: "Guardar",
  delete: "Eliminar",
  edit: "Editar",
  retry: "Reintentar",
  reload: "Recargar",
  clear: "Vaciar",
  copy: "Copiar",
  copied: "Copiado",
  loadMore: "Cargar más",
  disconnect: "Desconectar",
  connect: "Conectar",
  newConnection: "Nueva conexión",
  newQuery: "Nueva consulta",
  newDatabase: "Nueva base de datos",
  localDatabases: "Bases de datos locales",
  readOnly: "Solo lectura",
  environments: {
    production: "Producción",
    staging: "Staging",
    development: "Desarrollo",
  },
};
