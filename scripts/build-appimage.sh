#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
APPDIR="$ROOT_DIR/target/BugBrief.AppDir"
OUT_APPIMAGE="$ROOT_DIR/target/BugBrief_0.1.0_amd64.AppImage"
APPIMAGETOOL="${APPIMAGETOOL:-/tmp/appimagetool-x86_64.AppImage}"

echo "==> 1. Compilando binário nativo bugbrief-desktop (release)..."
cargo build --release -p bugbrief-desktop --manifest-path "$ROOT_DIR/Cargo.toml"

echo "==> 2. Preparando estrutura AppDir..."
rm -rf "$APPDIR"
mkdir -p "$APPDIR/usr/bin"
mkdir -p "$APPDIR/usr/share/icons/hicolor/512x512/apps"
mkdir -p "$APPDIR/usr/share/applications"

cp "$ROOT_DIR/target/release/bugbrief-desktop" "$APPDIR/usr/bin/bugbrief-desktop"
chmod +x "$APPDIR/usr/bin/bugbrief-desktop"

cp "$ROOT_DIR/assets/logo.png" "$APPDIR/bugbrief.png"
cp "$ROOT_DIR/assets/logo.png" "$APPDIR/.DirIcon"
cp "$ROOT_DIR/assets/logo.png" "$APPDIR/usr/share/icons/hicolor/512x512/apps/bugbrief.png"

cat > "$APPDIR/bugbrief.desktop" <<'EOF'
[Desktop Entry]
Type=Application
Name=BugBrief
Comment=Captura de bugs com vídeo, privacidade local-first e sincronização Neon
Exec=bugbrief-desktop
Icon=bugbrief
Categories=Development;Utility;
Terminal=false
EOF

cp "$APPDIR/bugbrief.desktop" "$APPDIR/usr/share/applications/bugbrief.desktop"

cat > "$APPDIR/AppRun" <<'EOF'
#!/bin/sh
HERE="$(dirname "$(readlink -f "$0")")"
exec "$HERE/usr/bin/bugbrief-desktop" "$@"
EOF
chmod +x "$APPDIR/AppRun"

if [ ! -x "$APPIMAGETOOL" ]; then
  echo "==> 3. Baixando appimagetool..."
  curl -fsSL -o "$APPIMAGETOOL" \
    "https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-x86_64.AppImage"
  chmod +x "$APPIMAGETOOL"
fi

echo "==> 4. Gerando $OUT_APPIMAGE ..."
ARCH=x86_64 "$APPIMAGETOOL" --appimage-extract-and-run "$APPDIR" "$OUT_APPIMAGE"
chmod +x "$OUT_APPIMAGE"
echo "✅ AppImage gerado com sucesso: $OUT_APPIMAGE"
