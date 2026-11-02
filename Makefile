format: 
	cargo fmt --all -- --check
	cargo clippy --workspace --all-targets -- -D warnings
	cargo build --workspace
	cargo test --workspace
	cargo check -p web --target wasm32-unknown-unknown

run:
	rustup target add wasm32-unknown-unknown
	cargo install trunk
	cd crates/web
	trunk serve --open