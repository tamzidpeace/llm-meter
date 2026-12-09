# Configuration Reference

## Config File (`~/.config/llm-watch/config.toml`)

All fields are optional; missing keys fall back to defaults. Editing via **Settings… (`Ctrl+,`)** writes this file automatically.

### Full Example

```toml
[general]
usage_interval_secs = 90
cost_interval_secs = 900
warn_percent = 80.0
critical_percent = 95.0
codexbar_path = "codexbar"
autostart = false

[providers]
enabled = ["antigravity", "zai", "claude", "gemini"]
```

### Keys

| Section | Key | Type | Default | Description |
|---------|-----|------|---------|-------------|
| `[general]` | `usage_interval_secs` | integer | `90` | Seconds between quota usage polls per enabled provider |
| `[general]` | `cost_interval_secs` | integer | `900` | Seconds between 30-day token/cost history polls |
| `[general]` | `warn_percent` | float | `80.0` | **Used** percentage threshold that turns quota bars & status dot amber |
| `[general]` | `critical_percent` | float | `95.0` | **Used** percentage threshold that turns quota bars & status dot red |
| `[general]` | `codexbar_path` | string | `"codexbar"` | Path or command name for the `codexbar` CLI binary |
| `[general]` | `autostart` | bool | `false` | Writes/removes `~/.config/autostart/llm-watch.desktop` |
| `[providers]` | `enabled` | string array | `["antigravity", "zai", "claude", "gemini"]` | Curated IDs: `antigravity`, `zai`, `claude`, `gemini`, `codex`, `cursor`, `copilot`, `openrouter`, `deepseek` |

---

## Secrets (`~/.config/llm-watch/secrets.toml`)

API keys are **never** stored in `config.toml`. When you save a z.ai key in Settings, LLM Watch writes `~/.config/llm-watch/secrets.toml` with restrictive `0600` file permissions:

```toml
zai_api_key = "your-key-here"
```

You can also override it via environment variable:

```bash
export Z_AI_API_KEY="your-key-here"
```

Or reuse an existing `~/.config/codexbar/config.json` (read automatically as a fallback).

---

## State Cache (`~/.cache/llm-watch/last-state.json`)

LLM Watch atomically persists the last successful snapshots (`0600` permissions) so reopening the app displays cached quotas and charts immediately before the first live refresh finishes. Launching with `--fake-data` never overwrites this cache.

---

## CLI Flags

| Flag | Behavior |
|------|----------|
| *(none)* | Starts tray service + pollers and opens the overlay window |
| `--tray` | Starts tray service + pollers silently in the background (no initial popup) |
| `--fake-data` | Seeds UI with bundled fixture files from `samples/` without running CLI or network calls |

---

## Keyboard Shortcuts & Tray Interactions

| Action | Shortcut / Input |
|--------|------------------|
| Hide overlay | `Esc` or click outside the overlay |
| Toggle overlay (running instance) | Middle-click / double-click tray icon, `"Open / Hide Overlay"` menu item, or re-run `llm-watch` |
| Refresh all providers | `Ctrl+R` or footer **Refresh** |
| Open Settings | `Ctrl+,` or footer **Settings…** |
| Quit application | `Ctrl+Q`, footer **Quit**, or tray menu **Quit** |
