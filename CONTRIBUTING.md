# Contributing to dbee

Thanks for helping. By participating you agree to the [Code of Conduct](CODE_OF_CONDUCT.md).

## Before you start

- Open or pick an issue first. Discuss large changes before writing code.
- Scope is PostgreSQL, SQLite and Redis. Keep dbee small.
- Report security problems privately: see [SECURITY.md](SECURITY.md).

## Setup

See [Development](README.md#development).

## Workflow

1. Branch from `main`: `type/<issue-number>-short-title`, for example `feat/12-add-export`.
2. Commit as `type(scope): subject`, imperative and lowercase. Types: `feat`, `fix`, `docs`, `style`, `refactor`, `perf`, `test`, `build`, `ci`, `chore`, `revert`.
3. Run `make check`.
4. Open a pull request to `main` that ends with `Closes #<issue-number>`.

## Standards

[AGENTS.md](AGENTS.md) holds the full checklist for people and coding agents. In short:

- Business logic lives in Rust crates; Tauri commands stay thin.
- Public Rust items are documented, briefly and in English.
- Rust tests cover what can break the app or lose data. There are no frontend tests.
- npm versions are exact. Justify every new dependency.
- Never log or store secrets.

## License

Contributions are licensed under the project [license](LICENSE) (Apache 2.0 with the Commons Clause).
