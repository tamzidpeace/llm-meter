# Providers Guide

LLM Meter uses a **hybrid engine** routing each provider to the fastest, most reliable source:

- **Native Rust HTTPS client (`src/zai.rs`)** for `z.ai / GLM`
- **`codexbar` CLI (`src/cli.rs`)** for all other providers, with concurrent `usage` + `cost` polling so a slow or unauthenticated usage probe never blocks local cost/token history.

---

## Core Providers (Enabled by Default)

### 1. Antigravity (`antigravity`)
- **Engine:** `codexbar usage --provider antigravity` + `codexbar cost --provider antigravity --days 30`
- **Setup:** Sign in with your Antigravity IDE/CLI account; no extra API key needed in LLM Meter.
- **What you see:**
  - Deduplicated quota windows (`Gemini 5-hour`, `Gemini weekly`, `Claude/GPT 5-hour`, `Claude/GPT weekly`) with pace ticks and reserve captions
  - Plan badge, account label, `Today` & `30d` USD spend, `30d tokens`, `Requests`
  - 30-day interactive bar chart, rolling `Recent windows`, and per-model breakdown

### 2. z.ai / GLM (`zai`)
- **Engine:** Native Rust HTTPS client (`api.z.ai/api/monitor/usage/quota/limit` and `api.z.ai/api/monitor/usage/model-usage`)
- **API Key Resolution Order:**
  1. `Z_AI_API_KEY` environment variable
  2. `~/.config/llm-meter/secrets.toml` (`0600` permissions — managed from Settings)
  3. `~/.config/codexbar/config.json` (read-only automatic fallback if already configured)
- **Setup:** Paste your z.ai API key in **Settings… (`Ctrl+,`) → z.ai / GLM** and click **Save**. Keys are never written to `config.toml`.
- **What you see:**
  - `5-hour` token quota lane + `MCP` quota lane (Overview and tray `%` track the primary token quota rather than auxiliary MCP counts)
  - `QUOTA DETAILS` (`Token quota`, `MCP quota`, plus tool counters like `search-prime`, `web-reader`, `zread`)
  - `HOURLY TOKENS` (24-hour bar chart + model totals)
  - `Tokens & Cost` 2×2 grid (`Today`, `30d`, `30d tokens`, `Requests` with public API price estimate fallback) + 30-day daily chart + per-model breakdown

### 3. Claude (`claude`)
- **Engine:** `codexbar usage --provider claude` + `codexbar cost --provider claude --days 30`
- **Setup:** Run `claude` in a terminal once to sign in for live session/weekly quota bars. Even without an OAuth session, local cost/token logs and project attribution (`Projects · 30d`) render automatically when Claude Code logs exist locally.

### 4. Gemini (`gemini`)
- **Engine:** `codexbar usage --provider gemini` + `codexbar cost --provider gemini --days 30`
- **Setup:** Sign in via the `gemini` CLI in your terminal, or view your Gemini 5-hour/weekly quotas inside the **Antigravity** tab.

---

## Popular Providers (Enable in `Settings…`)

All 5 popular providers can be toggled on/off live in **Settings… (`Ctrl+,`)** — tabs and background pollers start/stop immediately:

| Provider ID | Name | Dashboard Link |
|-------------|------|----------------|
| `codex` | OpenAI Codex | `https://chatgpt.com/codex/settings/usage` |
| `cursor` | Cursor | `https://www.cursor.com/settings` |
| `copilot` | GitHub Copilot | `https://github.com/settings/copilot` |
| `openrouter` | OpenRouter | `https://openrouter.ai/activity` |
| `deepseek` | DeepSeek | `https://platform.deepseek.com/usage` |

Authenticate these via `codexbar` (e.g., `codexbar diagnose --provider codex --format json`) if they report missing credentials.

---

## Public API Cost Fallback (`src/pricing.rs`)

When a provider's CLI or monitor endpoint reports raw token counts without USD pricing (`unpriced > 0`), LLM Meter estimates USD spend using public per-1M-token rates (Claude, Gemini, GLM, DeepSeek, GPT/Codex) and labels the card with `est. API price`.
