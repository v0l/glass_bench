#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/../../../.."
command -v java >/dev/null || { echo "java not on PATH, set JAVA_HOME" >&2; exit 1; }
SDK=${ANDROID_HOME:-$HOME/Android/Sdk}
export ANDROID_NDK_HOME=${ANDROID_NDK_HOME:-$(ls -d "$SDK"/ndk/* | sort -V | tail -1)}
BT=$(find "$SDK" -maxdepth 2 -type d -name 'android-*' -path '*build-tools*' -o -maxdepth 2 -type d -name 'android-*' -path '*bt*' 2>/dev/null | sort -V | tail -1)
[ -n "$BT" ] || { echo "no build-tools under $SDK" >&2; exit 1; }
JAR=$(find "$SDK" -maxdepth 3 -name android.jar -path '*android-34*' 2>/dev/null | head -1)
[ -f "$JAR" ] || { echo "no android.jar under $SDK" >&2; exit 1; }
ABI=${ABI:-x86_64}
OUT=${OUT:-$TMPDIR/android-out}
PKG=crates/glasswork/packaging/android
rm -rf "$OUT"
mkdir -p "$OUT/jni"
cargo ndk --platform 26 -t "$ABI" -o "$OUT/jni" build -p glasswork_games_demo --example games_demo_android --release
LIB=$(find "$OUT/jni/$ABI" -name 'libgames_demo_android.so' | head -1)
[ -f "$LIB" ] || { echo "cargo ndk did not produce libgames_demo_android.so" >&2; exit 1; }
CPP=$(find "$ANDROID_NDK_HOME"/toolchains/llvm/prebuilt/*/sysroot/usr/lib/"$ABI"-linux-android -name 'libc++_shared.so' | head -1)
[ -f "$CPP" ] || { echo "libc++_shared.so not in $ANDROID_NDK_HOME sysroot" >&2; exit 1; }
"$BT/aapt2" link -o "$OUT/base.apk" --manifest "$PKG/games_demo_manifest.xml" -I "$JAR"
mkdir -p "$OUT/stage/lib/$ABI"
cp "$LIB" "$OUT/stage/lib/$ABI/"
cp "$CPP" "$OUT/stage/lib/$ABI/"
python3 - "$OUT" "$ABI" <<'PY'
import os, sys, zipfile
out, abi = sys.argv[1], sys.argv[2]
with zipfile.ZipFile(out + '/base.apk', 'a') as z:
    for name in ('libgames_demo_android.so', 'libc++_shared.so'):
        z.write(out + '/stage/lib/' + abi + '/' + name, 'lib/' + abi + '/' + name)
PY
"$BT/zipalign" -f -p 4 "$OUT/base.apk" "$OUT/aligned.apk"
"$BT/apksigner" sign --ks "$HOME/.android/debug.keystore" --ks-pass pass:android --out "$OUT/games_demo.apk" "$OUT/aligned.apk"
echo "$OUT/games_demo.apk"
