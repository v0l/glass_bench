#!/bin/bash
set -uo pipefail
repo=$(cd "$(dirname "$0")/.." && pwd)
cd "$repo"

cargo build -q -p dupcheck --release 2>&1 || { echo "check-duplicates: build failed" >&2; exit 1; }
target=$(cargo metadata --format-version 1 --no-deps 2>/dev/null | grep -o '"target_directory":"[^"]*"' | cut -d'"' -f4)
bin=${target:-target}/release/dupcheck

export DUPCHECK_ROOT="$repo"

case "${1:-}" in
    --changed)
        base=$(git merge-base HEAD main 2>/dev/null || echo HEAD)
        mapfile -t files < <({ git diff --name-only "$base"; git diff --name-only; git ls-files -o --exclude-standard; } | grep '\.rs$' | sort -u)
        exec "$bin" --changed "${files[@]}"
        ;;
    --report) exec "$bin" report "${2:-20}" ;;
    --shrink) exec "$bin" shrink ;;
    --init) exec "$bin" init ;;
    "") exec "$bin" check ;;
    *) echo "usage: scripts/check-duplicates.sh [--changed|--report [N]|--shrink|--init]" >&2; exit 2 ;;
esac
