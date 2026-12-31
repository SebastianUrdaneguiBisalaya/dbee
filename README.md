<p align="center">
  <img src="apps/desktop/dbee-logo.png" alt="dbee logo" width="180" />
</p>

<h1 align="center">dbee</h1>

<p align="center">A minimal, fast, local-first desktop client for PostgreSQL, MySQL, SQLite and Redis.<br />
Ask your SQL databases in your own words, with your own AI key. The model sees no rows unless you allow it.</p>

<p align="center">
  <img src="public/dbee.png" alt="dbee showing a PostgreSQL table with filters, pending changes and an open transaction" width="100%" />
</p>

> **Status:** beta. Expect rough edges, and report them in [issues](https://github.com/SebastianUrdaneguiBisalaya/dbee/issues).

## Install

Download the installer for your platform from the [latest release](https://github.com/SebastianUrdaneguiBisalaya/dbee/releases/latest):

| Platform | File |
| --- | --- |
| macOS, Apple Silicon | `dbee_<version>_aarch64.dmg` |
| macOS, Intel | `dbee_<version>_x64.dmg` |
| Windows x64 | `dbee_<version>_x64-setup.exe` |
| Linux x64 | `dbee_<version>_amd64.AppImage` or `dbee_<version>_amd64.deb` |

The builds are not signed by Apple or Microsoft, so the system warns on first launch:

- **macOS** says dbee "cannot be opened" or "is damaged". Move it to Applications and run `xattr -cr /Applications/dbee.app`, or open it from Finder with right click → Open.
- **Windows** SmartScreen says it "protected your PC". Click **More info** → **Run anyway**.
- **Linux:** make the AppImage executable with `chmod +x dbee_*.AppImage`.

Installed apps update themselves from later releases: an update is installed only if it is signed with the dbee updater key.

## Why

Looking at your data should not require a heavy web tool in every project's Docker setup. Run only your database, then open dbee.

- **Light:** an installer under 20 MB and idle memory under 150 MB (see [Performance](#performance)).
- **Local-first:** no account, no cloud, no telemetry. The AI chat is optional: nothing goes to a provider until you add its key.
- **Safe:** credentials stay in your operating system's credential store.
- **Focused:** four databases, done well.

## Features

**PostgreSQL, MySQL and SQLite**

- Connection manager with URL import, connection test, TLS and SSH tunnels
- Schema explorer: tables, views, columns, indexes and relations
- SQL editor with autocomplete, tabs, history and query cancellation
- Record editing with change preview, commit and rollback
- Filtering, sorting, CSV and JSON export, CSV import
- Read-only connections and confirmation of destructive statements

**AI chat**, for PostgreSQL, MySQL and SQLite

- Ask in your own words and get tables and charts, exported as CSV, JSON, SVG or PNG
- Uses your own API key of OpenAI, Groq, Anthropic or Gemini, kept in the credential store
- The provider receives your messages and the structure of the database. Rows are sent only in analysis mode, after you see and allow them
- Queries run in a read-only session, and a proposed change runs only if you approve it

**Redis**

- Key explorer with pattern search
- Strings, Hashes, Lists, Sets and Sorted Sets viewing and editing
- TTL management and a command console

**Local databases**

- Create PostgreSQL, MySQL and Redis databases in Docker, or a new SQLite file
- Docker is only needed for these, and an image is downloaded only after you confirm it
- Containers listen on `127.0.0.1` only, and their passwords stay in the credential store
- Start, stop and remove them: a removal lists what will be deleted first, and only touches what dbee created

Progress is tracked in the [backend roadmap](https://github.com/SebastianUrdaneguiBisalaya/dbee/issues/1).

## Performance

Installer sizes of v0.3.1:

| Installer | Size |
|---|---|
| macOS Apple Silicon (`.dmg`) | 5.7 MB |
| macOS Intel (`.dmg`) | 6.2 MB |
| Windows (`.exe`) | 4.2 MB |
| Linux (`.deb`) | 6.0 MB |
| Linux (`.AppImage`) | 84.1 MB |

The AppImage is the exception to the 20 MB target: it bundles the WebKitGTK libraries that the `.deb` takes from the system.

Memory of v0.2.0 on macOS (Apple M2, 16 GB), as Activity Monitor counts it: the app plus the WebKit processes it starts.

| State | Memory |
|---|---|
| Fresh window | ~100 MB |
| In use: one PostgreSQL connection, opening and closing table tabs and the diagram | ~260 MB |

Most of it is WebKit itself: the app process is about 30 MB, and WebKit's web content process grows the most with use. To measure a build:

```sh
./scripts/measure-memory.sh [path/to/dbee.app]
```

## Stack

| Area | Technology |
| --- | --- |
| Desktop shell | [Tauri 2](https://tauri.app) |
| Business logic | Rust |
| Interface | React, TypeScript, Vite |
| Tooling | Cargo and Bun workspaces |

Target platforms: macOS, Windows and Linux.

## Development

Requirements: [Rust](https://rustup.rs) 1.92 or later, [Bun](https://bun.sh) and the [Tauri system prerequisites](https://tauri.app/start/prerequisites/).

```sh
bun install
make dev     # run the app
make check   # format, lint, tests and typecheck
make build   # build installers

make db-up    # start the development databases (Docker)
make test-db  # run the tests that need them
make db-down  # remove them (db-clean also removes the images)
```

## Releases and updates

dbee looks for a new version only when asked, in `latest.json` of the latest GitHub release, and installs a download only if it is signed with the updater key.

- The public key is in `apps/desktop/src-tauri/tauri.conf.json`. The private key and its password stay out of the repository, with a backup: if lost, installed apps cannot be updated.
- A release build needs `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`, and signs with `bun run tauri build --config src-tauri/tauri.release.conf.json` from `apps/desktop`.
- Releases are built on GitHub Actions (`.github/workflows/release.yml`), never on a local machine.

To publish a new version:

1. Bump the version in `apps/desktop/src-tauri/tauri.conf.json`, `version` in the root `Cargo.toml` and `apps/desktop/package.json`.
2. Push a matching tag. The workflow checks that it matches the version, then builds the installers and the updater files:

   ```sh
   git tag vX.Y.Z
   git push origin vX.Y.Z
   ```

3. Review the draft release on GitHub and publish it.
4. Set `version` in `apps/www/src/lib/links.ts`, so the landing page's download buttons point at the new installers. Not before step 3: the links break until the release is published.

## Project layout

```
apps/
  desktop/            React interface
    src-tauri/        Tauri shell: commands and wiring, no business logic
  www/                Landing page (Next.js)
crates/               Rust business logic, no Tauri dependency
  dbee-core/          Shared types, errors and driver traits (boundaries: src/lib.rs)
  dbee-postgres/      PostgreSQL driver
  dbee-mysql/         MySQL driver
  dbee-sqlite/        SQLite driver
  dbee-redis/         Redis driver
  dbee-docker/        Local databases in Docker
  dbee-ssh/           SSH tunnels
  dbee-ai/            AI providers, chat tools and what is sent to a model
  dbee-storage/       Saved connections, query history, OS keychain
packages/
  ui/                 Shared components and theme
  i18n/               English and Spanish texts for the app and the landing
.github/workflows/    Release builds (GitHub Actions)
```

## Contributing

Read [CONTRIBUTING.md](CONTRIBUTING.md) and the [Code of Conduct](CODE_OF_CONDUCT.md). Report vulnerabilities as described in [SECURITY.md](SECURITY.md).

## License

[Apache 2.0 with the Commons Clause](LICENSE). dbee is source-available: you may use it for free, including at work, and modify and share it, but you may not sell it.
