#!/usr/bin/env bash
set -euo pipefail

# Build and export Frizzy Foe for Linux x86_64.
# Usage:
#   ./scripts/build_linux.sh              # native release build + Godot export
#   ./scripts/build_linux.sh --portable   # cargo-zigbuild targeting glibc 2.31 (Steam Sniper / older distros)

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
GODOT_BIN="${GODOT_BIN:-/home/moony/Downloads/Godot_v4.8-stable_linux.x86_64}"
OUT_DIR="$ROOT_DIR/dist/linux"
PORTABLE=0

for arg in "$@"; do
  case "$arg" in
    --portable) PORTABLE=1 ;;
    *) echo "Unknown flag: $arg" >&2; exit 2 ;;
  esac
done

mkdir -p "$OUT_DIR"

if [[ "$PORTABLE" -eq 1 ]]; then
  if command -v cargo-zigbuild >/dev/null 2>&1; then
    echo "Building portable Linux x86_64 release (.so targeting glibc 2.31 via cargo-zigbuild)..."
    (cd "$ROOT_DIR" && cargo zigbuild --release --target x86_64-unknown-linux-gnu.2.31)
    cp "$ROOT_DIR/godot/.cargo-target/x86_64-unknown-linux-gnu/release/libfrizzy_foe.so" \
       "$ROOT_DIR/godot/.cargo-target/release/libfrizzy_foe.so"
  else
    echo "cargo-zigbuild not found; install zig + cargo-zigbuild or build inside a Steam Sniper/Debian 11 container." >&2
    exit 1
  fi
else
  echo "Building native Linux x86_64 release (.so)..."
  (cd "$ROOT_DIR" && cargo build --release)
fi

SO_PATH="$ROOT_DIR/godot/.cargo-target/release/libfrizzy_foe.so"
if command -v readelf >/dev/null 2>&1; then
  MAX_GLIBC="$(readelf -V "$SO_PATH" | grep -oE 'GLIBC_[0-9]+\.[0-9]+' | sort -Vu | tail -n 1 || true)"
  echo "Max required glibc symbol: ${MAX_GLIBC:-unknown}"
  if [[ "$PORTABLE" -eq 1 && -n "$MAX_GLIBC" ]]; then
    if [[ "$(printf '%s\nGLIBC_2.31\n' "$MAX_GLIBC" | sort -V | tail -n 1)" != "GLIBC_2.31" ]]; then
      echo "ERROR: portable build requires > GLIBC_2.31 ($MAX_GLIBC)" >&2
      exit 1
    fi
  fi
fi

echo "Exporting Linux release via Godot..."
"$GODOT_BIN" --headless --path "$ROOT_DIR/godot" --export-release "Linux" "$OUT_DIR/frizzy_foe.x86_64"
chmod +x "$OUT_DIR/frizzy_foe.x86_64"
ls -lh "$OUT_DIR"
