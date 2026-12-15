#!/bin/bash
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."

OUT=${OUT:-out/glass-bench-uefi-demo.iso}
CONF=${CONF:-}
EFI=${EFI:-}
IMG_MB=${IMG_MB:-8}
STAMP=${SOURCE_DATE_EPOCH:-1700000000}
export SOURCE_DATE_EPOCH=$STAMP

if [ -z "$EFI" ]; then
    TARGET_DIR=${CARGO_TARGET_DIR:-$PWD/examples/uefi_demo/target}
    (cd examples/uefi_demo && CARGO_TARGET_DIR=$TARGET_DIR cargo +nightly build --release --features firmware \
        --target x86_64-uefi-sse.json -Zbuild-std=core,alloc,compiler_builtins \
        -Zbuild-std-features=compiler-builtins-mem -Zjson-target-spec)
    EFI=$TARGET_DIR/x86_64-uefi-sse/release/uefi_demo.efi
fi
test -f "$EFI" || { echo "missing $EFI"; exit 1; }

WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT
mkdir -p "$WORK/iso" "$(dirname "$OUT")"
IMG=$WORK/iso/efiboot.img
dd if=/dev/zero of="$IMG" bs=1M count="$IMG_MB" status=none
export MTOOLS_SKIP_CHECK=1
mformat -i "$IMG" -N 474C4153 -v GLASSDEMO ::
mmd -i "$IMG" ::/EFI ::/EFI/BOOT
mcopy -i "$IMG" -m "$EFI" ::/EFI/BOOT/BOOTX64.EFI
if [ -n "$CONF" ]; then
    mcopy -i "$IMG" "$CONF" ::/glass.conf
fi

touch -d "@$STAMP" "$IMG"
STAMPDATE=$(date -u -d "@$STAMP" +%Y%m%d%H%M%S00)
xorriso -as mkisofs -V GLASS_DEMO -R -J \
    --set_all_file_dates "=$STAMP" \
    --modification-date="$STAMPDATE" \
    --gpt_disk_guid 474c4153-532d-4445-4d4f-000000000001 \
    -e efiboot.img -no-emul-boot -isohybrid-gpt-basdat \
    -o "$OUT" "$WORK/iso" 2> /dev/null

ls -la "$OUT"
sha256sum "$OUT"
