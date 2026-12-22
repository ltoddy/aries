set windows-shell := ["pwsh.exe", "-NoLogo", "-Command"]

install-cli:
    @cargo install --path apps/aries-cli --force --locked

[unix]
install-desktop:
    @bash misc/desktop-dmg.sh --install

[windows]
install-desktop:
    @pwsh.exe -NoProfile -ExecutionPolicy Bypass -File misc/desktop-install.ps1

[unix]
dev:
    @bash misc/desktop-dev.sh

[windows]
dev:
    @pwsh.exe -NoProfile -ExecutionPolicy Bypass -File misc/desktop-dev.ps1

run:
    @cargo run

build:
    @cargo build --workspace --all-targets

check:
    @cargo check --workspace --all-targets

clippy:
    @cargo clippy --workspace --all-targets

test:
    @cargo test --workspace --lib --bins --tests

bench:
    @cargo bench --workspace

# cargo install cargo-llvm-cov --locked
# rustup component add llvm-tools-preview
test-cov:
    @cargo llvm-cov --workspace --lib --bins --tests

fmt:
    @cargo fmt --all

fmt-check:
    @cargo fmt -- --check

fix:
    @cargo clippy --fix --allow-dirty --all
    @cargo fmt

lint: fmt-check clippy

[unix]
desktop-dmg:
    @bash misc/desktop-dmg.sh
