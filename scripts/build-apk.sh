#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
VERSION="$(sed -n 's/^version = "\([0-9][0-9.]*\)"$/\1/p' "$ROOT_DIR/Cargo.toml" | head -n1)"
[[ "$VERSION" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo "Versão inválida"; exit 1; }
ANDROID_DIR="$ROOT_DIR/android"
BUILD_DIR="$ROOT_DIR/target/android-build"
OUT_APK="$ROOT_DIR/target/BugBrief_${VERSION}_android.apk"
ANDROID_VERSION="$(sed -n 's/.*android:versionName="\([^"]*\)".*/\1/p' "$ANDROID_DIR/AndroidManifest.xml" | head -n1)"
[[ "$ANDROID_VERSION" == "$VERSION" ]] || { echo "versionName do Android deve corresponder a $VERSION"; exit 1; }

ANDROID_SDK="${ANDROID_SDK_ROOT:-$HOME/Android/Sdk}"
BUILD_TOOLS="$ANDROID_SDK/build-tools/35.0.0"
ANDROID_JAR="$ANDROID_SDK/platforms/android-35/android.jar"

JAVAC="${JAVAC:-$HOME/.gradle/jdks/eclipse_adoptium-21-amd64-linux.2/bin/javac}"
if [ ! -x "$JAVAC" ]; then
  JAVAC="$(which javac)"
fi

KEYSTORE="${ANDROID_KEYSTORE:-$HOME/.bugbrief/bugbrief-android.jks}"
KEY_ALIAS="${ANDROID_KEY_ALIAS:-bugbrief}"
umask 077
if [[ ! -f "$KEYSTORE" && "${ANDROID_CREATE_KEYSTORE:-0}" != 1 ]]; then
  echo "Keystore ausente. Restaure a chave de assinatura original ou use ANDROID_CREATE_KEYSTORE=1 apenas para um aplicativo novo." >&2
  exit 1
fi
if [[ -z "${ANDROID_KEYSTORE_PASS:-}" ]]; then
  if [[ ! -t 0 ]]; then
    echo "Configure ANDROID_KEYSTORE_PASS pelo gerenciador de segredos." >&2
    exit 1
  fi
  read -rs -p 'Senha do keystore Android: ' ANDROID_KEYSTORE_PASS
  echo
fi
: "${ANDROID_KEYSTORE_PASS:?Senha do keystore obrigatória}"
# Avoid exporting signing credentials to build tools and passing them in argv.
signing_password="$ANDROID_KEYSTORE_PASS"
unset ANDROID_KEYSTORE_PASS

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
if [ ! -f "$KEYSTORE" ]; then
  if (( ${#signing_password} < 16 )); then
    echo "Use pelo menos 16 caracteres para a nova senha." >&2
    exit 1
  fi
  ANDROID_KEYSTORE_PASS="$signing_password" keytool -genkeypair -v \
    -keystore "$KEYSTORE" \
    -alias "$KEY_ALIAS" \
    -keyalg RSA -keysize 2048 -validity 10000 \
    -storepass:env ANDROID_KEYSTORE_PASS -keypass:env ANDROID_KEYSTORE_PASS \
    -dname "CN=BugBrief, OU=Mobile, O=BugBrief, L=Brasil, S=SP, C=BR"
fi


ANDROID_KEYSTORE_PASS="$signing_password" "$BUILD_TOOLS/apksigner" sign \
  --ks "$KEYSTORE" \
  --ks-key-alias "$KEY_ALIAS" \
  --ks-pass env:ANDROID_KEYSTORE_PASS \
  --key-pass env:ANDROID_KEYSTORE_PASS \
  --out "$BUILD_DIR/signed.apk" \
  "$BUILD_DIR/aligned.apk"

unset signing_password
"$BUILD_TOOLS/apksigner" verify --verbose "$BUILD_DIR/signed.apk"
mv -f "$BUILD_DIR/signed.apk" "$OUT_APK"
if [[ -f "$BUILD_DIR/signed.apk.idsig" ]]; then
  mv -f "$BUILD_DIR/signed.apk.idsig" "$OUT_APK.idsig"
fi
ls -lh "$OUT_APK"
echo "✅ APK Android gerado e assinado com sucesso: $OUT_APK"
