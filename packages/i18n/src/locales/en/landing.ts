/** English copy of the landing page. It is the source of truth for the `Messages` shape. */
export const landing = {
  meta: {
    title: "dbee: a minimal database client",
    description: "A minimal, fast, local-first desktop client for PostgreSQL, SQLite and Redis.",
  },
  nav: {
    anatomy: "anatomy",
    window: "the window",
    limits: "limits",
    github: "github",
    download: "Download",
    language: "Language",
  },
  hero: {
    title: "Query first.",
    subtitle: "Everything else, later.",
    lead: "A minimal desktop client for PostgreSQL, SQLite and Redis. Local-first, with a Rust core.",
    download: "Download dbee",
    source: "Read the source",
  },
  anatomy: {
    label: "ANATOMY OF A QUERY",
    title: "Five steps. Each one built so it cannot hurt you.",
    steps: [
      {
        title: "Connect",
        body: "Passwords go to the OS keychain and nowhere else. TLS and SSH tunnels are built in.",
      },
      {
        title: "Write",
        body: "An SQL editor that completes table and column names from your schema.",
      },
      {
        title: "Run",
        body: "Every operation can be cancelled. Group statements in a transaction and commit or roll back.",
      },
      {
        title: "Read",
        body: "A virtualized grid draws only what is on screen. Filter, sort and export a whole table.",
      },
      {
        title: "Change",
        body: "Edit cells in place, review the SQL, then apply. Destructive statements ask first, and read-only connections refuse writes.",
      },
    ],
  },
  window: {
    label: "THE WINDOW",
    title: "This is all of it.",
  },
  limits: {
    label: "LIMITS",
    title: "A short list of refusals.",
    neverLabel: "NEVER",
    alwaysLabel: "ALWAYS",
    never: [
      "Ask you to sign up",
      "Store a password in a file",
      "Load a whole table into memory",
      "Run a destructive statement without asking",
    ],
    always: [
      "Keep secrets in the OS keychain",
      "Load results one page at a time",
      "Work from the keyboard",
      "Check for updates, and only that",
    ],
  },
  cta: {
    title: "Start with",
    accent: "a query.",
    download: "Download dbee",
    platforms: "macOS · Windows · Linux",
  },
  footer: {
    github: "GitHub",
    releases: "Releases",
    license: "License",
  },
};
