#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_DIR="$(cd "$SCRIPT_DIR/.." && pwd)"
SYSROOT_IMAGE="j5-dict-linux-builder:bookworm"
CROSS_IMAGE="j5-dict-linux-x64-cross:bookworm"
SYSROOT_VOL="j5-dict-amd64-sysroot"

cd "$PROJECT_DIR"
if [[ ! -d "$PROJECT_DIR/node_modules/.bin" ]]; then
  pnpm install
fi
pnpm run build

if ! docker image inspect "$SYSROOT_IMAGE" >/dev/null 2>&1; then
  echo "[j5-dict] Construyendo sysroot Linux x86_64 ($SYSROOT_IMAGE)..."
  DOCKER_DEFAULT_PLATFORM=linux/amd64 docker build \
    -t "$SYSROOT_IMAGE" \
    -f "$SCRIPT_DIR/Dockerfile.linux-sysroot" \
    "$SCRIPT_DIR"
fi

if ! docker run --rm --platform linux/arm64 -v "$SYSROOT_VOL:/sysroot-vol" debian:bookworm-slim test -f /sysroot-vol/amd64-libs.tar >/dev/null 2>&1; then
  echo "[j5-dict] Empaquetando cabeceras y librerías x86_64 en volumen de caché ($SYSROOT_VOL)..."
  docker run --rm --platform linux/amd64 \
    -v "$SYSROOT_VOL:/sysroot-vol" \
    "$SYSROOT_IMAGE" \
    tar -cf /sysroot-vol/amd64-libs.tar \
      /lib/x86_64-linux-gnu \
      /lib64 \
      /usr/lib/x86_64-linux-gnu \
      /usr/include \
      /usr/share/pkgconfig
fi

if ! docker image inspect "$CROSS_IMAGE" >/dev/null 2>&1; then
  echo "[j5-dict] Construyendo cross-compiler nativo ARM64 -> Linux x86_64 ($CROSS_IMAGE)..."
  DOCKER_DEFAULT_PLATFORM=linux/arm64 docker build \
    -t "$CROSS_IMAGE" \
    -f "$SCRIPT_DIR/Dockerfile.linux" \
    "$SCRIPT_DIR"
fi

mkdir -p "$PROJECT_DIR/releases/linux-x64"

echo "[j5-dict] Compilando binario nativo Linux x86_64 (Manjaro) a velocidad nativa..."
docker run --rm \
  --platform linux/arm64 \
  -v "$PROJECT_DIR:/work" \
  -v "$SYSROOT_VOL:/sysroot-vol:ro" \
  -v j5-dict-linux-cross-cargo:/usr/local/cargo/registry \
  -v j5-dict-linux-cross-target:/linux-target \
  -w /work/src-tauri \
  -e CARGO_TARGET_DIR=/linux-target \
  "$CROSS_IMAGE" \
  bash -c "tar --skip-old-files -xf /sysroot-vol/amd64-libs.tar -C / && rm -rf /lib64 && mkdir -p /lib64 && ln -sf /lib/x86_64-linux-gnu/ld-linux-x86-64.so.2 /lib64/ld-linux-x86-64.so.2 && cargo build --release --features custom-protocol --target x86_64-unknown-linux-gnu && cp /linux-target/x86_64-unknown-linux-gnu/release/j5-dict /work/releases/linux-x64/j5-dict"

chmod +x "$PROJECT_DIR/releases/linux-x64/j5-dict"
echo "[j5-dict] Binario Linux Manjaro (x86_64) listo en: $PROJECT_DIR/releases/linux-x64/j5-dict"
