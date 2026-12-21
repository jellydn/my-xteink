set working-directory := 'app'

# List the available recipes.
default:
    @just --list

# Build the workspace.
build:
    cargo build --workspace

# Build the workspace in release mode.
release:
    cargo build --workspace --release

# Run the desktop app.
run:
    cargo run -p xteink-desktop

# Run all tests.
test:
    cargo test --workspace

# Type-check the workspace.
check:
    cargo check --workspace

# Format all Rust code.
fmt:
    cargo fmt --all

# Check formatting without changing files.
fmt-check:
    cargo fmt --all -- --check

# Lint all targets.
clippy:
    cargo clippy --workspace --all-targets -- -D warnings

# Check formatting, lint, and test.
verify: fmt-check clippy test

# Install the Rune CLI from the revision pinned in Cargo.toml, so CLI and app match.
install-rune-cli:
    #!/usr/bin/env bash
    set -euo pipefail
    rev="$(sed -n 's/^rune = .*rev = "\([0-9a-f]*\)".*/\1/p' Cargo.toml)"
    test -n "$rev"
    cargo install --locked --git https://github.com/anomalyco/rune --rev "$rev" rune-cli

# Build the macOS DMG and ZIP in app/target/release-assets.
bundle:
    #!/usr/bin/env bash
    set -euo pipefail
    version="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"
    out="$PWD/target/release-assets"
    rune bundle -p xteink-desktop --version "$version" --format app-zip,dmg --sign-identity - --out-dir "$out"
    mv "$out/xteink-desktop-macos-aarch64.dmg" "$out/XTEINK-Desktop-$version-macos-arm64.dmg"
    mv "$out/xteink-desktop-macos-aarch64.app.zip" "$out/XTEINK-Desktop-$version-macos-arm64.zip"
    (cd "$out" && shasum -a 256 "XTEINK-Desktop-$version-macos-arm64.dmg" "XTEINK-Desktop-$version-macos-arm64.zip" > SHA256SUMS.txt)

# Run the installer script. Pass options, for example: just install --dry-run.
install *args:
    "{{ justfile_directory() }}/install.sh" {{args}}

# Remove build artifacts.
clean:
    cargo clean
