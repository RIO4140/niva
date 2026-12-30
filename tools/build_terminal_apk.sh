#!/bin/bash
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
OUT_DIR="${1:-$ROOT/dist}"
VERSION="$(python3 -c 'import json,pathlib,sys; print(json.loads(pathlib.Path(sys.argv[1]).read_text())["build_version"])' "$ROOT/terminal/version.json")"
CODE="$(python3 -c 'import json,pathlib,sys; print(json.loads(pathlib.Path(sys.argv[1]).read_text())["build_code"])' "$ROOT/terminal/version.json")"
COMMIT="$(git -C "$ROOT" rev-parse HEAD)"
SDK="${ANDROID_HOME:-${ANDROID_SDK_ROOT:-}}"
if [ -z "$SDK" ]; then echo "ANDROID_HOME is not set" >&2; exit 1; fi
BT="$SDK/build-tools/34.0.0"
NDK="${ANDROID_NDK_ROOT:-${ANDROID_NDK_HOME:-}}"
if [ -z "$NDK" ]; then NDK="$(find "$SDK/ndk" -mindepth 1 -maxdepth 1 -type d | sort | tail -1)"; fi
if [ -z "$NDK" ] || [ ! -d "$NDK" ]; then echo "Android NDK was not found" >&2; exit 1; fi
KEYSTORE="${NIVA_KEYSTORE:-}"
KEY_ALIAS="${NIVA_KEY_ALIAS:-}"
STORE_PASS="${NIVA_STORE_PASS:-}"
KEY_PASS="${NIVA_KEY_PASS:-}"
if [ -z "$KEYSTORE" ] || [ -z "$KEY_ALIAS" ] || [ -z "$STORE_PASS" ] || [ -z "$KEY_PASS" ]; then
  echo "signing environment is incomplete" >&2
  exit 1
fi
WORK="$(mktemp -d "${TMPDIR:-/tmp}/niva-terminal-build.XXXXXX")"
trap 'rm -rf "$WORK"' EXIT
APP="$WORK/app"
cp -r "$ROOT/terminal" "$APP"
grep -q "android:versionName=\"$VERSION\"" "$APP/AndroidManifest.xml"
grep -q "android:versionCode=\"$CODE\"" "$APP/AndroidManifest.xml"
grep -q 'android:minSdkVersion="24"' "$APP/AndroidManifest.xml"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$ROOT/engine/target}"
env "CC_aarch64-linux-android=$NDK/toolchains/llvm/prebuilt/linux-x86_64/bin/aarch64-linux-android24-clang" \
  "AR_aarch64-linux-android=$NDK/toolchains/llvm/prebuilt/linux-x86_64/bin/llvm-ar" \
  "CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER=$NDK/toolchains/llvm/prebuilt/linux-x86_64/bin/aarch64-linux-android24-clang" \
  cargo build --manifest-path "$ROOT/engine/Cargo.toml" --release --features https --target aarch64-linux-android -j 2
mkdir -p "$APP/lib/arm64-v8a" "$APP/assets" "$APP/build/gen" "$APP/build/classes" "$OUT_DIR"
cp "$CARGO_TARGET_DIR/aarch64-linux-android/release/niva" "$APP/lib/arm64-v8a/libniva.so"
"$NDK/toolchains/llvm/prebuilt/linux-x86_64/bin/llvm-strip" "$APP/lib/arm64-v8a/libniva.so"
printf 'commit=%s\nversion=%s\nversionCode=%s\ntoolchain=%s\nndk=%s\nbuild-tools=34.0.0\n' \
  "$COMMIT" "$VERSION" "$CODE" "$(rustc --version)" "$(basename "$NDK")" > "$APP/assets/build-info"
"$BT/aapt2" compile --dir "$APP/res" -o "$WORK/compiled.zip"
"$BT/aapt2" link -o "$WORK/app-unsigned.apk" --manifest "$APP/AndroidManifest.xml" \
  -I "$SDK/platforms/android-34/android.jar" --java "$APP/build/gen" "$WORK/compiled.zip"
javac -encoding UTF-8 -cp "$SDK/platforms/android-34/android.jar" \
  -d "$APP/build/classes" -sourcepath "$APP/src:$APP/build/gen" \
  "$APP/src/com/rio4140/niva/MainActivity.java" \
  "$APP/src/com/rio4140/niva/NivaService.java" \
  "$APP/src/com/rio4140/niva/ApkProvider.java" \
  "$APP/src/com/rio4140/niva/NivaFileProvider.java" \
  "$APP/src/com/rio4140/niva/TerminalText.java"
"$BT/d8" --lib "$SDK/platforms/android-34/android.jar" \
  --output "$APP/build/classes" "$APP"/build/classes/com/rio4140/niva/*.class
cp "$WORK/app-unsigned.apk" "$WORK/app-build.apk"
zip -j "$WORK/app-build.apk" "$APP/build/classes/classes.dex" >/dev/null
(cd "$APP" && zip -0 "$WORK/app-build.apk" lib/arm64-v8a/libniva.so >/dev/null)
(cd "$APP" && zip "$WORK/app-build.apk" assets/LICENSE assets/NOTICE assets/build-info >/dev/null)
"$BT/zipalign" -f -p 4 "$WORK/app-build.apk" "$WORK/app-aligned.apk"
APK="$OUT_DIR/niva-terminal-$VERSION.apk"
"$BT/apksigner" sign --ks "$KEYSTORE" --ks-key-alias "$KEY_ALIAS" \
  --ks-pass "pass:$STORE_PASS" --key-pass "pass:$KEY_PASS" \
  --out "$APK" "$WORK/app-aligned.apk"
"$BT/zipalign" -c -p 4 "$APK"
AAPT2="$BT/aapt2" APKSIGNER="$BT/apksigner" python3 "$ROOT/tools/check_terminal_apk.py" \
  "$APK" --root "$ROOT" --checksum-file "$OUT_DIR/niva-terminal-$VERSION.apk.sha256" \
  ${NIVA_SKIP_DOMAIN_CHECK:+--no-domain-check}
echo "$APK"
