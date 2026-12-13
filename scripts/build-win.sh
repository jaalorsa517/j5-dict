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

PORTABLE_STAGE="$(mktemp -d)"
trap 'rm -rf "$PORTABLE_STAGE"' EXIT
cp "$PROJECT_DIR/releases/windows-x64/j5-dict.exe" "$PORTABLE_STAGE/j5-dict.exe"
: > "$PORTABLE_STAGE/portable.flag"
cat <<'EOF' > "$PORTABLE_STAGE/LEEME.txt"
j5-dict — Versión Portátil (Windows x64)
========================================

1. Descomprime esta carpeta en cualquier ubicación con permisos de escritura.
2. Ejecuta j5-dict.exe (no requiere instalación ni permisos de administrador).
3. Mientras exista el archivo 'portable.flag' junto a j5-dict.exe, tu configuración,
   diccionario personal e historial se guardarán dentro de la subcarpeta 'data/'.

Soporte y actualizaciones: https://github.com/jaalorsa517/j5-dict/releases
EOF

PORTABLE_ZIP="$PROJECT_DIR/releases/windows-x64/j5-dict-windows-x64-portable.zip"
rm -f "$PORTABLE_ZIP"
(cd "$PORTABLE_STAGE" && zip -q -r "$PORTABLE_ZIP" j5-dict.exe portable.flag LEEME.txt)

echo "[j5-dict] Ejecutable Windows listo en: $PROJECT_DIR/releases/windows-x64/j5-dict.exe"
echo "[j5-dict] Paquete portátil Windows listo en: $PORTABLE_ZIP"
