#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/../../../.."
export JAVA_HOME=${JAVA_HOME:-$HOME/asdk/jdk-17.0.21.1+2}
export PATH="$JAVA_HOME/bin:$PATH"
SDK=${ANDROID_HOME:-$HOME/Android/Sdk}
export ANDROID_NDK_HOME=${ANDROID_NDK_HOME:-$(ls -d "$SDK"/ndk/* | sort -V | tail -1)}
BT=$(ls -d "$SDK"/bt/* 2>/dev/null | sort -V | tail -1)
BT=${BT:-$(ls -d "$SDK"/build-tools/* | sort -V | tail -1)}
JAR=$SDK/plat/android-34/android.jar
ABI=${ABI:-x86_64}
OUT=${OUT:-$TMPDIR/android-out}
PKG=crates/glasswork/packaging/android
rm -rf "$OUT"
mkdir -p "$OUT/jni"
cargo ndk --platform 26 -t "$ABI" -o "$OUT/jni" build -p glasswork_games_demo --example games_demo_android --release
LIB=$(find "$OUT/jni/$ABI" -name 'libgames_demo_android.so' | head -1)
[ -f "$LIB" ] || { echo "cargo ndk did not produce libgames_demo_android.so" >&2; exit 1; }
"$BT/aapt2" link -o "$OUT/base.apk" --manifest "$PKG/games_demo_manifest.xml" -I "$JAR"
mkdir -p "$OUT/stage/lib/$ABI"
cp "$LIB" "$OUT/stage/lib/$ABI/"
python3 -c "import zipfile,sys; z=zipfile.ZipFile(sys.argv[1],'a'); z.write(sys.argv[2]); z.close()" "$OUT/base.apk" "$OUT/stage/lib/$ABI/libgames_demo_android.so"
"$BT/zipalign" -f -p 4 "$OUT/base.apk" "$OUT/aligned.apk"
"$BT/apksigner" sign --ks "$HOME/.android/debug.keystore" --ks-pass pass:android --out "$OUT/games_demo.apk" "$OUT/aligned.apk"
echo "$OUT/games_demo.apk"
