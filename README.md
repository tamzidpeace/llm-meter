# LLM Watch (`v0.2.0-beta.3`)

A native Linux GTK4 / libadwaita AI usage & cost watch modeled after macOS [CodexBar](https://github.com/steipete/CodexBar) — built for GNOME / Wayland & X11 desktops, combining a borderless CodexBar-style popover overlay with a top-bar `[Logo] 85%` panel indicator.

Powered by a **hybrid engine**:
- **Native Rust HTTPS client for `z.ai / GLM`** (`api.z.ai` monitor endpoints for 5-hour + MCP quotas, tool breakdown, 24h hourly tokens, and 30d daily tokens)
- **[`codexbar` CLI](https://github.com/steipete/CodexBar)** for Antigravity, Claude, Gemini, OpenAI Codex, Cursor, GitHub Copilot, OpenRouter, and DeepSeek

![LLM Watch](data/llm-watch.svg)

## Screenshots

| Overview | Antigravity | z.ai / GLM |
|---|---|---|
| ![Overview](docs/screenshots/overview.png) | ![Antigravity](docs/screenshots/antigravity.png) | ![z.ai / GLM](docs/screenshots/zai.png) |

## Highlights (`v0.2.0-beta.3` Beta)

- **Top-Bar Panel Indicator (`[Logo] 85%`)** — Displays the tightest active provider's vector logo + status dot and crisp `XAyatanaLabel` percentage (`85%`) in the GNOME top bar via StatusNotifierItem.
- **Borderless Overlay Popover** — Compact `356×660` undecorated overlay with icon-above-label tabs (`Overview` + enabled providers with colored accent underlines), crossfade transitions, outside-focus auto-dismiss, and pinned `Refresh` / `Settings…` / `Quit` footer rows.
- **Cairo Vector Logos** — Custom crisp vector icons for all 9 curated providers plus `Overview` and `Settings`.
- **Token & AI Cost Radar** — 30-Day Overview (`Est. Spend` + `Tokens`), clickable provider cards, `Today` / `30d` / `30d tokens` / `Requests` grid, interactive 24h hourly & 30d daily bar charts with hover readouts, rolling `Recent windows`, per-model breakdowns, and `Projects · 30d`.
- **Pace-Marker Quota Bars** — Thin `6px` rounded progress bars with vertical expected-pace ticks and reserve/pace captions (`"40% in reserve · Lasts until reset"`).
- **Live Provider Toggles** — Enable or disable any of the 9 curated providers in `Settings…`; tabs and background pollers start/stop immediately without restarting.

## Quick Install

### Option A: Pre-built Linux x86\_64 Binary (Recommended)

Download the latest beta tarball from [GitHub Releases](https://github.com/tamzidpeace/llm-watch/releases/tag/v0.2.0-beta.3):

```bash
curl -LO https://github.com/tamzidpeace/llm-watch/releases/download/v0.2.0-beta.3/llm-watch-v0.2.0-beta.3-linux-x86_64.tar.gz
curl -LO https://github.com/tamzidpeace/llm-watch/releases/download/v0.2.0-beta.3/SHA256SUMS.txt
sha256sum -c SHA256SUMS.txt

tar -xzf llm-watch-v0.2.0-beta.3-linux-x86_64.tar.gz
cd llm-watch-v0.2.0-beta.3-linux-x86_64
install -Dm755 llm-watch ~/.local/bin/llm-watch
install -Dm644 data/llm-watch.svg ~/.local/share/icons/hicolor/scalable/apps/llm-watch.svg
mkdir -p ~/.local/share/applications
sed "s|@EXEC@|$HOME/.local/bin/llm-watch|g" data/llm-watch.desktop.in > ~/.local/share/applications/llm-watch.desktop
gtk-update-icon-cache -f -t ~/.local/share/icons/hicolor 2>/dev/null || true
```

Runtime requirements: GTK4 (`libgtk-4-1`), libadwaita (`libadwaita-1-0`), GNOME AppIndicator extension (enabled by default on Ubuntu), and optionally `codexbar` on `PATH` for non-z.ai providers.

### Option B: Build from Source

```bash
sudo apt install -y libgtk-4-dev libadwaita-1-dev pkg-config
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
git clone https://github.com/tamzidpeace/llm-watch.git
cd llm-watch
./install.sh
```

See [docs/INSTALL.md](docs/INSTALL.md) for Fedora, Arch Linux, autostart setup (`--tray`), and uninstall steps.

## Usage & Shortcuts

```bash
llm-watch              # Start and open the overlay window
llm-watch --tray       # Start silently in the top bar (ideal for login autostart)
llm-watch --fake-data  # Preview UI using bundled fixtures (no CLI/network needed)
```

- **Toggle overlay:** Middle-click or double-click the top-bar icon, or select **Open / Hide Overlay** from its menu (`left-click` opens the menu on Ubuntu AppIndicator).
- **Keyboard shortcuts:** `Esc` hide overlay · `Ctrl+R` refresh all · `Ctrl+,` Settings · `Ctrl+Q` quit.

## Curated Providers

| Category | Provider IDs | Auth / Setup |
|----------|-------------|--------------|
| **Core** (enabled by default) | `antigravity`, `zai`, `claude`, `gemini` | Antigravity IDE/CLI, z.ai API key (Settings / `Z_AI_API_KEY`), `claude` CLI, `gemini` CLI |
| **Popular** (toggle in Settings) | `codex`, `cursor`, `copilot`, `openrouter`, `deepseek` | Delegated via `codexbar` CLI |

Detailed per-provider setup and metrics live in [docs/PROVIDERS.md](docs/PROVIDERS.md).

## Documentation

- [Installation Guide](docs/INSTALL.md) — GitHub Release install, distro build dependencies, autostart, uninstall
- [Providers Guide](docs/PROVIDERS.md) — Core & popular provider setup, native vs CLI engine, available charts
- [Configuration Reference](docs/CONFIGURATION.md) — `config.toml`, `secrets.toml` (`0600`), cache, CLI flags, shortcuts
- [Troubleshooting](docs/TROUBLESHOOTING.md) — AppIndicator icon/label checks, Wayland behavior, `codexbar diagnose`
- [Changelog](CHANGELOG.md) — Release history (`v0.2.0-beta.3`, `v0.2.0-beta.2`, `v0.2.0-beta.1`, `v0.1.0`)
- [Architecture & CodexBar Deep Dive](REPORT.md)

## Development

```bash
cargo test               # Run unit & fixture tests
cargo test live_zai_smoke_test -- --ignored   # Live smoke test against api.z.ai (requires key)
cargo run -- --fake-data # Launch overlay with sample fixtures
```

## Credits & Acknowledgements

- **[CodexBar](https://github.com/steipete/CodexBar)** ([codexbar.app](https://codexbar.app)) by **Peter Steinberger ([@steipete](https://github.com/steipete))** (MIT License) — original macOS menu-bar UX/design inspiration and the [`codexbar`](https://github.com/steipete/CodexBar) CLI data engine that powers non-z.ai provider probing.
- **[gtk-rs](https://gtk-rs.org/)** (`gtk4` / `libadwaita`) — Rust bindings powering the native Linux Wayland/X11 UI and Cairo vector rendering.
- **[ksni](https://github.com/iovxw/ksni)** — Rust StatusNotifierItem (`XAyatanaLabel`) implementation for the GNOME top-bar indicator.

## License

MIT — see [LICENSE](LICENSE). Built atop ideas and tooling from [CodexBar](https://github.com/steipete/CodexBar) (MIT).
