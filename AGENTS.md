# dbee

Minimal, fast, local-first desktop database client for PostgreSQL, SQLite and Redis. TablePlus is a reference, not a target to clone.

Priorities, in order: data safety, performance (startup, RAM, disk), UI quality, features.

## Stack

- Desktop: Tauri 2 (stable), React, TypeScript, Vite.
- Business logic: Rust (edition 2024).
- Landing: Next.js.
- JS package manager: Bun.

## Structure

```
apps/
  desktop/          # React UI
    src/
    src-tauri/      # Tauri shell: commands, state, wiring only
  www/              # Next.js landing
crates/             # Rust business logic, no Tauri dependency
  dbee-core/        # shared types, errors, driver traits
  dbee-postgres/
  dbee-sqlite/
  dbee-redis/
  dbee-storage/     # saved connections, query history, keychain
  dbee-ai/          # AI providers, chat tools and what is sent to a model
packages/           # shared TypeScript (create only when 2+ apps need it)
Cargo.toml          # virtual workspace, [workspace.dependencies]
package.json        # Bun workspaces: apps/*, packages/*
tsconfig.base.json  # extended by every TS project
```

The repo is not in this layout yet. Do not create empty crates or packages ahead of use.

## Workflow

- [ ] For any issue, commit or pull request, use the `github` skill (`.claude/skills/github/`). No exceptions.
- [ ] Build backend (crates) first, then connect it to the UI.
- [ ] Use the LSP tool (rust-analyzer) for definitions and references before text search.

## Dependencies

- [ ] Never install or download anything (crates, npm packages, tools, plugins, Docker images). This includes `cargo add`, `bun add`, `bun install`, scaffolding CLIs and builds that would fetch new dependencies.
- [ ] List what is needed with the exact command, then wait until the user confirms it is installed.
- [ ] npm versions are exact (no `^` or `~`).
- [ ] Never add or download Playwright or Puppeteer. The user does all visual testing of the desktop app.

## Language

- [ ] Code, comments, documentation, issues, commits and pull requests are in English.
- [ ] Documentation is short and concise, in Rust and TypeScript alike. Rust documentation is mandatory (see below).

## Rust

- [ ] `cargo fmt` and `cargo clippy --workspace --all-targets -- -D warnings` pass.
- [ ] No `unwrap`, `expect` or `panic!` outside tests. `thiserror` for errors, `?` to propagate.
- [ ] No `unsafe` without a `// SAFETY:` comment.
- [ ] Never block the async runtime: SQLite runs on a dedicated thread or `spawn_blocking`.
- [ ] Stream or paginate results. Never load an unbounded result set.
- [ ] Every long operation is cancellable and has a timeout.
- [ ] Parameterize values. Quote identifiers with one shared helper per driver.
- [ ] Declare versions in `[workspace.dependencies]`. Disable unused default features.

## Rust documentation

- [ ] `//!` doc on every crate and module: what it owns.
- [ ] `///` doc on every public item, with `# Errors` where it returns `Result`.
- [ ] Explain why, not what.
- [ ] `#![warn(missing_docs)]` in every library crate.

## Tests

- [ ] Rust only. No frontend tests.
- [ ] Test what breaks the app or loses data: query execution, type decoding, CRUD generation, quoting, transactions, secret storage. No coverage target.
- [ ] SQLite tests use in-memory databases. PostgreSQL and Redis tests use real servers in Docker.
- [ ] Never touch the real OS keychain in tests: use the keyring mock.

## Tauri

- [ ] Commands are thin: validate, call a crate, map the error.
- [ ] Commands are `async` and return serializable errors.
- [ ] Use channels for large or streamed data, not events.
- [ ] Least-privilege capabilities. Strict CSP. No remote content.
- [ ] Generate TypeScript types from Rust; never write them twice.
- [ ] Release profile: `lto = true`, `codegen-units = 1`, `strip = true`, `panic = "abort"`.

## TypeScript and React

- [ ] `strict` and `noUncheckedIndexedAccess`. No `any`.
- [ ] `bun run lint`, `bun run format:check` and `bun run typecheck` pass.
- [ ] Global state always uses Zustand.
- [ ] Keyboard shortcuts always use `@usehotkeys/react`.
- [ ] Shared components and theme live in `packages/ui`. npm versions go in the Bun catalog.
- [ ] `invoke` only through one typed IPC module.
- [ ] No business logic or SQL building in the UI.
- [ ] Virtualize every large list and grid.
- [ ] Lazy-load heavy views (editor). Justify each new dependency by its size.
- [ ] Keyboard-accessible, light and dark themes.

## Security and privacy

- [ ] Secrets only in the OS credential store (`keyring`): macOS Keychain, Windows Credential Manager, Linux Secret Service.
- [ ] Never write secrets to disk, logs, errors or query history. Never send them back to the UI.
- [ ] No telemetry. No network traffic except the user's databases, the update check, Docker image downloads and the AI providers the user configures.
- [ ] Download a Docker image only after the user confirms it in the app, with the image name shown.
- [ ] Send nothing to an AI provider until the user has configured it. Messages and schemas go out only to answer what the user asks.
- [ ] Never send rows, or values taken from them such as those in database errors, to an AI provider, unless the user turned on analysis mode for that connection and allowed those rows.
- [ ] Run queries written by a model without asking only if they just read, in a read-only session. Everything else waits for the user's approval, checked in Rust.
- [ ] Confirm destructive statements; honor read-only connections.
