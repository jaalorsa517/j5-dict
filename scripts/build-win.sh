#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_DIR="$(cd "$SCRIPT_DIR/.." && pwd)"

export PATH="/opt/homebrew/opt/rustup/bin:/opt/homebrew/opt/llvm/bin:/opt/homebrew/bin:$HOME/.cargo/bin:$PATH"

cd "$PROJECT_DIR"
if [[ ! -d "$PROJECT_DIR/node_modules/.bin" ]]; then
  pnpm install
fi
pnpm run build

cargo-xwin xwin build --release --features custom-protocol --target x86_64-pc-windows-msvc --manifest-path src-tauri/Cargo.toml

mkdir -p "$PROJECT_DIR/releases/windows-x64"
cp "$PROJECT_DIR/src-tauri/target/x86_64-pc-windows-msvc/release/j5-dict.exe" "$PROJECT_DIR/releases/windows-x64/j5-dict.exe"
echo "[j5-dict] Ejecutable Windows listo en: $PROJECT_DIR/releases/windows-x64/j5-dict.exe"
