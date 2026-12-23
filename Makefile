# The one gate on a Mac. The macOS job of CI runs `make check`; green here means green there.
# The toolchain is pinned in rust-toolchain.toml.
.PHONY: check fmt lint security test smoke

check: fmt lint security test smoke

fmt:
	cargo fmt --all --check

lint:
	cargo clippy --workspace --all-targets --locked -- -D warnings
	cargo clippy -p weft --features hot-reload --locked -- -D warnings

security:
	bash scripts/check-security.sh

# Runs every script against its snapshots.
test:
	cargo test --workspace --locked

smoke:
	cargo run -p weft-core --example hello --locked -- --script core/scripts/hello.weft
