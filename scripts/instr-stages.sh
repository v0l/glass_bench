#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
target="${CARGO_TARGET_DIR:-$PWD/examples/uefi_demo/target-host}"
manifest=examples/uefi_demo/Cargo.toml
CARGO_TARGET_DIR="$target" cargo build -q --release --manifest-path "$manifest" --example stages
bin="$target/release/examples/stages"
sizes="${SIZES:-1280x800 1920x1080}"
short=2
long=12
out=$(mktemp -d)
trap 'rm -rf "$out"' EXIT
count() {
    valgrind --tool=callgrind --callgrind-out-file="$out/cg" --toggle-collect="*$1*" \
        "$bin" "$2" "$3" "$4" 2>&1 | awk '/Collected :/ {print $4}'
}
echo "size stage instructions_per_frame"
for size in $sizes; do
    w=${size%x*}
    h=${size#*x}
    for stage in stage_build stage_render stage_pack; do
        a=$(count "$stage" "$w" "$h" $short)
        b=$(count "$stage" "$w" "$h" $long)
        echo "$size $stage $(((b - a) / (long - short)))"
    done
done
