# The one gate on a Mac. The `check` job of CI runs `make check`; green here means green there.
# The `web` job runs `make web`, which is apart from it as it needs more tools.
# The toolchain is pinned in rust-toolchain.toml.
.PHONY: check fmt lint security test-land test portable smoke web fuzz

# With it set every snapshot is written instead of compared, so the gate would prove nothing.
ifeq ($(or $(filter check,$(MAKECMDGOALS)),$(if $(MAKECMDGOALS),,check))$(WEFT_UPDATE_SNAPSHOTS),check1)
$(error unset WEFT_UPDATE_SNAPSHOTS before `make check`)
endif

check: fmt lint security test-land test portable smoke

fmt:
	cargo fmt --all --check

lint:
	cargo clippy --workspace --all-targets --locked -- -D warnings
	cargo clippy -p weft --features hot-reload --locked -- -D warnings

security:
	bash scripts/check-security.sh

# The script that merges pull requests and deletes branches, on throwaway repositories.
test-land:
	bash scripts/test-land.sh

# Runs every script against its snapshots.
test:
	cargo test --workspace --locked --no-fail-fast

# The same scripts on the text engine of the other systems, against the trees in `portable/`.
# `WEFT_UPDATE_SNAPSHOTS=1 make portable` writes them again.
portable: export WEFT_FONTS = bundled
portable: export WEFT_NO_GPU = 1
portable:
	cargo test --locked --no-fail-fast -p weft-gallery -p weft-mobile -p weft-text --features weft-text/portable --test scripts
	cd core && cargo run --locked --features weft-text/portable --example hello -- --script scripts/hello.weft
	cd core && cargo run --locked --features weft-text/portable --example hello -- --script scripts/hello-dark.weft
	cd core && cargo run --locked --features weft-text/portable --example tokens -- --script scripts/tokens.weft

smoke:
	cargo run -p weft-core --example hello --locked -- --script core/scripts/hello.weft

# The gallery in a browser: clippy for its target, a build, and every page opened in headless
# Chrome with nothing in the console. Besides what scripts/build-web.sh needs it takes Node and
# Chrome. The debug build says where a panic is, and stops at an overflow. Clippy has settings of
# its own here: what panics in a browser alone is refused.
web:
	CLIPPY_CONF_DIR="$(CURDIR)/gallery/web" cargo clippy -p weft-gallery -p weft-platform --target wasm32-unknown-unknown --locked -- -D warnings
	scripts/build-web.sh debug
	node scripts/check-web.mjs "$${CARGO_TARGET_DIR:-target}/web/gallery"

# Every fuzz target in turn, FUZZ_SECONDS each. The `fuzz` job of CI runs it every week. It needs
# cargo-fuzz and the nightly toolchain scripts/fuzz.sh names.
FUZZ_SECONDS ?= 60
fuzz:
	scripts/fuzz.sh $(FUZZ_SECONDS)
