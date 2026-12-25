#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
GODOT_BIN="${GODOT_BIN:-/home/moony/Downloads/Godot_v4.8-stable_linux.x86_64}"

echo "Building Frizzy Foe Rust GDExtension..."
(cd "$ROOT_DIR" && cargo build)

echo "Launching Frizzy Foe in Godot 4.8..."
exec "$GODOT_BIN" --path "$ROOT_DIR/godot" "$@"
