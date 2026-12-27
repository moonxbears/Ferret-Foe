#!/usr/bin/env bash
set -euo pipefail

# Build Frizzy Foe for iOS / iPad 10th gen (arm64) on macOS (local Mac or GitHub Actions macos-15).
# Produces either:
#   --mode unsigned  -> dist/ios/FrizzyFoe-iPad-10thGen-unsigned.ipa (for SideStore / AltStore / Sideloadly)
#   --mode signed    -> dist/ios/FrizzyFoe.ipa via xcodebuild archive + ExportOptions.plist
#
# Usage:
#   ./scripts/build_ios.sh [--mode unsigned|signed] [--export-options path/to/ExportOptions.plist]

MODE="unsigned"
EXPORT_OPTIONS=""

while [[ $# -gt 0 ]]; do
  case "$1" in
    --mode) MODE="${2:-}"; shift 2 ;;
    --export-options) EXPORT_OPTIONS="${2:-}"; shift 2 ;;
    *) echo "Unknown arg: $1" >&2; exit 2 ;;
  esac
done

if [[ "$(uname -s)" != "Darwin" ]]; then
  echo "ERROR: iOS builds require macOS + Xcode (run on a Mac or via .github/workflows/release.yml)." >&2
  exit 1
fi

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
GODOT_BIN="${GODOT_BIN:-godot}"
BUILD_DIR="$ROOT_DIR/build/ios"
OUT_DIR="$ROOT_DIR/dist/ios"
XCFRAMEWORK_OUT="$ROOT_DIR/godot/ios/frizzy_foe.xcframework"
STATIC_LIB="$ROOT_DIR/godot/.cargo-target/aarch64-apple-ios/release/libfrizzy_foe.a"
PRESETS_FILE="$ROOT_DIR/godot/export_presets.cfg"
PRESETS_BACKUP=""

cleanup() {
  if [[ -n "$PRESETS_BACKUP" && -f "$PRESETS_BACKUP" ]]; then
    mv -f "$PRESETS_BACKUP" "$PRESETS_FILE"
  fi
}
trap cleanup EXIT

if [[ "$MODE" == "signed" && -n "${APPLE_TEAM_ID:-}" ]]; then
  PRESETS_BACKUP="$(mktemp)"
  cp "$PRESETS_FILE" "$PRESETS_BACKUP"
  python3 - "$PRESETS_FILE" "$APPLE_TEAM_ID" <<'PY'
import re, sys
path, team_id = sys.argv[1], sys.argv[2]
with open(path, "r", encoding="utf-8") as f:
    text = f.read()
text = re.sub(
    r'application/app_store_team_id="[^"]*"',
    f'application/app_store_team_id="{team_id}"',
    text,
)
with open(path, "w", encoding="utf-8") as f:
    f.write(text)
PY
fi

echo "1/5 Building Rust staticlib for aarch64-apple-ios..."
(cd "$ROOT_DIR" && cargo build --release --target aarch64-apple-ios)

echo "2/5 Wrapping libfrizzy_foe.a into frizzy_foe.xcframework..."
rm -rf "$XCFRAMEWORK_OUT"
mkdir -p "$(dirname "$XCFRAMEWORK_OUT")"
xcodebuild -create-xcframework \
  -library "$STATIC_LIB" \
  -output "$XCFRAMEWORK_OUT"

echo "3/5 Importing Godot project assets (ETC2/ASTC & xcframework)..."
"$GODOT_BIN" --headless --path "$ROOT_DIR/godot" --import --quit

echo "4/5 Exporting Xcode project from Godot 4.8..."
rm -rf "$BUILD_DIR"
mkdir -p "$BUILD_DIR" "$OUT_DIR"
"$GODOT_BIN" --headless --path "$ROOT_DIR/godot" --export-release "iOS" "$BUILD_DIR/FrizzyFoe.xcodeproj"

XCODEPROJ="$BUILD_DIR/FrizzyFoe.xcodeproj"
if [[ ! -d "$XCODEPROJ" ]]; then
  echo "ERROR: Godot did not emit $XCODEPROJ" >&2
  exit 1
