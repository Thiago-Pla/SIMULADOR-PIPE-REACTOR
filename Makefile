format: 
	cargo fmt --all -- --check
	cargo clippy --workspace --all-targets -- -D warnings
	cargo build --workspace
	cargo test --workspace
	cargo check -p web --target wasm32-unknown-unknown

run:
	@which rustup > /dev/null 2>&1 && rustup target add wasm32-unknown-unknown || true
	@which trunk > /dev/null 2>&1 || cargo install trunk
	cd crates/web && trunk serve --open