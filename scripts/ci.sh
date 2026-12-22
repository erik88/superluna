#!/usr/bin/env bash
# Everything CI checks. Run locally before pushing: scripts/ci.sh
set -euo pipefail
cd "$(dirname "$0")/.."

step() { printf '\n\033[1m== %s\033[0m\n' "$*"; }

step "format"
cargo fmt --all --check

step "lint"
cargo clippy --workspace --all-targets -- -D warnings

step "tests (unit + feel spec)"
cargo test -p quad-snd --lib --quiet
cargo test --workspace --quiet

step "replays"
cargo run --quiet --release -p superluna-headless --bin superluna-cli -- check

if command -v cargo-hakari >/dev/null 2>&1; then
    step "workspace-hack (cargo-hakari)"
    cargo hakari verify
fi

printf '\n\033[1;32mall checks passed\033[0m\n'