fi

echo "5/5 Building iOS IPA (mode=$MODE)..."
xcodebuild -version
xcodebuild -showsdks
LIB_INSIDE_APP="$(find "$BUILD_DIR" -name 'libfrizzy_foe.a' | head -n 1 || true)"
XCCONFIG_FILE="$BUILD_DIR/gdext.xcconfig"
if [[ -n "$LIB_INSIDE_APP" ]]; then
  echo "Using force_load on: $LIB_INSIDE_APP"
  cat > "$XCCONFIG_FILE" <<EOF
OTHER_LDFLAGS = \$(inherited) -ObjC -Wl,-u,_gdext_rust_init -Wl,-force_load,"${LIB_INSIDE_APP}"
EOF
else
  echo "WARNING: libfrizzy_foe.a not found under $BUILD_DIR; relying on -ObjC -Wl,-u,_gdext_rust_init"
  cat > "$XCCONFIG_FILE" <<'EOF'
OTHER_LDFLAGS = $(inherited) -ObjC -Wl,-u,_gdext_rust_init
EOF
fi
cat "$XCCONFIG_FILE"

SCHEME="$(xcodebuild -list -project "$XCODEPROJ" | awk '/Schemes:/{flag=1; next} flag && NF{print $1; exit}')"
SCHEME="${SCHEME:-FrizzyFoe}"
echo "Detected Xcode scheme: $SCHEME"

if [[ "$MODE" == "unsigned" ]]; then
  xcodebuild build \
    -project "$XCODEPROJ" \
    -scheme "$SCHEME" \
    -configuration Release \
    -destination "generic/platform=iOS" \
    -derivedDataPath "$BUILD_DIR/DerivedData" \
    -xcconfig "$XCCONFIG_FILE" \
    DEVELOPMENT_TEAM="" \
    CODE_SIGNING_ALLOWED=NO \
    CODE_SIGNING_REQUIRED=NO \
    CODE_SIGN_IDENTITY=""

  APP_PATH="$(find "$BUILD_DIR/DerivedData/Build/Products/Release-iphoneos" -maxdepth 1 -name '*.app' | head -n 1)"
  if [[ -z "$APP_PATH" ]]; then
    echo "ERROR: Built .app bundle not found" >&2
    exit 1
  fi
  PAYLOAD_DIR="$BUILD_DIR/Payload"
  rm -rf "$PAYLOAD_DIR"
  mkdir -p "$PAYLOAD_DIR"
  cp -R "$APP_PATH" "$PAYLOAD_DIR/"
  IPA_OUT="$OUT_DIR/FrizzyFoe-iPad-10thGen-unsigned.ipa"
  rm -f "$IPA_OUT"
  (cd "$BUILD_DIR" && zip -r -y "$IPA_OUT" Payload)
  ls -lh "$IPA_OUT"
  echo "Unsigned iPad 10th gen IPA ready: $IPA_OUT"
elif [[ "$MODE" == "signed" ]]; then
  if [[ -z "$EXPORT_OPTIONS" || ! -f "$EXPORT_OPTIONS" ]]; then
    echo "ERROR: --mode signed requires --export-options <ExportOptions.plist>" >&2
    exit 1
  fi
  ARCHIVE_PATH="$BUILD_DIR/FrizzyFoe.xcarchive"
  xcodebuild archive \
    -project "$XCODEPROJ" \
    -scheme "$SCHEME" \
    -configuration Release \
    -destination "generic/platform=iOS" \
    -archivePath "$ARCHIVE_PATH" \
    -xcconfig "$XCCONFIG_FILE"
  xcodebuild -exportArchive \
    -archivePath "$ARCHIVE_PATH" \
    -exportPath "$OUT_DIR" \
    -exportOptionsPlist "$EXPORT_OPTIONS"
  ls -lh "$OUT_DIR"
else
  echo "ERROR: Invalid --mode '$MODE' (expected unsigned or signed)" >&2
  exit 2
fi
