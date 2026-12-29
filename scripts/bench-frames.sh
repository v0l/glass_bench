#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
target="${CARGO_TARGET_DIR:-target}"
cargo build --release -p glasswork --example frame_bench
exec "$target/release/examples/frame_bench" "$@"
