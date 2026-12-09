#!/usr/bin/env bash
# LLM Meter installer — builds and installs to ~/.local (user-local, no sudo
# needed beyond the build deps in the README).
set -euo pipefail

cd "$(dirname "$0")"

command -v cargo >/dev/null || {
    echo "cargo not found — install Rust via rustup first (see README)." >&2
    exit 1
}

echo "==> Building (release)"
cargo build --release

BIN_DIR="$HOME/.local/bin"
APP_DIR="$HOME/.local/share/applications"
ICON_DIR="$HOME/.local/share/icons/hicolor/scalable/apps"
AUTOSTART_DIR="$HOME/.config/autostart"

echo "==> Installing binary to $BIN_DIR/llm-meter"
install -D target/release/llm-meter "$BIN_DIR/llm-meter"

echo "==> Installing icon + launcher"
install -D data/llm-meter.svg "$ICON_DIR/llm-meter.svg"
mkdir -p "$APP_DIR"
sed "s|@EXEC@|$BIN_DIR/llm-meter|g" data/llm-meter.desktop.in > "$APP_DIR/llm-meter.desktop"

command -v update-desktop-database >/dev/null && update-desktop-database "$APP_DIR" || true

echo "==> Writing autostart entry ($AUTOSTART_DIR)"
mkdir -p "$AUTOSTART_DIR"
sed "s|@EXEC@|$BIN_DIR/llm-meter|g" data/llm-meter.desktop.in > "$AUTOSTART_DIR/llm-meter.desktop"

command -v codexbar >/dev/null || {
    echo "" >&2
    echo "NOTE: 'codexbar' CLI not found on PATH — LLM Meter needs it as its data engine." >&2
    echo "      Install it from https://github.com/steipete/CodexBar (Linux releases), then:" >&2
    echo "        printf '%s' 'YOUR_ZAI_KEY' | codexbar config set-api-key --provider zai --stdin" >&2
} || true

echo ""
echo "Done. Run: llm-meter   (or find 'LLM Meter' in your app grid)"
