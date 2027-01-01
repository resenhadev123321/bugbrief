#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
VERSION="$(sed -n 's/^version = "\([0-9][0-9.]*\)"$/\1/p' "$ROOT_DIR/Cargo.toml" | head -n1)"
[[ "$VERSION" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo "Versão inválida"; exit 1; }
APPDIR="$ROOT_DIR/target/BugBrief.AppDir"
OUT_APPIMAGE="$ROOT_DIR/target/BugBrief_${VERSION}_amd64.AppImage"
APPIMAGETOOL="${APPIMAGETOOL:-$(command -v appimagetool || true)}"

echo "==> 1. Compilando binário nativo bugbrief-desktop (release)..."
cargo build --locked --release -p bugbrief-desktop --manifest-path "$ROOT_DIR/Cargo.toml"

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

# Use a locally provisioned tool or an explicitly supplied type-2 runtime.
# No network downloads or execution of tools from a shared temporary directory.
if [[ -n "${APPIMAGE_RUNTIME:-}" ]]; then
  test -f "$APPIMAGE_RUNTIME"
  stage="$(mktemp -d "$ROOT_DIR/target/appimage.XXXXXXXX")"
  trap 'rm -rf "$stage"' EXIT
  mksquashfs "$APPDIR" "$stage/root.squashfs" -noappend -all-root -no-xattrs -comp xz -no-progress
  cat "$APPIMAGE_RUNTIME" "$stage/root.squashfs" > "$stage/BugBrief.AppImage"
  mv -f "$stage/BugBrief.AppImage" "$OUT_APPIMAGE"
elif [[ -n "$APPIMAGETOOL" && -x "$APPIMAGETOOL" ]]; then
  if [[ "$APPIMAGETOOL" == *.AppImage ]]; then
    ARCH=x86_64 "$APPIMAGETOOL" --appimage-extract-and-run "$APPDIR" "$OUT_APPIMAGE"
  else
    ARCH=x86_64 "$APPIMAGETOOL" "$APPDIR" "$OUT_APPIMAGE"
  fi
else
  echo "Instale appimagetool ou configure APPIMAGE_RUNTIME para um runtime x86_64 confiável." >&2
  exit 1
fi
chmod +x "$OUT_APPIMAGE"
echo "AppImage gerado em $OUT_APPIMAGE"
