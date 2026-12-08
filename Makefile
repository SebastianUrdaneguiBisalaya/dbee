.PHONY: dev build check

dev:
	bun run dev

build:
	bun run build

check:
	cargo fmt --check
	cargo clippy --workspace --all-targets -- -D warnings
	cargo test --workspace
	bun run typecheck
