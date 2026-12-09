#!/usr/bin/env bash
# LLM Watch installer — builds and installs to ~/.local (user-local, no sudo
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

echo "==> Installing binary to $BIN_DIR/llm-watch"
install -D target/release/llm-watch "$BIN_DIR/llm-watch"

echo "==> Installing icon + launcher"
install -Dm644 data/llm-watch.svg "$ICON_DIR/llm-watch.svg"
mkdir -p "$APP_DIR"
sed "s|@EXEC@|$BIN_DIR/llm-watch|g" data/llm-watch.desktop.in > "$APP_DIR/llm-watch.desktop"

command -v gtk-update-icon-cache >/dev/null && gtk-update-icon-cache -f -t "$HOME/.local/share/icons/hicolor" || true
command -v update-desktop-database >/dev/null && update-desktop-database "$APP_DIR" || true

command -v codexbar >/dev/null || {
    echo "" >&2
    echo "NOTE: 'codexbar' CLI not found on PATH — LLM Watch needs it as its data engine for non-z.ai providers." >&2
    echo "      Install it from https://github.com/steipete/CodexBar (Linux releases), then:" >&2
    echo "        printf '%s' 'YOUR_ZAI_KEY' | codexbar config set-api-key --provider zai --stdin" >&2
} || true

echo ""
echo "Done. Run: llm-watch   (or find 'LLM Watch' in your app grid)"
