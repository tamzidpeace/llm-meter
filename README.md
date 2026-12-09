# LLM Meter

macOS CodexBar-style AI usage meter for Linux — a native GTK4 app that shows your
AI provider quotas and token costs in a tidy tabbed window plus a tray badge
showing the tightest remaining quota.

Powered by the [`codexbar` CLI](https://github.com/steipete/CodexBar) as its data
engine: LLM Meter owns the Linux-native look (tabbed window, 30-day token chart,
per-model breakdowns), codexbar owns provider auth and endpoint churn.

![LLM Meter](data/llm-meter.svg)

## What you get

- **Overview tab** — one row per provider: status dot + tightest "% left"
- **Per-provider tabs** (z.ai / GLM, Antigravity, Claude) — quota bars rendered
  as *remaining* ("Gemini 5-hour 97% left") with reset countdowns ("Resets in
  2h 36m"), one account section per CLI entry, explicit error cards when a
  provider is unavailable (never fabricated numbers)
- **Daily-token chart** (last 30 days) with hover readout and per-model
  breakdown rows — the piece the official CodexBar Linux UI is missing
- **Tray badge** — meter glyph + tightest "% left" drawn right into the panel
  icon; menu: Open / Refresh all / Quit
- **Settings tab** — paste your z.ai API key (piped to
  `codexbar config set-api-key --stdin`, never stored by LLM Meter), provider
  toggles, refresh intervals, login autostart

## Requirements

- Ubuntu 24.04 (GNOME 46, Wayland or X11) — other recent distros likely work
- The `codexbar` CLI (tested with **v0.85.0**) on your `PATH`
- Tray badge needs the GNOME AppIndicator extension (enabled by default on
  Ubuntu)
- Build deps: `libgtk-4-dev libadwaita-1-dev pkg-config`, Rust via rustup

## Install

```bash
# 1. Build deps (needs sudo once)
sudo apt install -y libgtk-4-dev libadwaita-1-dev pkg-config

# 2. Rust
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y

# 3. codexbar CLI (data engine) — grab the Linux release from
#    https://github.com/steipete/CodexBar and put `codexbar` on PATH

# 4. Build + install to ~/.local (binary, icon, launcher, autostart)
./install.sh
```

Then run `llm-meter` (or find "LLM Meter" in your app grid). Enable login
autostart from the app's Settings tab (writes
`~/.config/autostart/llm-meter.desktop`).

## Provider setup

| Provider    | Needs                                        | Tab shows                                                |
|-------------|----------------------------------------------|----------------------------------------------------------|
| Antigravity | Antigravity CLI/IDE signed in — nothing else | Gemini 5-hour/weekly + Claude/GPT quotas, token history  |
| z.ai / GLM  | API key (Settings tab, or the command below) | 5-hour + MCP lanes, plan label                           |
| Claude      | `claude` CLI logged in (run `claude` once)   | Quota when logged in; token chart works regardless       |

z.ai key (never put it in chat or in LLM Meter's config):

```bash
printf '%s' 'YOUR_KEY' | codexbar config set-api-key --provider zai --stdin
codexbar config enable --provider zai
```

Gemini standalone quotas live inside the **Antigravity** provider — Google shut
down Gemini CLI OAuth for individual accounts (June 2026), so Antigravity is
the consumer path.

## Config

`~/.config/llm-meter/config.toml` (all values optional):

| Key                           | Default                            | Meaning                 |
|-------------------------------|------------------------------------|-------------------------|
| `general.usage_interval_secs` | `90`                               | usage poll interval     |
| `general.cost_interval_secs`  | `900`                              | token-history poll      |
| `general.warn_percent`        | `80.0`                             | used% → amber           |
| `general.critical_percent`    | `95.0`                             | used% → red             |
| `general.codexbar_path`       | `"codexbar"`                       | CLI binary path         |
| `general.autostart`           | `false`                            | login autostart toggle  |
| `providers.enabled`           | `["zai", "antigravity", "claude"]` | any codexbar provider id works |

API keys are **never** stored in this file (or anywhere by LLM Meter) — they
live only in codexbar's own config.

## Troubleshooting

- **No tray badge** → check the AppIndicator/StatusNotifier extension is
  enabled; the window still works without it.
- **z.ai tab says "codexbar CLI crashed (signal 11)"** → known upstream bug in
  codexbar CLI v0.85.0: authenticated z.ai calls segfault. Antigravity and
  Claude are unaffected; watch CodexBar releases for a fix.
- **Claude tab says "codexbar call timed out"** → Claude's CLI probe is slow
  before a login; run `claude` once, then tray menu → Refresh all.
- **Everything shows error cards** → run `codexbar diagnose --provider X
  --format json` to see the CLI's own view.
- **CodexBar update changed something** → this release was tested against
  codexbar CLI v0.85.0; parser fixtures live in `samples/`.

## Development

```bash
cargo test                     # 42 tests, parser fixtures included
cargo run -- --fake-data       # UI with bundled fixtures, no CLI needed
```

Architecture and decisions: [docs/superpowers/specs](docs/superpowers/specs/)
(design doc) and [REPORT.md](REPORT.md) (CodexBar deep dive).

## License

MIT — see [LICENSE](LICENSE). Engine: [CodexBar](https://github.com/steipete/CodexBar)
by Peter Steinberger (MIT). LLM Meter is Notion idea #164, "Token & AI Cost
Radar".
