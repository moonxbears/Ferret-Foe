#!/usr/bin/env bash
set -euo pipefail

# Build Rust arm64-v8a GDExtension (.so), verify 16 KB ELF alignment (Google Play API 35+),
# stage it into godot/bin/android/arm64-v8a/<profile>/, patch AndroidManifest.xml with
# largeHeap="true" (when godot/android/build exists), export APK or AAB via Godot 4.8,
# and verify final APK alignment (zipalign -P 16 4) + signature (apksigner verify).
#
# Usage:
#   ./scripts/build_android.sh [debug|release] [apk|aab] [output_path]
#
# Release signing env vars (passed directly to Godot's Gradle exporter):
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
# Keep ANDROID_NDK_ROOT aligned with ANDROID_NDK_HOME so cargo-ndk uses the requested NDK cleanly.
export ANDROID_NDK_ROOT="$ANDROID_NDK_HOME"

# Ensure Godot never scans res://android/build/ and inject android:largeHeap="true" canonically.
if [[ -d "$ROOT_DIR/godot/android" ]]; then
  touch "$ROOT_DIR/godot/android/.gdignore"
fi
MANIFEST_PATHS=(
  "$ROOT_DIR/godot/android/build/AndroidManifest.xml"
  "$ROOT_DIR/godot/android/build/src/main/AndroidManifest.xml"
)
FOUND_MANIFEST=0
for MANIFEST_XML in "${MANIFEST_PATHS[@]}"; do
  if [[ -f "$MANIFEST_XML" ]]; then
    FOUND_MANIFEST=1
    python3 - "$MANIFEST_XML" <<'PY'
from pathlib import Path
import re, sys

path = Path(sys.argv[1])
text = path.read_text(encoding="utf-8")
# Match the real <application ...> opening tag outside XML comments.
parts = re.split(r"(<!--.*?-->)", text, flags=re.DOTALL)
patched = False
for i in range(0, len(parts), 2):
    if re.search(r"<application\b[^>]*android:largeHeap=", parts[i]):
        print(f"largeHeap already set in {path}")
        sys.exit(0)
    updated, count = re.subn(
        r"<application\b",
        '<application android:largeHeap="true"',
        parts[i],
        count=1,
    )
    if count:
        parts[i] = updated
        patched = True
        break
if not patched:
    print(f"ERROR: Could not find <application> tag in {path}", file=sys.stderr)
    sys.exit(1)
path.write_text("".join(parts), encoding="utf-8")
print(f"Patched android:largeHeap=\"true\" in {path}")
PY
  fi
done
if [[ "$FOUND_MANIFEST" -eq 0 ]]; then
  echo "Note: No AndroidManifest.xml template found under godot/android/build/; skipping largeHeap patch."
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
  LOAD_LINES="$("$READELF" --segments "$STAGE_DIR/libfrizzy_foe.so" | grep LOAD)"
  echo "$LOAD_LINES"
  BAD_LOAD="$(echo "$LOAD_LINES" | grep -v '0x4000$' || true)"
  if [[ -n "$BAD_LOAD" ]]; then
    echo "ERROR: Found LOAD segment(s) not aligned to 0x4000 (16 KB):" >&2
    echo "$BAD_LOAD" >&2
    exit 1
  fi
fi

EXPORT_FLAG="--export-release"
if [[ "$MODE" == "debug" ]]; then
  EXPORT_FLAG="--export-debug"
fi

echo "Exporting $OUT_FILE (preset='$PRESET_NAME') via Godot..."
"$GODOT_BIN" --headless --path "$ROOT_DIR/godot" "$EXPORT_FLAG" "$PRESET_NAME" "$OUT_FILE"

if [[ "$FORMAT" == "apk" ]]; then
  SDK_DIR="${ANDROID_HOME:-${ANDROID_SDK_ROOT:-}}"
  BUILD_TOOLS_DIR=""
  if [[ -n "$SDK_DIR" && -d "$SDK_DIR/build-tools" ]]; then
    if [[ -d "$SDK_DIR/build-tools/36.1.0" ]]; then
      BUILD_TOOLS_DIR="$SDK_DIR/build-tools/36.1.0"
    else
      BUILD_TOOLS_DIR="$(find "$SDK_DIR/build-tools" -mindepth 1 -maxdepth 1 -type d | sort -V | tail -n 1 || true)"
    fi
  fi
  if [[ -z "$BUILD_TOOLS_DIR" ]]; then
    echo "ERROR: Could not locate Android SDK build-tools for zipalign/apksigner verification." >&2
    exit 1
  fi
  echo "Verifying 16 KB zipalign via $BUILD_TOOLS_DIR/zipalign..."
  "$BUILD_TOOLS_DIR/zipalign" -c -P 16 4 "$OUT_FILE"
  echo "Verifying APK signature via $BUILD_TOOLS_DIR/apksigner..."
  "$BUILD_TOOLS_DIR/apksigner" verify --verbose --min-sdk-version 24 "$OUT_FILE"
fi

ls -lh "$OUT_FILE"
