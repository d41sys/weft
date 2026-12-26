# The one gate on a Mac. The macOS job of CI runs `make check`; green here means green there.
# The toolchain is pinned in rust-toolchain.toml.
.PHONY: check fmt lint security test portable smoke

# With it set every snapshot is written instead of compared, so the gate would prove nothing.
ifeq ($(or $(filter check,$(MAKECMDGOALS)),$(if $(MAKECMDGOALS),,check))$(WEFT_UPDATE_SNAPSHOTS),check1)
$(error unset WEFT_UPDATE_SNAPSHOTS before `make check`)
endif

check: fmt lint security test portable smoke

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

# The same scripts on the text engine of the other systems, against the trees in `portable/`.
# `WEFT_UPDATE_SNAPSHOTS=1 make portable` writes them again.
portable: export WEFT_FONTS = bundled
portable: export WEFT_NO_GPU = 1
portable:
	cargo test --locked -p weft-gallery -p weft-mobile -p weft-text --features weft-text/portable --test scripts
	cd core && cargo run --locked --features weft-text/portable --example hello -- --script scripts/hello.weft
	cd core && cargo run --locked --features weft-text/portable --example hello -- --script scripts/hello-dark.weft
	cd core && cargo run --locked --features weft-text/portable --example tokens -- --script scripts/tokens.weft

smoke:
	cargo run -p weft-core --example hello --locked -- --script core/scripts/hello.weft
