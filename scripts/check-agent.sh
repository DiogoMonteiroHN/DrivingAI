#!/usr/bin/env bash
# Verificações locais do agente Rust (sem GitHub Actions).
set -euo pipefail
cd "$(dirname "$0")/../agent"
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
