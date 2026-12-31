import type { Messages } from "../../../types";

/** Los proveedores de IA y sus modelos. */
export const ai: Messages["desktop"]["ai"] = {
  title: "Proveedores de IA",
  description:
    "Usa tu propia API key. Se guarda en el almacén de credenciales de tu sistema y solo se envía a su proveedor.",
  provider: "Proveedor",
  configured: "Configurado",
  key: (provider) => `API key de ${provider}`,
  replace: "Hay una key guardada. Escribe otra para reemplazarla",
  createKey: (page) => `Crea una key en ${page}`,
  connecting: "Conectando con el proveedor…",
  test: "Probar la key",
  remove: "Quitar la key",
  model: "Modelo",
  search: "Buscar modelos…",
  recommended: "Recomendados",
  others: "Otros modelos",
  showAll: (count) => `Mostrar ${count} más`,
  noModels: "No se encontró ningún modelo.",
  inUse: "En uso",
  current: (model, provider) => `En uso: ${model}, de ${provider}.`,
};
