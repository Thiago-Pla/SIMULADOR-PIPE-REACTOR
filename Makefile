.PHONY: check test ci all format front run

check:
	cargo fmt --all -- --check
	cargo clippy --workspace --all-targets --all-features -- -D warnings
	cargo build --workspace
	cargo check -p web --target wasm32-unknown-unknown

test:
	cargo test --workspace

all: check test

format:
	cargo fmt --all

front:
	@which rustup > /dev/null 2>&1 && rustup target add wasm32-unknown-unknown > /dev/null 2>&1 || true
	@which trunk > /dev/null 2>&1 || cargo install --quiet trunk
	@cd crates/web && CARGO_TERM_QUIET=true trunk --log error,trunk::serve=info serve --open | LC_ALL=C sed -u -e 's/[\x80-\xff]//g' -e 's/INFO  /INFO /g' -e 's/INFO      /INFO     /g'

run: front
