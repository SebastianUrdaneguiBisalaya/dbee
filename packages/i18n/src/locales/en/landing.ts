/**
 * English copy of the landing page. It is the source of truth for the `Messages` shape.
 * Support values are `true`, `false`, `null` (does not apply) or a short note.
 */
export const landing = {
  meta: {
    title: "dbee: a desktop client for PostgreSQL, MySQL, SQLite and Redis",
    description:
      "A native desktop client for PostgreSQL, MySQL, SQLite and Redis, with an AI chat that uses your own API key. Rust core, no account, passwords in your OS keychain.",
  },
  nav: {
    support: "Support",
    ai: "AI",
    features: "Features",
    download: "Download",
    github: "GitHub",
    language: "Language",
  },
  hero: {
    status: (version: string) => `Beta · v${version} · Source-available ·`,
    license: "Apache 2.0 + Commons Clause",
    title: "A fast, local-first client for your databases.",
    lead: "PostgreSQL, MySQL, SQLite and Redis in a native window, with a Rust core and no account. Passwords stay in your OS keychain, results load one page at a time, and nothing writes to your database until you have read the SQL.",
    download: "Download",
    source: "Source on GitHub",
  },
  showcase: {
    label: "The dbee window",
    pause: "Pause",
    play: "Play",
    tabs: {
      table: {
        name: "Browse and edit",
        hint: "Filter, edit, and review before saving",
        label: "A table of orders in dbee, under its SQL editor, with filters and pending changes",
      },
      chat: {
        name: "Ask the AI",
        hint: "Tables and charts from a question",
        label: "The AI chat of dbee, which answers with a query and a chart of revenue by category",
      },
      editor: {
        name: "SQL with AI beside it",
        hint: "The chat next to your editor",
        label:
          "The SQL editor of dbee with its rows, next to a chat that wrote the query and drew its chart",
      },
      diagram: {
        name: "See the whole schema",
        hint: "Tables and relations, to SVG or PNG",
        label: "The entity-relationship diagram of a schema in dbee",
      },
    },
    /** Invented data for the mockups. */
    sample: {
      conversations: [
        { title: "Revenue by month and category", about: "shop_staging · 11/20/26" },
        { title: "Customers who spent the most", about: "shop_staging · 11/20/26" },
        { title: "Products without reviews", about: "shop_staging · 11/18/26" },
        { title: "Orders still not shipped", about: "shop_staging · 11/17/26" },
        { title: "Average rating by product", about: "shop_staging · 11/12/26" },
      ],
      revenue: {
        question: "How did revenue change this year, by category?",
        answer: "This is the revenue of each month, split by category:",
        title: "Revenue by month and category",
        categories: ["Electronics", "Home", "Books"],
      },
      change: "Lower the price of the books by 10%.",
      customers: {
        name: "Customers who spent the most",
        question: "Who spends the most?",
        title: "Customers who spent the most",
        answer: "Emily Brown spent the most, 4,980 in 14 orders, followed by Carol Davis.",
      },
    },
  },
  support: {
    title: "What works on each engine",
    note: "Four engines, each with its own driver. No generic layer that does all of them halfway.",
    feature: "Feature",
    yes: "Yes",
    no: "No",
    notApplicable: "Does not apply",
    rows: [
      {
        feature: "Create a local database",
        postgres: "With Docker",
        mysql: "With Docker",
        sqlite: "New file",
        redis: "With Docker",
      },
      { feature: "TLS, through rustls", postgres: true, mysql: true, sqlite: null, redis: true },
      { feature: "SSH tunnel", postgres: true, mysql: true, sqlite: null, redis: true },
      {
        feature: "Import a connection URL",
        postgres: true,
        mysql: true,
        sqlite: true,
        redis: true,
      },
      { feature: "Read-only connection", postgres: true, mysql: true, sqlite: true, redis: true },
      {
        feature: "Schema or key explorer",
        postgres: "Tables, views, indexes",
        mysql: "Tables, views, indexes",
        sqlite: "Tables, views, indexes",
        redis: "Pattern search",
      },
      {
        feature: "Editor with autocomplete",
        postgres: true,
        mysql: true,
        sqlite: true,
        redis: "Command console",
      },
      { feature: "Cancel a running query", postgres: true, mysql: true, sqlite: true, redis: true },
      { feature: "Saved queries", postgres: true, mysql: true, sqlite: true, redis: false },
      {
        feature: "Edit in place, preview, commit",
        postgres: true,
        mysql: true,
        sqlite: true,
        redis: "Per type",
      },
      { feature: "Transactions", postgres: true, mysql: true, sqlite: true, redis: false },
      { feature: "Export CSV and JSON", postgres: true, mysql: true, sqlite: true, redis: false },
      { feature: "Import CSV", postgres: true, mysql: true, sqlite: true, redis: false },
      { feature: "Follow foreign keys", postgres: true, mysql: true, sqlite: true, redis: null },
      {
        feature: "Entity-relationship diagram",
        postgres: true,
        mysql: true,
        sqlite: true,
        redis: null,
      },
      { feature: "AI chat", postgres: true, mysql: true, sqlite: true, redis: false },
      { feature: "TTL management", postgres: null, mysql: null, sqlite: null, redis: true },
    ],
    redisTypes: "Redis types: String, Hash, List, Set, Sorted set, Stream.",
  },
  ask: {
    title: "Ask your database, keep your rows",
    lead: "An AI chat for PostgreSQL, MySQL and SQLite, on a page of its own or next to your tabs. It uses your API key, and rows are never sent to the provider unless you allow it.",
    items: [
      {
        title: "Tables and charts",
        body: "Ask in your own words. The model writes SQL that only reads, dbee runs it in a read-only session, and you see the rows as a table or as one of 17 kinds of chart.",
      },
      {
        title: "Take them with you",
        body: "Export a chart as SVG or PNG, or copy it as an image. Export every row of a table as CSV or JSON.",
      },
      {
        title: "Go on in the editor",
        body: "Open the SQL of an answer in a tab, or insert it in the one you are writing without replacing anything. You choose when your SQL is attached to a message.",
      },
      {
        title: "Changes wait for you",
        body: "The model can propose a change, never run it. You see the statement and a warning if it affects a whole table, and nothing happens until you approve it.",
      },
      {
        title: "Private by default",
        body: "The provider gets your messages and the structure of the database: names, types and comments. Analysis mode, one connection at a time, lets the model ask for rows. You see exactly which before they are sent.",
      },
      {
        title: "Your key, your provider",
        body: "Bring an API key of OpenAI, Groq, Anthropic or Gemini. It stays in your OS keychain, and each answer shows the tokens it used.",
      },
    ],
  },
  timeline: {
    title: "Each feature, as it looks in the app",
    lead: "Built from the same components as the desktop app, with its own copy. No renders, no screenshots from a future version.",
    items: [
      {
        title: "Connect in one paste",
        body: "Paste a postgres://, mysql:// or redis:// URL and the form fills itself. Test before you save, reach private hosts through an SSH tunnel, and mark production read-only.",
        facts: ["TLS up to verify full", "SSH password or key", "Secrets in the OS keychain"],
      },
      {
        title: "Create a database, not just open one",
        body: "Start a PostgreSQL, MySQL or Redis database in Docker without leaving the app, or make a new SQLite file. dbee asks before downloading an image, publishes the port on your computer only and keeps the password in the keychain.",
        facts: ["Needs Docker", "127.0.0.1 only", "Asks before downloading"],
      },
      {
        title: "Removes only what it made",
        body: "Start, stop and remove your local databases from one list. Before removing, you see everything that will be deleted. Containers dbee did not create are left alone, and it never closes a connection for you.",
        facts: ["Start and stop", "Lists before deleting", "Only what dbee created"],
      },
      {
        title: "Notices a changed server",
        body: "A new SSH host is approved by its fingerprint. If a known host later presents a different key, dbee refuses to connect: there is no button to click through.",
        facts: ["SHA256 fingerprint", "Changed key: refused"],
      },
      {
        title: "Write, run, cancel",
        body: "The editor completes tables and columns from your schema. Any statement can be cancelled, each connection can set a query timeout, and transactions are explicit. Save a query under a name, with parameters such as :email, and open it again from ⌘K.",
        facts: ["⌘↵", "Query timeout", "BEGIN · COMMIT · ROLLBACK"],
      },
      {
        title: "Filter the whole table",
        body: "Filters and sorting run on the server, over every row, and results come back one page at a time. Click a foreign key to open the row it points at, or a row number to see the rows that point at it. Export everything to CSV or JSON, or import a CSV.",
        facts: ["Paged results", "Virtualized grid", "CSV · JSON"],
      },
      {
        title: "Read the SQL before it runs",
        body: "Edit cells, add rows, delete rows. Nothing reaches the database until you review the generated statements and commit them together, and a row someone else changed meanwhile is left alone.",
        facts: ["Values as parameters", "Only if the row is unchanged", "One transaction"],
      },
      {
        title: "Asks before it destroys",
        body: "DELETE, DROP, TRUNCATE, ALTER … DROP and UPDATE without WHERE stop and ask. On a read-only connection, writes are refused by the session itself.",
        facts: ["8 kinds detected", "Redis commands too"],
      },
      {
        title: "Approve what the AI proposes",
        body: "Ask for a change in your own words and read the statement before anything happens. dbee can count the rows it would affect, and only your click applies it. On a read-only connection it cannot be applied at all.",
        facts: ["Never runs by itself", "Count the rows first", "Your own API key"],
      },
      {
        title: "Redis, by type",
        body: "Browse keys with SCAN, never KEYS. Read and edit strings, hashes, lists, sets, sorted sets and streams, set a TTL, or drop to the console.",
        facts: ["Pattern search", "TTL", "Command console"],
      },
      {
        title: "Everything is a keystroke away",
        body: "One palette for connections and actions, a history of every statement per connection, and a key for each action in the app.",
        facts: ["⌘K", "⌘⇧H", "⌘."],
      },
    ],
  },
  download: {
    title: "Point it at a database you run, or create one.",
    lead: "No account and nothing to configure first. Free to use, including at work. Pick your platform and the installer you prefer.",
    status: (version: string) => `Beta · v${version} ·`,
    releases: "All releases",
    files: {
      appleSilicon: "Apple Silicon",
      intel: "Intel",
      installer: "Installer",
      appImage: "AppImage",
      deb: "Debian, Ubuntu",
    },
  },
  footer: {
    github: "GitHub",
    releases: "Releases",
    license: "License",
    licenseName: "Apache 2.0 + Commons Clause",
    createdBy: "Created by",
  },
};
