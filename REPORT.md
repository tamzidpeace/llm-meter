# LLM Meter — Deep-Dive Report: A "CodexBar for Linux"

**Date:** 2026-12-09 · **Your machine:** Ubuntu 24.04.5 LTS · GNOME (Wayland) · x86_64
**Sources:** CodexBar repo (github.com/steipete/CodexBar, MIT), its provider docs (`docs/zai.md`, `docs/antigravity.md`, `docs/claude.md`, `docs/gemini.md`, `Integrations/Linux/*`), codexbar.app, and a live audit of this machine.
**Ties to your idea bank:** Notion idea **#164 — "Token & AI Cost Radar"** (সব AI provider-এর লোকাল টোকেন ও খরচ ট্র্যাকিং). This project is that idea.

---

## 1. TL;DR

1. **CodexBar already runs on Linux.** The same project ships an official **Qt 6 desktop app (Wayland/X11) + a `codexbar` CLI** for Linux (glibc 2.39+, Qt 6.4+ — Ubuntu 24.04 qualifies exactly). Your machine meets every requirement today, including tray support (Ubuntu's AppIndicator extension is present and enabled).
2. **All four of your providers are supported by CodexBar's engine** — z.ai/GLM, Antigravity (which *also* reports your Gemini 5-hour/weekly and Claude/GPT quotas), Claude, and Gemini. Two of them (z.ai, Antigravity) will work on this machine with near-zero setup.
3. **So the real question is not "can we build it?" but "should we?"** Three viable paths: (A) just install the official Linux app, (B) reuse CodexBar's CLI engine with our own thin UI, or (C) build our own open-source **LLM Meter** from scratch — which fits your Notion mission (monthly OSS release + YouTube engineering breakdown) and is fully feasible: every data source it uses is documented in §4 of this report.
4. **My recommendation: do A this week (it may fully solve your daily need in under an hour), then build C as one of your monthly open-source projects** — it's a perfect-sized 🟡 Medium project with a killer video angle: *"I built a free, open-source CodexBar alternative for Linux."*

---

## 2. What CodexBar is (and what your screenshots show)

CodexBar (by Peter Steinberger) is a macOS menu-bar app, **23.7k stars, MIT license**, showing AI-provider usage/quota windows with reset countdowns. It supports ~130 providers.

Your two screenshots (from your Mac) show exactly the setup you want on Linux:

| Screenshot | What it shows |
|---|---|
| `z.ai / GLM` tab | Plan "Lite", **5-hour window** bar, **MCP quota** bar (resets in 10d), token/MCP quota details, per-tool counts (search-prime, web-reader, zread), **hourly token chart** (GLM-5.3-Flash 37.5M, GLM-5.3 932k) and **daily token chart** (GLM-5.3-Flash 566M, GLM-5.3 157M, GLM-5.4 56.8M) |
| `Antigravity` tab | Two accounts (tamjedpeace@ / arafatpeaceent2@), **Gemini 5-hour** + **Gemini weekly** bars, **Claude/GPT 5-hour** + **Claude/GPT weekly** bars, 30-day cost ($78.11), 30d tokens (309M), request count, and weekly window cost estimates |
| Menu-bar icon | `95%` text meter next to the Antigravity icon |

Note the important insight: **your "Gemini" quota is already inside the Antigravity tab.** Antigravity reports Gemini-model quotas natively (5-hour + weekly) — on Linux this matters a lot (see §4.4).

---

## 3. The big finding: official Linux support

From the repo README and `Integrations/Linux/README.md`:

- **Official Qt 6 desktop app** for Linux — Quick View capsule, Usage & Spend windows, Settings, optional tray icon, XDG autostart, local socket IPC. Supports **Wayland and X11**.
- **Requirements:** glibc 2.39+ and Qt 6.4+ → **Ubuntu 24.04 and Debian 13 qualify**. ✅ You are on Ubuntu 24.04.5, and 24 Qt6 runtime packages are already installed.
- **Install:** a Python installer script pulls `CodexBarCLI-<ver>-linux-x86_64.tar.gz` + `CodexBarDesktop-<ver>-linux-x86_64.tar.gz` (+ sha256) from GitHub Releases, verifies, extracts to `~/.local/lib/codexbar-cli`, symlinks `~/.local/bin/codexbar` and `~/.local/bin/codexbar-linux`. Alternative: `yay -S codexbar-cli` (AUR) or `brew install steipete/tap/codexbar` (Homebrew on Linux).
- **Tray:** uses StatusNotifier/X11 tray — *"GNOME may require a tray extension"*. ✅ Your audit found `ubuntu-appindicators@ubuntu.com` **installed and enabled**, so tray icons work out of the box.
- **Architecture:** the **CLI owns all provider fetching/auth**; the desktop app polls it and renders. They talk over `$XDG_RUNTIME_DIR/codexbar-linux/desktop.sock` with newline JSON (`--snapshot --with-spending` returns schema-versioned data).
- **Known Linux gaps vs macOS** (`MAC_COMPARISON.md`): no browser-credential imports, no managed account profiles, simpler menu-bar/tray layout, KDE/GNOME "still needs hands-on testing".

### 3.1 Verified from source: what the Linux UI actually is (vs your macOS screenshots)

Checked `Integrations/Linux/qml/*.qml` (QuickView, Dashboard, UsageChart, UsageCard, MenuMetric):

**What the Linux app HAS:**
- A pinned 40px capsule + expanded ~420×680 popover **with a tab bar** — "Overview" + one tab per provider (icon, name, mini quota bar), account labels supported
- Provider detail page: quota windows as meter bars with reset countdowns, pace option, plan name, credits, warning colors
- A separate "Usage & Spend" window: Usage tab (cards per provider) + Spending tab (today/30-day cost, token breakdowns, line/bar charts)
- Simple hover charts (no axes, no gridlines, 1–20px bars)

**What's MISSING vs your macOS screenshots (confirmed):**
- ❌ **No hourly/daily per-model token charts in the popover** (your z.ai tab's GLM-5.3-Flash/GLM-5.3 bar charts) — charts only exist in the separate Spending window, for **Codex/Claude local costs only**
- ❌ No z.ai/Antigravity 30-day cost rows (cost section is gated to codex/claude)
- ❌ No MCP-quota-specific section (z.ai's MCP lane renders as a generic extra meter)
- ❌ No weekly-window cost estimates ("≥ $5.77 · ≥ 14M" style rows on your Antigravity tab), no tokscale-style 30d token/cost history for Antigravity
- ❌ No WidgetKit widgets, richer menu-bar customization, or per-account sub-switcher

**Conclusion:** your observation is correct — same data engine, a genuine functional subset as UI. The macOS-style rich popover (tabbed quota cards + token charts + cost history) does not exist on Linux today. Building our own GTK4/libadwaita UI that matches your Mac experience is exactly the gap an open-source **LLM Meter** would fill.

### Community front-ends (all consume the Linux CLI's JSON)

If you ever want a lighter UI than the Qt app: **CodexBar GTK** (GTK4/libadwaita), **codexbar-waybar** (Waybar module + GTK4 popover), **CodexBar GNOME** (GNOME Shell extension), **codexbar-cosmic-applet**, **codexbar-cinnamon-applet**, several **KDE Plasma 6 widgets**, Quickshell/Noctalia plugins. This ecosystem proves the CLI-as-engine + thin-UI architecture (Option B) works well in practice.

---

## 4. How the usage data is actually obtained (technical deep dive)

This is the part that matters for building our own. Everything below is verified from CodexBar's provider docs (MIT — we may legally port this logic with attribution).

### 4.1 z.ai / GLM (ZCode's provider)

- **Endpoint:** `GET https://api.z.ai/api/monitor/usage/quota/limit` — headers `Authorization: Bearer <token>`, `accept: application/json`. (China region: `https://open.bigmodel.cn` same path; `Z_AI_API_HOST` / `Z_AI_QUOTA_URL` overrides.)
- **Token sources (fallback order):** `~/.config/codexbar/config.json` → `Z_AI_API_KEY` env → (CN only) `BIGMODEL/ZHIPU/GLM_API_KEY` envs → (CN only) key files like `~/.config/zhipu/api_key`. **No z.ai env vars are set on this machine** → we'd configure the API key once (you clearly have one — it works on your Mac).
- **Response shape:** `data.limits[]` with `TOKENS_LIMIT` / `CREDIT_LIMIT` (Coding Plan windows → the 5-hour bar) and `TIME_LIMIT` (→ the MCP lane); `data.planName` (→ "Lite"); percentage from `usage`/`currentValue`/`remaining`; resets from `nextResetTime` (epoch ms); per-model `usageDetails[]` (→ your hourly GLM-5.3-Flash/GLM-5.3 token chart).
- **Team plan variant:** `type=2` param + `Bigmodel-Organization`/`Bigmodel-Project` headers; per-model hourly usage with `type=3`.
- **Dashboard:** https://z.ai/manage-apikey/coding-plan/personal/my-plan
- ✅ **Feasibility on your Linux box: trivial.** One HTTPS call + a Bearer key.

### 4.2 Antigravity (also covers Gemini + Claude/GPT quotas)

Four sources, tried in order (all work on Linux; your machine has every prerequisite):

1. **Local app probe** (works right now — `language_server` is running, PID-check confirmed):
   - Find the `language_server` process (Linux: `ps -ax -o pid=,command=`, marker `--app_data_dir antigravity`).
   - Find its local HTTPS port: `lsof -nP -iTCP -sTCP:LISTEN -a -p <pid>`, fallback `/proc/<pid>/fd` + `net/tcp(6)`. ✅ `lsof` installed.
   - CSRF token from the process env `ANTIGRAVITY_SERVER_CSRF_TOKEN` (readable via `/proc/<pid>/environ` for same-user processes).
   - `POST https://127.0.0.1:<port>/exa.language_server_pb.LanguageServerService/RetrieveUserQuotaSummary` (Connect protocol, `X-Codeium-Csrf-Token` header; fallbacks `GetUserStatus` → `GetCommandModelConfigs`).
2. **`agy` CLI** (✅ at `~/.local/bin/agy`): launched in a PTY (its quota server only lives while interactive), then the same localhost endpoints are probed; ≥1.2.2 needs CSRF, so fallback is `agy -p /usage --output-format json` (≥1.1.11).
3. **IDE extension language server** — session/model quotas only (no weekly).
4. **Google OAuth remote** — `POST https://daily-cloudcode-pa.googleapis.com/v1internal:retrieveUserQuotaSummary` (+ `loadCodeAssist`, `fetchAvailableModels`, `retrieveUserQuota`) using Antigravity's OAuth client; creds cached at `~/.codexbar/antigravity/oauth_creds.json`.

- **Response → UI:** `response.groups[]` → "Gemini Models" and "Claude and GPT models", each with weekly + 5-hour buckets (`remainingFraction`, ISO-8601 `resetTime`). This is *exactly* the four bars in your Mac screenshot.
- **Token history** (the 30d/$ charts): SQLite DBs under `~/.gemini/antigravity*/conversations/*.db` (✅ present on this machine), columns mapped: 2=input, 5=cache read, 9=reasoning, 10=text output; × public API prices = cost estimate ("not what Antigravity charges" — as your screenshot's fine print says).
- ✅ **Feasibility: fully workable on Linux** (CodexBar explicitly documents Linux port discovery via lsof/proc).

### 4.3 Claude

Four paths; availability on your machine is the catch (see audit):

- **OAuth API (best):** `GET https://api.anthropic.com/api/oauth/usage?cedar_ember=1` + `/api/oauth/profile`, with `Authorization: Bearer <access_token>` and `anthropic-beta: oauth-2025-04-20`. Credentials from `~/.claude/.credentials.json` (Linux path). ⚠️ **Audit: this file does not exist on your machine** — you aren't logged into Claude Code via subscription OAuth here (or you use an API key / ZCode-style proxy). Token must carry `user:profile` scope (`claude setup-token` tokens don't).
- **Web API:** claude.ai browser cookies (`sessionKey=sk-ant-...`) → `/api/organizations/{org}/usage` etc. Works but Cloudflare-fragile.
- **CLI PTY:** run `claude`, send `/usage`, parse "Current session"/"Current week" (Linux needs Claude Code installed + logged in).
- **Local cost scan:** parse assistant `message.usage` from `~/.claude/projects/**/*.jsonl`. ✅ Works regardless of login (you have 1 session file — light local usage).
- → **Plan:** if you use Claude via Claude Code CLI subscription login, OAuth works once you log in. If you use claude.ai in the browser only, the cookie path (or manual `sk-ant-oat` token) is the route. Cost/tokens always available locally.

### 4.4 Gemini — ⚠️ the important caveat

- CodexBar's Gemini provider reads OAuth creds from `~/.gemini/oauth_creds.json` (Gemini CLI login) and queries `POST https://cloudcode-pa.googleapis.com/v1internal:retrieveUserQuota` (+ `loadCodeAssist` for tier/project).
- **But: Google shut down Gemini CLI OAuth for individual / AI Pro / Ultra accounts on 2026-06-18** (`UNSUPPORTED_CLIENT` / HTTP 403 `SUBSCRIPTION_REQUIRED`). Only Workspace, education, and Code Assist Standard/Enterprise accounts still work — and CodexBar now directs users to the **Antigravity provider** instead.
- On your machine there is **no `oauth_creds.json`** (your `~/.gemini` holds only Antigravity dirs) — so standalone "Gemini CLI" support is moot for you.
- **Practical conclusion:** your Gemini quota view = **Antigravity provider** (as on your Mac). A "Gemini app (web)" cookie source exists in CodexBar but is fragile; skip it for v1.

### 4.5 Codex (optional, for "most popular" completeness)

OpenAI Codex CLI: `~/.codex/auth.json` OAuth → ChatGPT backend usage API. **Not installed on this machine** — leave as a later plugin. (Claude and Codex sign-in on the official Linux app works through `xdg-terminal-exec` launching the provider CLIs.)

---

## 5. Audit of your machine (what works today)

| Component | Status | Consequence |
|---|---|---|
| Ubuntu 24.04, glibc 2.39, Qt6 runtime (24 pkgs) | ✅ | Official Linux app installs without extra deps |
| GNOME on Wayland + `ubuntu-appindicators` extension enabled | ✅ | Tray icon works out of the box |
| z.ai API key | ➖ not yet on Linux (works on your Mac) | Paste key once into config (0600 perms) |
| Antigravity app + `agy` + running `language_server` + `lsof` | ✅ | Antigravity/Gemini/Claude-GPT quotas work immediately |
| Claude Code OAuth creds (`~/.claude/.credentials.json`) | ❌ absent | Claude tab needs a CLI login (or cookie/token path); local cost scan works now |
| Gemini CLI creds | ❌ absent (and consumer OAuth dead since 2026-06) | Use Antigravity for Gemini quotas |
| Codex | ❌ not installed | Skip for v1 |

**Net: install CodexBar Linux and 2 of your 4 providers (Antigravity incl. Gemini/Claude-GPT, plus z.ai after pasting the key) light up immediately; Claude follows your login method.**

---

## 6. Options

### Option A — Install the official CodexBar Linux app *(zero code, ~30–60 min)*

Run the documented installer (runtime packages + Python installer from `Integrations/Linux/README.md`), paste your z.ai key with `codexbar config set-api-key --provider zai --stdin`, enable autostart.
- **Pros:** All provider logic maintained upstream (they track every endpoint change); tray + windows + notifications; today's need solved today.
- **Cons:** It's someone else's UI (Qt, not GNOME-native); closed feature gaps vs macOS; not *your* open-source project; tray icon depends on GNOME's AppIndicator extension.

### Option B — CodexBar CLI engine + our own thin UI *(1–2 weekends)*

Install just the `codexbar` CLI; build our own front-end that consumes `codexbar usage --format json` / `codexbar serve`.
- **Pros:** All the fragile provider parsing stays upstream; we own the look (GTK4/libadwaita popover, GNOME extension, or Waybar module — all proven by community projects).
- **Cons:** Depends on a third-party binary; not fully "ours"; users must install CodexBar CLI.

### Option C — Build our own open-source **LLM Meter** from scratch *(MVP 2–4 weeks part-time)*

The real project — idea #164. Full architecture in §7. Every data source is known and workable on Linux (§4). MIT-licensed CodexBar documents all endpoints, so we build on verified knowledge, not guesswork.
- **Pros:** Fully ours; privacy-first local tool; perfect YouTube project ("I built a free open-source CodexBar alternative for Linux"); Rust portfolio piece; extensible (Codex, Copilot, etc. later).
- **Cons:** We inherit the maintenance burden of unofficial APIs (they *do* break — Google's June 2026 Gemini OAuth shutdown is the precedent). Slower to daily usability than A.

### Recommendation: **A now, C as the project**

A removes today's pain within the hour and simultaneously *validates on your machine* every data source C will use. Then C becomes a clean, well-scoped monthly OSS release — during which you'll already be running the reference implementation side-by-side to compare outputs.

---

## 7. Proposed architecture for LLM Meter (Option C)

```
┌─────────────────────────────────────────────────────────┐
│                     llm-meter daemon                     │
│              (Rust, systemd user service)                │
│                                                          │
│  ┌──────────┐ ┌──────────────┐ ┌──────────────────────┐ │
│  │ z.ai     │ │ antigravity  │ │ claude               │ │
│  │ module   │ │ module       │ │ module               │ │
│  │ HTTPS+   │ │ proc/lsof →  │ │ OAuth usage API +    │ │
│  │ Bearer   │ │ Connect-RPC  │ │ JSONL cost scan      │ │
│  └────┬─────┘ └──────┬───────┘ └──────────┬───────────┘ │
│       └──────────────┼────────────────────┘             │
│                      ▼                                  │
│         ProviderSnapshot (unified JSON schema)          │
│   {provider, plan, windows[5h/weekly/MCP], tokens,      │
│    cost_estimate, resets_at, source, stale}             │
│                      │                                  │
│   ┌───────────┬──────┴──────┬─────────────┬───────────┐  │
│   ▼           ▼             ▼             ▼           ▼  │
│ SNI tray   Unix-socket   history DB    notifications  CLI │
│ (ksni)     JSON API      (hourly/      (80%/95%      │ `status │
│ icon+%     for widgets   daily chart   + reset       │  --json`│
│ + menu     (Waybar/GTK)  data)         alerts)       │ `serve` │
└─────────────────────────────────────────────────────────┘
```

- **Language:** Rust (single static binary, ~5–10 MB RSS, ksni for SNI tray; matches your idea bank's Rust affinity). A Python spike can validate parsers in a weekend first.
- **Polling:** 60–120 s default + jitter; backoff on failure; on-demand refresh via socket; cache last-good snapshot (stale-flag, never fake 0%).
- **Config:** `~/.config/llm-meter/config.toml`; keys stored 0600; per-provider toggles.
- **UI v1:** tray icon showing tightest quota %, menu listing all providers/windows with reset countdowns, links to z.ai/Antigravity dashboards. **UI v2:** Waybar module + GTK4 popover with charts (mirror your Mac's hourly/daily token bars).
- **Packaging:** `.deb` + AUR + AppImage; XDG autostart; GitHub Releases with sha256.
- **Testing:** recorded fixture JSON per provider; parser unit tests; a `--diagnose` command (CodexBar's pattern) for support.

## 8. Risks & caveats (build-wise)

1. **Unofficial, undocumented APIs.** z.ai's quota endpoint and Antigravity's localhost RPC can change in any release ("internal protocol fields may change without notice" — CodexBar's own docs). Mitigation: tolerant parsers, fixtures, fail-open UI, versioned schema.
2. **Provider shutdowns happen.** Google killed Gemini CLI consumer OAuth in June 2026. Keep provider modules pluggable.
3. **Auth scope traps.** Claude: `user:profile` scope required; `claude setup-token` tokens won't work. Antigravity `agy` ≥1.2.2 CSRF forces the print-mode fallback.
4. **Security:** keys with 0600; loopback-only TLS relaxations; never log tokens; local socket restricted to same user (exactly CodexBar's desktop.sock model).
5. **GNOME Wayland:** tray needs AppIndicator ext (✅ present); a GNOME Shell extension UI would need `gnome-extensions` tooling — optional v2, since tray + menu covers the need.

## 9. Suggested roadmap

| Phase | Scope | Est. |
|---|---|---|
| 0 | Install official CodexBar Linux; validate z.ai + Antigravity live on this box | 1 hour |
| 1 | Spike: Python/Rust daemon → z.ai + Antigravity snapshots → tray icon with % | 1 weekend |
| 2 | Claude module (OAuth + JSONL cost), notifications (80/95%), history store | week 2–3 |
| 3 | Waybar/GTK popover UI + charts; config UX; polish | week 3–4 |
| 4 | Packaging (.deb/AUR/AppImage), README, v1.0 release + YouTube engineering breakdown | week 4–5 |

---

## 10. Spike results (2026-12-09, this machine)

Installed `codexbar` CLI v0.85.0 (release tarball, checksums verified, CLI-only at `~/.local/lib/codexbar-cli`):

| Test | Result |
|---|---|
| `codexbar usage --provider antigravity --format json` | ✅ **Live data**: Gemini 5-hour 2.9% used (resets 07:13Z), Gemini weekly 6.2%, Claude/GPT weekly 2.4% — matches the Mac |
| `codexbar cost --provider antigravity --format json --days 30` | ✅ **Daily token series** with per-model breakdowns + coverage (`unpriced` count) — chart-ready; 2.52M tokens on day 1 |
| `codexbar usage --provider claude` | ➖ Clean JSON error (no Claude Code login here) — "Missing Current session" |
| `codexbar usage --provider zai` | ➖ Clean JSON error until API key is set (`codexbar config set-api-key --provider zai --stdin`) |
| Providers list | All 130+ present; our three default to `disabled` but explicit `--provider` calls work; app must run `config enable` during onboarding |

Fixtures saved to `samples/*.json` — these become the parser test corpus. Verdict: **the CLI engine (Option B) is validated on your machine**; design doc at `docs/superpowers/specs/2026-12-09-llm-meter-v0.1-design.md`.

## 11. Open decisions (yours to make)

1. **Path:** A only / B / C / A+C (my recommendation)?
2. **Language for C:** Rust (recommended) vs Go vs Python-first-then-Rust?
3. **UI ambition for v1:** tray+menu only, or tray + Waybar module from day one?
4. **Claude usage:** do you log into Claude Code CLI with a subscription on Linux? (determines whether the OAuth tab works or we lean on the cookie/token/local-cost paths)
