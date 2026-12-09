import type { Messages } from "../../types";

/** Spanish copy of the landing page. */
export const landing: Messages["landing"] = {
  meta: {
    title: "dbee: un cliente de escritorio para PostgreSQL, SQLite y Redis",
    description:
      "Un cliente de escritorio nativo para PostgreSQL, SQLite y Redis. Núcleo en Rust, sin cuenta, contraseñas en el llavero del sistema.",
  },
  nav: {
    support: "Soporte",
    features: "Funciones",
    download: "Descargar",
    github: "GitHub",
    language: "Idioma",
  },
  hero: {
    status: (version) => `Beta · v${version} · Código disponible ·`,
    license: "Apache 2.0 + Commons Clause",
    title: "Un cliente de escritorio para PostgreSQL, SQLite y Redis.",
    lead: "Ventana nativa, núcleo en Rust, sin cuenta. Las contraseñas quedan en el llavero del sistema, los resultados cargan página a página y nada se escribe en tu base de datos hasta que hayas leído el SQL.",
    download: "Descargar",
    source: "Código en GitHub",
  },
  window: {
    label: "La ventana de dbee",
  },
  support: {
    title: "Qué funciona en cada motor",
    note: "Tres motores, cada uno con su propio driver. Sin una capa genérica que los haga todos a medias.",
    feature: "Función",
    yes: "Sí",
    no: "No",
    notApplicable: "No aplica",
    rows: [
      { feature: "TLS, con rustls", postgres: true, sqlite: null, redis: true },
      { feature: "Túnel SSH", postgres: true, sqlite: null, redis: true },
      { feature: "Importar una URL de conexión", postgres: true, sqlite: true, redis: true },
      { feature: "Conexión de solo lectura", postgres: true, sqlite: true, redis: true },
      {
        feature: "Explorador de esquema o claves",
        postgres: "Tablas, vistas, índices",
        sqlite: "Tablas, vistas, índices",
        redis: "Búsqueda por patrón",
      },
      {
        feature: "Editor con autocompletado",
        postgres: true,
        sqlite: true,
        redis: "Consola de comandos",
      },
      { feature: "Cancelar una query en curso", postgres: true, sqlite: true, redis: true },
      { feature: "Consultas guardadas", postgres: true, sqlite: true, redis: false },
      {
        feature: "Editar en sitio, revisar, confirmar",
        postgres: true,
        sqlite: true,
        redis: "Por tipo",
      },
      { feature: "Transacciones", postgres: true, sqlite: true, redis: false },
      { feature: "Exportar CSV y JSON", postgres: true, sqlite: true, redis: false },
      { feature: "Importar CSV", postgres: true, sqlite: true, redis: false },
      { feature: "Navegar por claves foráneas", postgres: true, sqlite: true, redis: null },
      { feature: "Diagrama entidad-relación", postgres: true, sqlite: true, redis: null },
      { feature: "Gestión de TTL", postgres: null, sqlite: null, redis: true },
    ],
    redisTypes: "Tipos de Redis: String, Hash, List, Set, Sorted set, Stream.",
  },
  timeline: {
    title: "Cada función, tal como se ve en la app",
    lead: "Hecho con los mismos componentes que la app de escritorio y con sus propios textos. Sin renders ni capturas de una versión futura.",
    items: [
      {
        title: "Conecta pegando una URL",
        body: "Pega una URL postgres:// o redis:// y el formulario se completa solo. Prueba antes de guardar, llega a hosts privados por un túnel SSH y marca producción como solo lectura.",
        facts: ["TLS hasta verify full", "SSH con contraseña o clave", "Secretos en el llavero"],
      },
      {
        title: "Detecta un servidor cambiado",
        body: "Un host SSH nuevo se aprueba por su huella. Si un host conocido presenta después otra clave, dbee se niega a conectar: no hay botón para saltárselo.",
        facts: ["Huella SHA256", "Clave cambiada: rechazada"],
      },
      {
        title: "Escribe, ejecuta, cancela",
        body: "El editor completa tablas y columnas desde tu esquema. Cualquier sentencia se puede cancelar, cada conexión puede fijar un tiempo límite y las transacciones son explícitas. Guarda una consulta con un nombre, con parámetros como :email, y ábrela de nuevo desde ⌘K.",
        facts: ["⌘↵", "Tiempo límite", "BEGIN · COMMIT · ROLLBACK"],
      },
      {
        title: "Filtra la tabla entera",
        body: "Los filtros y el orden se aplican en el servidor, sobre todas las filas, y los resultados llegan página a página. Haz clic en una clave foránea para abrir la fila a la que apunta, o en el número de una fila para ver las que apuntan a ella. Exporta todo a CSV o JSON, o importa un CSV.",
        facts: ["Resultados paginados", "Grilla virtualizada", "CSV · JSON"],
      },
      {
        title: "Lee el SQL antes de ejecutarlo",
        body: "Edita celdas, añade filas, borra filas. Nada llega a la base de datos hasta que revisas las sentencias generadas y las confirmas juntas, y una fila que otro cambió mientras tanto no se toca.",
        facts: ["Valores como parámetros", "Solo si la fila no cambió", "Una transacción"],
      },
      {
        title: "Pregunta antes de destruir",
        body: "DELETE, DROP, TRUNCATE, ALTER … DROP y UPDATE sin WHERE se detienen y preguntan. En una conexión de solo lectura, la propia sesión rechaza las escrituras.",
        facts: ["8 tipos detectados", "También comandos de Redis"],
      },
      {
        title: "Redis, por tipo",
        body: "Recorre las claves con SCAN, nunca con KEYS. Lee y edita strings, hashes, lists, sets, sorted sets y streams, fija un TTL o usa la consola.",
        facts: ["Búsqueda por patrón", "TTL", "Consola de comandos"],
      },
      {
        title: "Todo a una tecla",
        body: "Una paleta para conexiones y acciones, un historial de cada sentencia por conexión y un atajo para cada acción de la app.",
        facts: ["⌘K", "⌘⇧H", "⌘."],
      },
    ],
  },
  diagram: {
    title: "Todo el esquema de un vistazo",
    lead: "Abre el diagrama entidad-relación de cualquier esquema en su propia pestaña. Las tablas se ordenan por sus claves foráneas, se quedan donde las arrastras y se exportan a SVG o PNG.",
    label: "El diagrama entidad-relación de un esquema en dbee",
  },
  download: {
    title: "Apúntalo a una base de datos que ya usas.",
    lead: "Sin cuenta y sin nada que configurar antes. Gratis, también en el trabajo. Elige tu sistema y el instalador que prefieras.",
    status: (version) => `Beta · v${version} ·`,
    releases: "Todas las versiones",
    files: {
      appleSilicon: "Apple Silicon",
      intel: "Intel",
      installer: "Instalador",
      appImage: "AppImage",
      deb: "Debian, Ubuntu",
    },
  },
  footer: {
    github: "GitHub",
    releases: "Versiones",
    license: "Licencia",
    licenseName: "Apache 2.0 + Commons Clause",
    createdBy: "Creado por",
  },
};
