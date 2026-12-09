# Installation Guide

This guide covers installing **LLM Meter (`v0.2.0-beta.1`)** on Linux desktops (tested on Ubuntu 24.04 GNOME 46, Wayland and X11).

---

## Option 1: Install from GitHub Releases (x86\_64 Binary)

### 1. Ensure runtime libraries are present

On Ubuntu / Debian:

```bash
sudo apt update && sudo apt install -y libgtk-4-1 libadwaita-1-0
```

### 2. Download, verify, and install

```bash
VERSION="v0.2.0-beta.1"
curl -LO "https://github.com/tamzidpeace/llm-meter/releases/download/${VERSION}/llm-meter-${VERSION}-linux-x86_64.tar.gz"
curl -LO "https://github.com/tamzidpeace/llm-meter/releases/download/${VERSION}/SHA256SUMS.txt"

sha256sum -c SHA256SUMS.txt

tar -xzf "llm-meter-${VERSION}-linux-x86_64.tar.gz"
cd "llm-meter-${VERSION}-linux-x86_64"

install -Dm755 llm-meter ~/.local/bin/llm-meter
install -Dm644 data/llm-meter.svg ~/.local/share/icons/hicolor/scalable/apps/llm-meter.svg
mkdir -p ~/.local/share/applications
sed "s|@EXEC@|$HOME/.local/bin/llm-meter|g" data/llm-meter.desktop.in > ~/.local/share/applications/llm-meter.desktop
gtk-update-icon-cache -f -t ~/.local/share/icons/hicolor 2>/dev/null || true
update-desktop-database ~/.local/share/applications 2>/dev/null || true
```

Make sure `~/.local/bin` is in your `PATH` (add `export PATH="$HOME/.local/bin:$PATH"` to `~/.bashrc` or `~/.profile` if needed).

---

## Option 2: Build from Source

### 1. Install system dependencies

- **Ubuntu 24.04 / Debian:**
  ```bash
  sudo apt update && sudo apt install -y libgtk-4-dev libadwaita-1-dev pkg-config build-essential
  ```
- **Fedora:**
  ```bash
  sudo dnf install -y gtk4-devel libadwaita-devel pkgconf-pkg-config gcc
  ```
- **Arch Linux:**
  ```bash
  sudo pacman -S --needed gtk4 libadwaita pkgconf base-devel
  ```

### 2. Install Rust (via `rustup`)

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
source "$HOME/.cargo/env"
```

### 3. Clone and run `./install.sh`

```bash
git clone https://github.com/tamzidpeace/llm-meter.git
cd llm-meter
./install.sh
```

`./install.sh` compiles the release binary (`cargo build --release`) and installs:
- Binary: `~/.local/bin/llm-meter`
- Icon: `~/.local/share/icons/hicolor/scalable/apps/llm-meter.svg`
- Desktop launcher: `~/.local/share/applications/llm-meter.desktop`

---

## Optional Engine: `codexbar` CLI

`z.ai / GLM` works **100% natively in Rust** without `codexbar`.
For **Antigravity, Claude, Gemini, OpenAI Codex, Cursor, Copilot, OpenRouter, and DeepSeek**, install the Linux `codexbar` CLI (tested with **v0.85.0**) from [steipete/CodexBar Releases](https://github.com/steipete/CodexBar/releases) and place `codexbar` on your `PATH` (or configure `general.codexbar_path` in `config.toml`).

Verify `codexbar` works:

```bash
codexbar --version
```

---

## GNOME Top-Bar Tray Extension

LLM Meter uses the StatusNotifierItem (`ksni` + `XAyatanaLabel`) protocol to show `[Provider Logo] 85%` in your top bar.

- **Ubuntu 24.04:** `ubuntu-appindicators@ubuntu.com` is installed and enabled by default.
- **Vanilla GNOME / Fedora / Arch:** install **AppIndicator and KStatusNotifierItem Support** (GNOME extension `appindicatorsupport@rgcjonas.gmail.com`) so the panel indicator appears.

---

## Autostart on Login

You can enable **Start on login** directly inside the **Settings…** page (`Ctrl+,`), which writes `~/.config/autostart/llm-meter.desktop`.

If you prefer LLM Meter to start silently in the top bar on login without popping open the overlay immediately, edit `Exec=` in `~/.config/autostart/llm-meter.desktop` to append `--tray`:

```ini
Exec=/home/YOUR_USER/.local/bin/llm-meter --tray
```

---

## Uninstall

```bash
pkill -x llm-meter || true
rm -f ~/.local/bin/llm-meter
rm -f ~/.local/share/applications/llm-meter.desktop
rm -f ~/.local/share/icons/hicolor/scalable/apps/llm-meter.svg
rm -f ~/.config/autostart/llm-meter.desktop
```

Optionally remove user config, secrets, and cached snapshots:

```bash
rm -rf ~/.config/llm-meter ~/.cache/llm-meter
```
