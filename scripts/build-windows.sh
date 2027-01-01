#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
VERSION="$(sed -n 's/^version = "\([0-9][0-9.]*\)"$/\1/p' "$ROOT_DIR/Cargo.toml" | head -n1)"
[[ "$VERSION" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo "Versão inválida"; exit 1; }
NDK_LLVM_BIN="${NDK_LLVM_BIN:-$HOME/Android/Sdk/ndk/27.2.12479018/toolchains/llvm/prebuilt/linux-x86_64/bin}"
SHIM_DIR="$ROOT_DIR/target/win-llvm-shims"

mkdir -p "$SHIM_DIR"
ln -sf "$NDK_LLVM_BIN/clang" "$SHIM_DIR/clang-cl"
ln -sf "$NDK_LLVM_BIN/lld-link" "$SHIM_DIR/lld-link"
ln -sf "$NDK_LLVM_BIN/llvm-lib" "$SHIM_DIR/llvm-lib"
ln -sf "$NDK_LLVM_BIN/llvm-rc" "$SHIM_DIR/llvm-rc"
ln -sf "$NDK_LLVM_BIN/llvm-ar" "$SHIM_DIR/llvm-ar"

export PATH="$SHIM_DIR:$NDK_LLVM_BIN:$PATH"

# Remove stale broken clang-cl symlink in cargo-xwin cache if present
if [ -L "$HOME/.cache/cargo-xwin/clang-cl" ] && [ ! -e "$HOME/.cache/cargo-xwin/clang-cl" ]; then
  rm -f "$HOME/.cache/cargo-xwin/clang-cl"
fi

echo "==> 1. Compilando BugBrief para Windows x64 (x86_64-pc-windows-msvc via cargo-xwin)..."
cargo xwin build --locked --release --target x86_64-pc-windows-msvc -p bugbrief-desktop --manifest-path "$ROOT_DIR/Cargo.toml"

EXE_SRC="$ROOT_DIR/target/x86_64-pc-windows-msvc/release/bugbrief-desktop.exe"
EXE_OUT="$ROOT_DIR/target/BugBrief_${VERSION}_windows_x64.exe"
cp -f "$EXE_SRC" "$EXE_OUT"

echo "==> 2. Empacotando versão portátil Windows (.zip)..."
WIN_STAGE="$ROOT_DIR/target/BugBrief-Windows-x64"
rm -rf "$WIN_STAGE"
mkdir -p "$WIN_STAGE"
cp -f "$EXE_OUT" "$WIN_STAGE/BugBrief.exe"
cp -f "$ROOT_DIR/.env.example" "$WIN_STAGE/.env.example"
cat > "$WIN_STAGE/LEIA-ME.txt" <<'EOF'
BugBrief — Versão Windows (64-bit)
==================================

1. Copie ".env.example" para ".env" na mesma pasta do BugBrief.exe
   (ou em C:\Users\<seu-usuario>\.bugbrief\.env) e coloque sua DATABASE_URL do Neon.
2. Dê duplo clique em BugBrief.exe!
   - Usa o Microsoft Edge WebView2 nativo do Windows 10/11.
   - Conecta ao seu banco Neon, abre a interface verde e preta, suporta vídeos,
     busca pública (/explorar) e comentários da comunidade.
EOF

ZIP_OUT="$ROOT_DIR/target/BugBrief_${VERSION}_windows_x64.zip"
rm -f "$ZIP_OUT"
python3 - "$WIN_STAGE" "$ZIP_OUT" <<'PY'
import os, sys, zipfile
src, dst = sys.argv[1], sys.argv[2]
with zipfile.ZipFile(dst, "w", compression=zipfile.ZIP_DEFLATED) as zf:
    for root, _, files in os.walk(src):
        for f in files:
            p = os.path.join(root, f)
            zf.write(p, os.path.relpath(p, os.path.dirname(src)))
PY

ls -lh "$EXE_OUT" "$ZIP_OUT"
echo "✅ Versão Windows gerada com sucesso!"
