#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/../../../.."
SDK=${ANDROID_HOME:-$HOME/Android/Sdk}
export ANDROID_NDK_HOME=${ANDROID_NDK_HOME:-$(ls -d "$SDK"/ndk/* | sort -V | tail -1)}
BT=$(ls -d "$SDK"/build-tools/* | sort -V | tail -1)
JAR=$SDK/platforms/android-34/android.jar
ABI=${ABI:-x86_64}
OUT=${OUT:-target/android}
PKG=crates/glass_bench/packaging/android
FLAG=${FLAG---release}
FEATURES=${FEATURES:-winit,bundled-fonts}
rm -rf "$OUT"
mkdir -p "$OUT/jni"
cargo ndk --platform 26 -t "$ABI" -o "$OUT/jni" build -p glass_bench --example android_hello --features "$FEATURES" $FLAG
LIB=$(find "$OUT/jni/$ABI" -name 'libandroid_hello.so' | head -1)
[ -f "$LIB" ] || { echo "cargo ndk did not produce libandroid_hello.so" >&2; exit 1; }
"$BT/aapt2" link -o "$OUT/base.apk" --manifest "$PKG/AndroidManifest.xml" -I "$JAR"
mkdir -p "$OUT/stage/lib/$ABI"
cp "$LIB" "$OUT/stage/lib/$ABI/"
(cd "$OUT/stage" && zip -q -r ../base.apk lib)
"$BT/zipalign" -f -p 4 "$OUT/base.apk" "$OUT/aligned.apk"
"$BT/apksigner" sign --ks "$HOME/.android/debug.keystore" --ks-pass pass:android --out "$OUT/glass_bench_hello.apk" "$OUT/aligned.apk"
echo "$OUT/glass_bench_hello.apk"
