#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
target="${CARGO_TARGET_DIR:-target}"
bin="$target/release/examples/frame_bench"
scenes="${SCENES:-card_grid settings long_list dialog text_heavy toasts anim_cards}"
sizes="${SIZES:-1280x720 1920x1080}"
tiers="${TIERS:-low high}"
glasses="${GLASS:-on off}"
short=2
long=12
[ -x "$bin" ] || cargo build --release -p glass_bench --example frame_bench
out=$(mktemp -d)
trap 'rm -rf "$out"' EXIT
count() {
    valgrind --tool=callgrind --callgrind-out-file="$out/cg" --toggle-collect='*cpu_frame*' \
        "$bin" --cpu-only --scenes "$1" --sizes "$2" --tiers "$3" --glass "$4" --frames "$5" 2>&1 |
        awk '/Collected :/ {print $4}'
}
echo "scene size tier glass instructions_per_frame"
for scene in $scenes; do
    for size in $sizes; do
        for tier in $tiers; do
            for glass in $glasses; do
                a=$(count "$scene" "$size" "$tier" "$glass" $short)
                b=$(count "$scene" "$size" "$tier" "$glass" $long)
                echo "$scene $size $tier $glass $(((b - a) / (long - short)))"
            done
        done
    done
done
