#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
ANDROID_DIR="$ROOT_DIR/android"
BUILD_DIR="$ROOT_DIR/target/android-build"
OUT_APK="$ROOT_DIR/target/BugBrief_0.1.0_android.apk"

ANDROID_SDK="${ANDROID_SDK_ROOT:-$HOME/Android/Sdk}"
BUILD_TOOLS="$ANDROID_SDK/build-tools/35.0.0"
ANDROID_JAR="$ANDROID_SDK/platforms/android-35/android.jar"

JAVAC="${JAVAC:-$HOME/.gradle/jdks/eclipse_adoptium-21-amd64-linux.2/bin/javac}"
if [ ! -x "$JAVAC" ]; then
  JAVAC="$(which javac)"
fi

KEYSTORE="${ANDROID_KEYSTORE:-$HOME/.bugbrief/bugbrief-android.jks}"
KEY_ALIAS="${ANDROID_KEY_ALIAS:-bugbrief}"
KEY_PASS="${ANDROID_KEYSTORE_PASS:-bugbrief123}"

echo "==> 1. Gerando ícones Android mipmap (arredondados) + logo em assets..."
python3 - "$ROOT_DIR" <<'PY'
import os, sys
from PIL import Image

root = sys.argv[1]
src = os.path.join(root, "assets", "logo.png")
im = Image.open(src).convert("RGBA")

densities = {
    "mipmap-mdpi": 48,
    "mipmap-hdpi": 72,
    "mipmap-xhdpi": 96,
    "mipmap-xxhdpi": 144,
    "mipmap-xxxhdpi": 192,
}
for folder, px in densities.items():
    d = os.path.join(root, "android", "res", folder)
    os.makedirs(d, exist_ok=True)
    im.resize((px, px), Image.Resampling.LANCZOS).save(os.path.join(d, "ic_launcher.png"), "PNG", optimize=True)

assets_logo = os.path.join(root, "android", "assets", "logo.png")
im.resize((192, 192), Image.Resampling.LANCZOS).save(assets_logo, "PNG", optimize=True)
PY

echo "==> 2. Compilando recursos Android com aapt2..."
rm -rf "$BUILD_DIR"
mkdir -p "$BUILD_DIR/res_flat" "$BUILD_DIR/gen" "$BUILD_DIR/classes" "$BUILD_DIR/dex"

"$BUILD_TOOLS/aapt2" compile --dir "$ANDROID_DIR/res" -o "$BUILD_DIR/res_flat/resources.zip"

"$BUILD_TOOLS/aapt2" link \
  -o "$BUILD_DIR/unaligned.apk" \
  -I "$ANDROID_JAR" \
  --manifest "$ANDROID_DIR/AndroidManifest.xml" \
  -A "$ANDROID_DIR/assets" \
  --java "$BUILD_DIR/gen" \
  "$BUILD_DIR/res_flat/resources.zip"

echo "==> 3. Compilando MainActivity.java..."
"$JAVAC" \
  --release 11 \
  -classpath "$ANDROID_JAR" \
  -d "$BUILD_DIR/classes" \
  "$BUILD_DIR/gen/dev/bugbrief/mobile/R.java" \
  "$ANDROID_DIR/src/dev/bugbrief/mobile/MainActivity.java"

echo "==> 4. Convertendo bytecode para DEX (d8)..."
"$BUILD_TOOLS/d8" \
  --min-api 24 \
  --lib "$ANDROID_JAR" \
  --output "$BUILD_DIR/dex" \
  $(find "$BUILD_DIR/classes" -name "*.class")

echo "==> 5. Empacotando classes.dex no APK..."
python3 - "$BUILD_DIR/unaligned.apk" "$BUILD_DIR/dex/classes.dex" <<'PY'
import sys, zipfile
with zipfile.ZipFile(sys.argv[1], "a", compression=zipfile.ZIP_DEFLATED) as zf:
    zf.write(sys.argv[2], "classes.dex")
PY

echo "==> 6. Alinhando APK (zipalign)..."
"$BUILD_TOOLS/zipalign" -f -p 4 "$BUILD_DIR/unaligned.apk" "$BUILD_DIR/aligned.apk"

echo "==> 7. Assinando APK (apksigner)..."
mkdir -p "$(dirname "$KEYSTORE")"
chmod 700 "$(dirname "$KEYSTORE")" || true
if [ ! -f "$KEYSTORE" ]; then
  keytool -genkeypair -v \
    -keystore "$KEYSTORE" \
    -alias "$KEY_ALIAS" \
    -keyalg RSA -keysize 2048 -validity 10000 \
    -storepass "$KEY_PASS" -keypass "$KEY_PASS" \
    -dname "CN=BugBrief, OU=Mobile, O=BugBrief, L=Brasil, S=SP, C=BR"
fi
chmod 600 "$KEYSTORE" || true

"$BUILD_TOOLS/apksigner" sign \
  --ks "$KEYSTORE" \
  --ks-key-alias "$KEY_ALIAS" \
  --ks-pass "pass:$KEY_PASS" \
  --key-pass "pass:$KEY_PASS" \
  --out "$OUT_APK" \
  "$BUILD_DIR/aligned.apk"

"$BUILD_TOOLS/apksigner" verify --verbose "$OUT_APK" | head -n 10
ls -lh "$OUT_APK"
echo "✅ APK Android gerado e assinado com sucesso: $OUT_APK"
