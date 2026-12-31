#!/usr/bin/env bash
set -euo pipefail

echo "==> 1. Rodando testes Rust (core, cli, server)..."
cargo test --workspace

echo "==> 2. Compilando bugbrief-wasm para wasm32-unknown-unknown (release)..."
cargo build -p bugbrief-wasm --target wasm32-unknown-unknown --release

echo "==> 3. Compilando CLI nativa (debug)..."
cargo build -p bugbrief-cli

echo "==> 4. Compilando Extensão Chrome MV3 (TypeScript + esbuild + WASM)..."
(cd extension && npm run typecheck && npm run build)

echo "==> 5. Rodando testes de paridade CLI <-> Extensão WASM..."
node --test tests/parity.test.mjs

echo "✅ Tudo compilado e verificado com sucesso!"
