# Troubleshooting

## Top-Bar Icon & Percentage Label

### Only an icon shows without `%`, or no icon appears at all
- LLM Watch publishes an `XAyatanaLabel` (`"81%"`) alongside a `64×64` StatusNotifierItem icon.
- **Ubuntu 24.04:** Verify the built-in extension is enabled:
  ```bash
  gnome-extensions list --enabled | grep appindicators
  ```
  You should see `ubuntu-appindicators@ubuntu.com`.
- **Other GNOME distros:** Install the **AppIndicator and KStatusNotifierItem Support** GNOME Shell extension and re-login.
- Verify the live D-Bus property when running:
  ```bash
  gdbus call --session --dest org.kde.StatusNotifierWatcher \
    --object-path /StatusNotifierWatcher \
    --method org.freedesktop.DBus.Properties.Get \
    org.kde.StatusNotifierWatcher RegisteredStatusNotifierItems
  ```

### Left-clicking the tray icon opens a menu instead of immediately toggling the overlay
- On GNOME `ubuntu-appindicators`, any indicator with a D-Bus menu opens that menu on single left-click (GNOME Shell extension behavior).
- Use **middle-click**, **double-click**, or click **Open / Hide Overlay** in the tray menu — or bind a desktop shortcut to `llm-watch` (activating the running instance toggles the overlay).

---

## Overlay Window Behavior on Wayland

- On Wayland, compositor security policy prevents GTK apps from positioning windows at exact global coordinates beneath a top-bar icon; the overlay opens centered/focused by GNOME Mutter and automatically hides when you press `Esc` or focus another window (`250ms` spawn grace period).

---

## Provider Errors

### Claude shows `"Missing Current session"` or hangs on usage
- Run `claude` in a terminal once and complete login so `codexbar` can read valid session credentials.
- Local 30-day token spend and `Projects · 30d` continue working independently even if live usage is unauthenticated.

### Gemini shows `"Not logged in to Gemini"`
- Run `gemini` in a terminal to sign in, or disable `gemini` in **Settings…** and track your Gemini 5-hour/weekly quotas inside the **Antigravity** tab.

### z.ai / GLM shows missing API key or HTTP error
- Open **Settings… (`Ctrl+,`) → z.ai / GLM** and save a valid API key, or export `Z_AI_API_KEY` before launching `llm-watch`.
- You can run the live smoke test (requires a valid key) to inspect the raw response parser:
  ```bash
  cargo test live_zai_smoke_test -- --ignored --nocapture
  ```

### Inspecting what `codexbar` reports directly
For any CLI-backed provider (`antigravity`, `claude`, `gemini`, `codex`, `cursor`, `copilot`, `openrouter`, `deepseek`):

```bash
codexbar diagnose --provider antigravity --format json
codexbar usage --provider antigravity --format json
codexbar cost --provider antigravity --format json --days 30
```

---

## Debug Logging

Run from a terminal with `RUST_LOG=debug` to inspect poller timing, CLI timeouts, and API responses (API keys are never logged):

```bash
pkill -x llm-watch || true
RUST_LOG=debug llm-watch
```
