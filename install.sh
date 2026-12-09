#!/usr/bin/env bash
# LLM Watch installer — installs llm-watch (pre-built tarball OR source build)
# and automatically installs the codexbar CLI engine if missing.
set -euo pipefail

cd "$(dirname "$0")"

BIN_DIR="$HOME/.local/bin"
LIB_DIR="$HOME/.local/lib/codexbar-cli"
APP_DIR="$HOME/.local/share/applications"
ICON_DIR="$HOME/.local/share/icons/hicolor/scalable/apps"
CODEXBAR_VERSION="${CODEXBAR_VERSION:-v0.85.0}"

fetch_file() {
    local url="$1"
    local dest="$2"
    if command -v curl >/dev/null 2>&1; then
        curl -fsSL "$url" -o "$dest"
    elif command -v wget >/dev/null 2>&1; then
        wget -qO "$dest" "$url"
    else
        return 127
    fi
}

install_codexbar_if_missing() {
    if [[ "${SKIP_CODEXBAR:-0}" == "1" ]]; then
        echo "==> Skipping codexbar CLI install (SKIP_CODEXBAR=1)"
        return 0
    fi

    if command -v codexbar >/dev/null 2>&1 \
        || [[ -x "$BIN_DIR/codexbar" ]] \
        || [[ -x "$LIB_DIR/codexbar" ]]; then
        echo "==> codexbar CLI already installed"
        return 0
    fi

    local raw_arch arch
    raw_arch="$(uname -m)"
    case "$raw_arch" in
        x86_64|amd64) arch="x86_64" ;;
        aarch64|arm64) arch="aarch64" ;;
        *)
            echo "NOTE: Unsupported architecture '$raw_arch' for automatic codexbar CLI install." >&2
            echo "      Install it manually from https://github.com/steipete/CodexBar/releases" >&2
            return 0
            ;;
    esac

    local pkg="CodexBarCLI-${CODEXBAR_VERSION}-linux-${arch}.tar.gz"
    local base_url="https://github.com/steipete/CodexBar/releases/download/${CODEXBAR_VERSION}"
    local tmp_dir
    tmp_dir="$(mktemp -d)"

    echo "==> codexbar CLI not found — downloading ${pkg} (${CODEXBAR_VERSION})"
    if ! fetch_file "${base_url}/${pkg}" "${tmp_dir}/${pkg}" \
        || ! fetch_file "${base_url}/${pkg}.sha256" "${tmp_dir}/${pkg}.sha256"; then
        rm -rf "$tmp_dir"
        echo "WARNING: Failed to download codexbar CLI (offline or curl/wget missing)." >&2
        echo "         z.ai / GLM still works natively; install codexbar later from:" >&2
        echo "         https://github.com/steipete/CodexBar/releases" >&2
        return 0
    fi

    if command -v sha256sum >/dev/null 2>&1; then
        if ! (cd "$tmp_dir" && sha256sum -c "${pkg}.sha256" >/dev/null 2>&1); then
            # Fallback if upstream .sha256 ever contains only a bare hex digest.
            local expected actual
            expected="$(awk '{print $1}' "${tmp_dir}/${pkg}.sha256")"
            actual="$(sha256sum "${tmp_dir}/${pkg}" | awk '{print $1}')"
            if [[ -z "$expected" || "$expected" != "$actual" ]]; then
                rm -rf "$tmp_dir"
                echo "WARNING: codexbar CLI SHA-256 verification failed — skipping auto-install." >&2
                return 0
            fi
        fi
    fi

    mkdir -p "$tmp_dir/extract"
    if ! tar -xzf "${tmp_dir}/${pkg}" -C "$tmp_dir/extract"; then
        rm -rf "$tmp_dir"
        echo "WARNING: Failed to extract ${pkg} — skipping codexbar CLI auto-install." >&2
        return 0
    fi

    local bin_found
    bin_found="$(find "$tmp_dir/extract" \( -type f -o -type l \) \( -name "CodexBarCLI" -o -name "codexbar" \) | head -n1 || true)"
    if [[ -z "$bin_found" ]]; then
        rm -rf "$tmp_dir"
        echo "WARNING: Could not find CodexBarCLI binary in ${pkg} — skipping." >&2
        return 0
    fi

    local src_dir
    src_dir="$(dirname "$bin_found")"
    mkdir -p "$LIB_DIR" "$BIN_DIR"
    cp -a "$src_dir"/. "$LIB_DIR/"
    if [[ -e "$LIB_DIR/CodexBarCLI" && ! -e "$LIB_DIR/codexbar" ]]; then
        ln -sf CodexBarCLI "$LIB_DIR/codexbar"
    fi
    ln -sf "$LIB_DIR/codexbar" "$BIN_DIR/codexbar"

    rm -rf "$tmp_dir"
    echo "==> Installed codexbar CLI to $BIN_DIR/codexbar"
}

SRC_BIN=""
if [[ -x "./llm-watch" && ! -f "./Cargo.toml" ]]; then
    echo "==> Using pre-built binary (./llm-watch)"
    SRC_BIN="./llm-watch"
else
    command -v cargo >/dev/null || {
        echo "cargo not found — install Rust via rustup first (see README), or use a release tarball." >&2
        exit 1
    }
    echo "==> Building (release)"
    cargo build --release
    SRC_BIN="target/release/llm-watch"
fi

echo "==> Installing binary to $BIN_DIR/llm-watch"
install -Dm755 "$SRC_BIN" "$BIN_DIR/llm-watch"

echo "==> Installing icon + launcher"
install -Dm644 data/llm-watch.svg "$ICON_DIR/llm-watch.svg"
mkdir -p "$APP_DIR"
sed "s|@EXEC@|$BIN_DIR/llm-watch|g" data/llm-watch.desktop.in > "$APP_DIR/llm-watch.desktop"

command -v gtk-update-icon-cache >/dev/null && gtk-update-icon-cache -f -t "$HOME/.local/share/icons/hicolor" || true
command -v update-desktop-database >/dev/null && update-desktop-database "$APP_DIR" || true

install_codexbar_if_missing

echo ""
echo "Done. Run: llm-watch   (or find 'LLM Watch' in your app grid)"
