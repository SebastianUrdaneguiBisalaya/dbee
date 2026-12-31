import type { Messages } from "../../types";

/** Spanish copy of the landing page. */
export const landing: Messages["landing"] = {
  meta: {
    title: "dbee: un cliente de escritorio para PostgreSQL, MySQL, SQLite y Redis",
    description:
      "Un cliente de escritorio nativo para PostgreSQL, MySQL, SQLite y Redis, con un chat de IA que usa tu propia clave de API. Núcleo en Rust, sin cuenta, contraseñas en el llavero del sistema.",
  },
  nav: {
    support: "Soporte",
    ai: "IA",
    features: "Funciones",
    download: "Descargar",
    github: "GitHub",
    language: "Idioma",
  },
  hero: {
    status: (version) => `Beta · v${version} · Código disponible ·`,
    license: "Apache 2.0 + Commons Clause",
    title: "Un cliente rápido y local para tus bases de datos.",
    lead: "PostgreSQL, MySQL, SQLite y Redis en una ventana nativa, con núcleo en Rust y sin cuenta. Las contraseñas quedan en el llavero del sistema, los resultados cargan página a página y nada se escribe en tu base de datos hasta que hayas leído el SQL.",
    download: "Descargar",
    source: "Código en GitHub",
  },
  showcase: {
    label: "La ventana de dbee",
    pause: "Pausar",
    play: "Reanudar",
    tabs: {
      table: {
        name: "Explora y edita",
        hint: "Filtra, edita y revisa antes de guardar",
        label: "Una tabla de pedidos en dbee, bajo su editor SQL, con filtros y cambios pendientes",
      },
      chat: {
        name: "Pregunta a la IA",
        hint: "Tablas y gráficos desde una pregunta",
        label:
          "El chat de IA de dbee, que responde con una consulta y un gráfico de ingresos por categoría",
      },
      editor: {
        name: "SQL con la IA al lado",
        hint: "El chat junto a tu editor",
        label:
          "El editor SQL de dbee con sus filas, junto a un chat que escribió la consulta y dibujó su gráfico",
      },
      diagram: {
        name: "Todo el esquema a la vista",
        hint: "Tablas y relaciones, a SVG o PNG",
        label: "El diagrama entidad-relación de un esquema en dbee",
      },
    },
    sample: {
      conversations: [
        { title: "Ingresos por mes y categoría", about: "shop_staging · 20/11/26" },
        { title: "Clientes que más gastaron", about: "shop_staging · 20/11/26" },
        { title: "Productos sin reseñas", about: "shop_staging · 18/11/26" },
        { title: "Pedidos aún sin enviar", about: "shop_staging · 17/11/26" },
        { title: "Valoración media por producto", about: "shop_staging · 12/11/26" },
      ],
      revenue: {
        question: "¿Cómo cambiaron los ingresos este año, por categoría?",
        answer: "Estos son los ingresos de cada mes, separados por categoría:",
        title: "Ingresos por mes y categoría",
        categories: ["Electrónica", "Hogar", "Libros"],
      },
      change: "Baja un 10% el precio de los libros.",
      customers: {
        name: "Clientes que más gastaron",
        question: "¿Qué clientes gastan más?",
        title: "Clientes que más gastaron",
        answer: "Emily Brown es quien más gastó, 4980 en 14 pedidos, seguida de Carol Davis.",
      },
    },
  },
  support: {
    title: "Qué funciona en cada motor",
    note: "Cuatro motores, cada uno con su propio driver. Sin una capa genérica que los haga todos a medias.",
    feature: "Función",
    yes: "Sí",
    no: "No",
    notApplicable: "No aplica",
    rows: [
      {
        feature: "Crear una base de datos local",
        postgres: "Con Docker",
        mysql: "Con Docker",
        sqlite: "Archivo nuevo",
        redis: "Con Docker",
      },
      { feature: "TLS, con rustls", postgres: true, mysql: true, sqlite: null, redis: true },
      { feature: "Túnel SSH", postgres: true, mysql: true, sqlite: null, redis: true },
      {
        feature: "Importar una URL de conexión",
        postgres: true,
        mysql: true,
        sqlite: true,
        redis: true,
      },
      {
        feature: "Conexión de solo lectura",
        postgres: true,
        mysql: true,
        sqlite: true,
        redis: true,
      },
      {
        feature: "Explorador de esquema o claves",
        postgres: "Tablas, vistas, índices",
        mysql: "Tablas, vistas, índices",
        sqlite: "Tablas, vistas, índices",
        redis: "Búsqueda por patrón",
      },
      {
        feature: "Editor con autocompletado",
        postgres: true,
        mysql: true,
        sqlite: true,
        redis: "Consola de comandos",
      },
      {
        feature: "Cancelar una query en curso",
        postgres: true,
        mysql: true,
        sqlite: true,
        redis: true,
      },
      { feature: "Consultas guardadas", postgres: true, mysql: true, sqlite: true, redis: false },
      {
        feature: "Editar en sitio, revisar, confirmar",
        postgres: true,
        mysql: true,
        sqlite: true,
        redis: "Por tipo",
      },
      { feature: "Transacciones", postgres: true, mysql: true, sqlite: true, redis: false },
      { feature: "Exportar CSV y JSON", postgres: true, mysql: true, sqlite: true, redis: false },
      { feature: "Importar CSV", postgres: true, mysql: true, sqlite: true, redis: false },
      {
        feature: "Navegar por claves foráneas",
        postgres: true,
        mysql: true,
        sqlite: true,
        redis: null,
      },
      {
        feature: "Diagrama entidad-relación",
        postgres: true,
        mysql: true,
        sqlite: true,
        redis: null,
      },
      { feature: "Chat de IA", postgres: true, mysql: true, sqlite: true, redis: false },
      { feature: "Gestión de TTL", postgres: null, mysql: null, sqlite: null, redis: true },
    ],
    redisTypes: "Tipos de Redis: String, Hash, List, Set, Sorted set, Stream.",
  },
  ask: {
    title: "Pregunta a tu base, quédate con tus filas",
    lead: "Un chat de IA para PostgreSQL, MySQL y SQLite, en su propia página o junto a tus pestañas. Usa tu clave de API, y las filas nunca se envían al proveedor si no lo permites.",
    items: [
      {
        title: "Tablas y gráficos",
        body: "Pregunta con tus palabras. El modelo escribe SQL que solo lee, dbee lo ejecuta en una sesión de solo lectura y ves las filas como tabla o como uno de 17 tipos de gráfico.",
      },
      {
        title: "Llévatelos",
        body: "Exporta un gráfico a SVG o PNG, o cópialo como imagen. Exporta todas las filas de una tabla a CSV o JSON.",
      },
      {
        title: "Sigue en el editor",
        body: "Abre el SQL de una respuesta en una pestaña, o insértalo en la que estás escribiendo sin reemplazar nada. Tú eliges cuándo adjuntar tu SQL a un mensaje.",
      },
      {
        title: "Los cambios te esperan",
        body: "El modelo puede proponer un cambio, nunca ejecutarlo. Ves la sentencia y un aviso si afecta a toda una tabla, y no pasa nada hasta que lo apruebas.",
      },
      {
        title: "Privado por defecto",
        body: "El proveedor recibe tus mensajes y la estructura de la base: nombres, tipos y comentarios. El modo análisis, conexión por conexión, deja que el modelo pida filas. Ves exactamente cuáles antes de enviarlas.",
      },
      {
        title: "Tu clave, tu proveedor",
        body: "Trae una clave de API de OpenAI, Groq, Anthropic o Gemini. Queda en el llavero del sistema, y cada respuesta muestra los tokens que usó.",
      },
    ],
  },
  timeline: {
    title: "Cada función, tal como se ve en la app",
    lead: "Hecho con los mismos componentes que la app de escritorio y con sus propios textos. Sin renders ni capturas de una versión futura.",
    items: [
      {
        title: "Conecta pegando una URL",
        body: "Pega una URL postgres://, mysql:// o redis:// y el formulario se completa solo. Prueba antes de guardar, llega a hosts privados por un túnel SSH y marca producción como solo lectura.",
        facts: ["TLS hasta verify full", "SSH con contraseña o clave", "Secretos en el llavero"],
      },
      {
        title: "Crea una base, no solo la abras",
        body: "Arranca una base PostgreSQL, MySQL o Redis en Docker sin salir de la app, o crea un archivo SQLite. dbee pregunta antes de descargar una imagen, publica el puerto solo en tu equipo y guarda la contraseña en el llavero.",
        facts: ["Requiere Docker", "Solo 127.0.0.1", "Pregunta antes de descargar"],
      },
      {
        title: "Borra solo lo que creó",
        body: "Inicia, detén y elimina tus bases locales desde una lista. Antes de eliminar ves todo lo que se va a borrar. Los contenedores que dbee no creó no se tocan, y nunca cierra una conexión por ti.",
        facts: ["Iniciar y detener", "Muestra antes de borrar", "Solo lo que creó dbee"],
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
        title: "Aprueba lo que propone la IA",
        body: "Pide un cambio con tus palabras y lee la sentencia antes de que pase nada. dbee puede contar las filas que afectaría y solo tu clic lo aplica. En una conexión de solo lectura no se puede aplicar.",
        facts: ["Nunca se ejecuta solo", "Recuento previo de filas", "Tu propia clave de API"],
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
  download: {
    title: "Apúntalo a una base de datos que ya usas, o crea una.",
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
