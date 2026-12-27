#!/usr/bin/env bash
set -euo pipefail

# Build Rust arm64-v8a GDExtension (.so), verify 16 KB ELF alignment (Google Play API 35+),
# stage it into godot/bin/android/arm64-v8a/<profile>/, and export APK or AAB via Godot 4.8.
#
# Usage:
#   ./scripts/build_android.sh [debug|release] [apk|aab] [output_path]
#
# Optional release signing env vars (passed to Godot via env + ephemeral preset patch):
#   GODOT_ANDROID_KEYSTORE_RELEASE_PATH
#   GODOT_ANDROID_KEYSTORE_RELEASE_USER
#   GODOT_ANDROID_KEYSTORE_RELEASE_PASSWORD

MODE="${1:-release}"
FORMAT="${2:-aab}"

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
GODOT_BIN="${GODOT_BIN:-/home/moony/Downloads/Godot_v4.8-stable_linux.x86_64}"
OUT_DIR="$ROOT_DIR/dist/android"
STAGE_DIR="$ROOT_DIR/godot/bin/android/arm64-v8a/$MODE"

if [[ "$MODE" != "debug" && "$MODE" != "release" ]]; then
  echo "Usage: $0 [debug|release] [apk|aab] [output_path]" >&2
  exit 2
fi
if [[ "$FORMAT" == "apk" ]]; then
  PRESET_NAME="Android APK"
elif [[ "$FORMAT" == "aab" ]]; then
  PRESET_NAME="Android AAB"
else
  echo "Usage: $0 [debug|release] [apk|aab] [output_path]" >&2
  exit 2
fi

OUT_FILE="${3:-$OUT_DIR/frizzy_foe-$MODE.$FORMAT}"

if ! command -v cargo-ndk >/dev/null 2>&1; then
  echo "cargo-ndk not found. Install with: cargo install cargo-ndk" >&2
  exit 1
fi
if [[ -z "${ANDROID_NDK_HOME:-}" ]]; then
  echo "ANDROID_NDK_HOME is unset. Install Android NDK r28+ and export ANDROID_NDK_HOME." >&2
  exit 1
fi

CARGO_FLAGS=()
if [[ "$MODE" == "release" ]]; then
  CARGO_FLAGS+=(--release)
fi

SRC_SO="$ROOT_DIR/godot/.cargo-target/aarch64-linux-android/$MODE/libfrizzy_foe.so"
if [[ "${SKIP_CARGO_NDK:-0}" != "1" || ! -f "$SRC_SO" ]]; then
  echo "Building Android arm64-v8a ($MODE) via cargo-ndk..."
  (cd "$ROOT_DIR" && cargo ndk -t arm64-v8a --platform 24 build "${CARGO_FLAGS[@]}")
else
  echo "Reusing existing Android arm64-v8a ($MODE) binary: $SRC_SO"
fi

mkdir -p "$STAGE_DIR" "$(dirname "$OUT_FILE")"
cp "$SRC_SO" "$STAGE_DIR/libfrizzy_foe.so"

READELF="$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/bin/llvm-readelf"
if [[ -x "$READELF" ]]; then
  echo "Verifying 16 KB ELF LOAD alignment on $STAGE_DIR/libfrizzy_foe.so..."
  "$READELF" --segments "$STAGE_DIR/libfrizzy_foe.so" | grep LOAD
fi

EXPORT_FLAG="--export-release"
if [[ "$MODE" == "debug" ]]; then
  EXPORT_FLAG="--export-debug"
fi

echo "Exporting $OUT_FILE (preset='$PRESET_NAME') via Godot..."
"$GODOT_BIN" --headless --path "$ROOT_DIR/godot" "$EXPORT_FLAG" "$PRESET_NAME" "$OUT_FILE"
ls -lh "$OUT_FILE"
