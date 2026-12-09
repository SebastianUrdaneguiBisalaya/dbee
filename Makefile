.PHONY: dev dev-www build check test-db db-up db-down db-clean

dev:
	bun run dev

# The landing page, at http://localhost:3000.
dev-www:
	bun run --filter @dbee/www dev

build:
	bun run build

check:
	cargo fmt --check
	cargo clippy --workspace --all-targets -- -D warnings
	cargo test --workspace
	bun run typecheck

db-up:
	docker compose up -d --wait

db-down:
	docker compose down

# Also removes the downloaded images.
db-clean:
	docker compose down --volumes --rmi all

# Tests that need the servers from `make db-up`.
test-db:
	cargo test --workspace -- --ignored
