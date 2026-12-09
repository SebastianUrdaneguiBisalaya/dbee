<p align="center">
  <img src="apps/desktop/dbee-logo.png" alt="dbee logo" width="180" />
</p>

<h1 align="center">dbee</h1>

<p align="center">A minimal, fast, local-first desktop client for PostgreSQL, SQLite and Redis.</p>

> **Status:** early development. There is no release yet, and the features below are planned.

## Why

Looking at your data should not require a heavy web tool in every project's Docker setup. Run only your database, then open dbee.

- **Light:** targets an installer under 20 MB, startup under 1 s and idle memory under 150 MB.
- **Local-first:** no account, no cloud, no telemetry.
- **Safe:** credentials stay in your operating system's credential store.
- **Focused:** three databases, done well.

## Planned features

**PostgreSQL and SQLite**

- Connection manager with URL import, connection test, TLS and SSH tunnels
- Schema explorer: tables, views, columns, indexes and relations
- SQL editor with autocomplete, tabs, history and query cancellation
- Record editing with change preview, commit and rollback
- Filtering, sorting, CSV and JSON export, CSV import
- Read-only connections and confirmation of destructive statements

**Redis**

- Key explorer with pattern search
- Strings, Hashes, Lists, Sets and Sorted Sets viewing and editing
- TTL management and a command console

Progress is tracked in the [backend roadmap](https://github.com/SebastianUrdaneguiBisalaya/dbee/issues/1).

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

## Project layout

```
apps/desktop/   React interface and Tauri shell (src-tauri/)
crates/         Rust business logic (boundaries: crates/dbee-core/src/lib.rs)
```

## Contributing

Read [CONTRIBUTING.md](CONTRIBUTING.md) and the [Code of Conduct](CODE_OF_CONDUCT.md). Report vulnerabilities as described in [SECURITY.md](SECURITY.md).

## License

[Apache 2.0 with the Commons Clause](LICENSE). dbee is source-available: you may use it for free, including at work, and modify and share it, but you may not sell it.
