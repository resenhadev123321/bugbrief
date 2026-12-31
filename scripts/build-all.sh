#!/usr/bin/env bash
set -euo pipefail

echo "==> 1. Rodando testes unitários e de segurança Rust (core, cli, server)..."
cargo test --workspace --exclude bugbrief-desktop

echo "==> 2. Compilando CLI nativa (bugbrief-cli) e Servidor (bugbrief-server)..."
cargo build -p bugbrief-cli -p bugbrief-server

echo "✅ Workspace Rust compilado e verificado com sucesso!"
