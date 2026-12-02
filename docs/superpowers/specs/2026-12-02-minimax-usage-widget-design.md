# MiniMax Usage Widget — Design

**Date:** 2026-12-02
**Status:** Ready for approval
**Working dir:** `C:\Users\jezre\Documents\proj\mini-widget`

---

## 1. Intent and the why

The user has a MiniMax Token Plan subscription and currently has to open the MiniMax
console to see how much of the plan is left. They want that number visible at a glance
on the Windows desktop — a small floating widget that updates on its own, so that
checking remaining quota never requires a browser.

The core insight that makes this cheap: **MiniMax exposes the quota over a plain
authenticated HTTP API.** No console scraping, no cookie handling, no brittle DOM
parsing. The widget is a poll of one endpoint plus a small UI.

---

## 2. Goals / non-goals / anti-goals

### Goals
- Show the two quota windows that MiniMax actually enforces for a Token Plan:
  the rolling **5-hour window** and the **7-day weekly window**.
- Update automatically without user interaction.
- Stay out of the way: frameless, always-on-top, draggable, out of the taskbar.
- Survive a failed poll without going blank.
- Launch at Windows logon (user-selected).
- Single-file installer; no runtime prerequisites beyond Windows 11 + WebView2
  (already present on this machine at 158.0.4370.33).

### Non-goals
- Not a general MiniMax console. No model picker, no account management, no
  ability to change plans.
- Not cross-platform. Windows only.
- Not a notification/alerting system. (The data needed for thresholds is
  present in the API; this is deliberately deferred, see §9.)
- Not a multi-account dashboard.

### Anti-goals
- **Must not** require the user to paste a key every launch. A one-time setup
  is fine; a per-launch prompt is not.
- **Must not** store the API key in plain sight in the repo or in a world-readable
  file. It lives in one of the existing config locations described in §5.
- **Must not** show a number that is quietly wrong. If a poll fails, the widget
  says so rather than displaying a stale value as if it were current. **Corollary:
  the widget never interpolates a percentage.** Between polls the displayed
  percentage is the last value the server returned, unchanged — see §6.

---

## 3. Constraints

| Constraint | Source | Consequence |
|---|---|---|
| Rust MSVC toolchain + Windows SDK needed to link | Tauri on Windows | VS Build Tools (VCTools workload) + Rustup must be installed |
| WebView2 runtime required | Tauri v2 on Windows | Already installed on this machine |
| `sk-cp-…` token plan key required for the quota API | API auth | Key must be discovered, not re-entered |
| The API's `*_usage_count` / `*_total_count` fields are always `0` on this plan | Verified live | The widget renders `*_remaining_percent` only; counts are ignored |
| `*_remaining_percent` are integers (0–100), no decimals | MiniMax CLI issue #249 | The label shows the integer exactly as the server sent it. The bar is a **step function** of that integer — it is never interpolated between polls (§6) |
| Endpoint host differs by region (`api.minimax.io` vs `www.minimaxi.com`) and the two report count fields with **opposite meanings** | Community reports | We use the international host only, and only consume percent fields, which are unambiguous |
| The quota endpoint is **undocumented** — not in MiniMax's public API reference | Community tooling, GitHub issue #88 | It can change without notice. The client is written to degrade to "poll failed" rather than mis-parse, and the two known-working URL shapes are both tried (§5) |
| No published rate limit for the quota endpoint; the response carries no `x-ratelimit-*` headers | Live probe | 5-min polling = 288 req/day on a metadata endpoint. Low risk, and 429 is handled as a first-class failure (§8) rather than assumed away |

---

## 4. Approaches considered

### Stack: how to build a floating Windows widget

| Option | RAM | Install size | Toolchain | Verdict |
|---|---|---|---|---|
| **Tauri v2** (Rust + web frontend) | ~40 MB | ~5 MB exe, ~10 MB installer | Rust + MSVC + WebView2 | **Chosen.** Native-feeling window, tiny footprint, single exe, autostart + tray are first-class. |
| Electron (Node) | ~150 MB | ~80 MB | Node only | Rejected. RAM cost is real for something that floats on screen all day. |
| Python + PySide6 | ~50 MB | ~15 MB exe | Python + PySide6 | Rejected. Fine, but a different language from the user's setup and Qt styling is its own learning curve. |

**Why Tauri:** the user selected it explicitly. The deciding factor in the comparison
above is idle RAM for an always-on overlay — Electron is the only one of the three that
you would actually notice running. Tauri's frontend is still plain HTML/CSS/JS, so the
UI code is portable to Electron if the toolchain ever becomes a problem.

### Frontend: vanilla TypeScript vs a framework

The entire UI is a header, two progress bars, two countdowns, and a status dot.
That is ~150 lines of TypeScript with no framework involved. **Chosen: vanilla
TypeScript + Vite.** A framework would add a dependency and a build step for
components that do not recur. (User has `@vue/cli` installed globally, so Vue would
be a familiar choice — this is a judgement call, easy to change if they prefer it.)

### Where the API call happens

**Chosen: in Rust, not in the webview.** The frontend calls a Tauri command; the Rust
side owns the HTTP client, the key, and the poll loop, and pushes results to the UI
via events. Rationale: the key never enters the webview context, there is no CORS
surface to deal with, and the poll loop keeps running independently of the UI.

---

## 5. The API (verified live, not from docs)

```
GET https://api.minimax.io/v1/token_plan/remains
Authorization: Bearer sk-cp-…
```

Actual response from this account on 2026-12-02:

```json
{"model_remains":[{"start_time":1796168282136,"end_time":1796186282136,
  "remains_time":13807397,"current_interval_total_count":0,
  "current_interval_usage_count":0,"model_name":"general",
  "current_weekly_total_count":0,"current_weekly_usage_count":0,
  "weekly_start_time":1796131125661,"weekly_end_time":1796735925661,
  "weekly_remains_time":563450922,"current_interval_status":1,
  "current_weekly_remaining_percent":97,"current_interval_remaining_percent":95,
  "current_weekly_status":1}],
 "base_resp":{"status_code":0,"status_msg":"success"}}
```

**Confirmed by arithmetic on the live payload:**
- `end_time − start_time` = 18,000,000 ms = **exactly 5 hours** → the interval window.
- `weekly_end_time − weekly_start_time` = 604,800,000 ms = **exactly 7 days**.
- `remains_time` 13,807,397 ms = 3h 50m to interval reset.
- `weekly_remains_time` 563,450,922 ms = 6d 12h to weekly reset.

**Fields consumed:** `current_interval_remaining_percent`, `current_weekly_remaining_percent`,
`remains_time`, `weekly_remains_time`, `current_interval_status`, `current_weekly_status`,
`model_name`.
**Fields ignored:** every `*_count` (always 0 on this plan — and community reports
[issue #99](https://github.com/MiniMax-AI/MiniMax-M2/issues/99) indicate they are
mislabeled as *usage* when they actually carry *remaining*, another reason not to
touch them).

### The `status` fields

`current_interval_status` and `current_weekly_status` were `1` in the live payload.
Their integer meanings are not in MiniMax's docs, but three independent tools
agree on the same reading:

| Value | Meaning | Widget behaviour |
|---|---|---|
| `1` | Active, included in the plan | Render the row normally |
| `2` | Exhausted / limited | Render the row as exhausted (0% bar, red) |
| `3` | Not applicable — this bucket is not part of the plan | **Hide the row entirely** |
| `0` | No data | Hide the row entirely |

Sources: [runway-ai-usage-tracker](https://github.com/s3ntin3l8/runway-ai-usage-tracker/blob/main/docs/collectors/minimax.md)
(1/2 = "you own this bucket"), [cc-switch](https://github.com/farion1231/cc-switch/blob/main/CHANGELOG.md)
(status 2 = exhausted weekly tier, status 3 = hidden),
[oc-usage-limits-plugin](https://github.com/mynameistito/opencode-usage-limits)
(counts the weekly window only when `current_weekly_status == 1`).

This matters because status and percentage are **independent**: a bucket with
status `3` may still report 100% remaining. So the widget gates on status first
and reads the percentage second — it never renders a percentage for a bucket
the status says is not applicable.

### Window rollover

The API may keep serving an expired window's percentage until a later poll rotates it.
The widget therefore tracks `end_time` itself: once `end_time` has passed and no new
window has appeared, that row renders as **"resetting…"** (dimmed, no percentage)
rather than freezing a stale 0%.

**Fallback endpoint:** `https://api.minimax.io/v1/api/openplatform/coding_plan/remains`
returns an identical body. The Rust client tries the primary and falls back to this
one automatically. (A third, `www.minimaxi.com/...`, exists for China-region
accounts and is out of scope here.)

**Important:** the quota endpoint must be called **directly against `api.minimax.io`**,
not through the local billion-context proxy that `ANTHROPIC_BASE_URL` points at
(`http://127.0.0.1:18787/bili/...`). The proxy carries Anthropic-format traffic, not
this endpoint — but the same `sk-cp-` key works directly, which was verified above.

### Key resolution order

1. `MINIMAX_WIDGET_KEY` environment variable — explicit override, wins.
2. Widget's own persisted config at `%APPDATA%\com.minimaxusage.widget\config.json`.
   Written only if the user explicitly saves a key in the widget's setup state.
3. `~/.claude/settings.json` → `env.ANTHROPIC_AUTH_TOKEN`.

Path 3 means that on this machine the widget works with **zero setup** — the key is
already there, and the builder check independently confirmed it: the file exists,
the token is 125 chars and starts with `sk-cp-`. Path 1 exists so the widget can be
pointed at a different MiniMax account without editing Claude Code's config.

Path 2 exists for the case where the widget is moved to a machine without that
Claude Code setting. It is populated by the setup state (§6), never by hand-editing
JSON — see the "no key" row in §8.

---

## 6. The widget

### Layout (280 × 158 logical px, frameless)

```
┌────────────────────────────────┐
│  MiniMax               ● LIVE  │
│                                │
│  5-HOUR    ▓▓▓▓▓▓▓░░░   95%  │
│  resets in 3h 50m              │
│                                │
│  WEEKLY     ▓▓▓▓▓▓▓▓░░   97%  │
│  resets in 6d 12h              │
└────────────────────────────────┘
```

- **Bars** represent *remaining* quota (full bar = 100% remaining), not consumption.
  This is the safer reading: a nearly-full bar means "you're fine", and it matches the
  percentages the API returns.
- **The bar is a step function of the last server percentage.** It does not
  interpolate between polls. Interpolating would display a percentage the server
  never returned, which the anti-goal in §2 forbids. The bar therefore jumps at
  each poll (in 1-percentage-point steps, since the API's percentages are
  integers). The *countdown* is what moves continuously.
- **Bar colour** by remaining percentage: green ≥ 50%, amber 20–49%, red < 20%.
  Exhausted (`status: 2`) renders as a 0% bar in red.
- **Status dot**: green = last poll succeeded and the last good value is younger than
  2× the poll interval (10 min at the default 5-min cadence); amber = the poll failed
  or the value is staler than that; red = no value ever received.
- **Countdowns** tick locally every second from the millisecond offsets captured at
  poll time, so they stay smooth without extra API traffic.
- **Never blank.** On poll failure the widget dims slightly and the dot turns amber,
  keeping the last known percentages visible but clearly marked as not current.
- **Rows hide themselves when not applicable.** A window with `status: 3` is not
  rendered at all; `status: 2` renders as exhausted (§5). A window whose `end_time`
  has passed renders as "resetting…" until a new window appears.

### Poll cadence

**Every 5 minutes**, chosen by the user. That is 288 requests/day against an
undocumented endpoint with no published rate limit — comfortably light, and the
remaining percentage changes too slowly for a faster poll to matter. The
countdown ticks every second locally regardless, so the widget still feels live;
only the percentage is on a 5-minute refresh.

A **Refresh now** tray item forces an immediate poll, and a successful manual
refresh resets the backoff ladder.

### The setup state

The widget has one non-quota state. If no key can be resolved, the card replaces its
contents with a short setup form: a masked single-line input, a **Save** button, and
a one-line hint about where the key comes from. Saving writes
`%APPDATA%\com.minimaxusage.widget\config.json` and re-resolves immediately — no
restart. The card returns to the quota view as soon as a poll succeeds.

This is deliberately a **state of the existing 280×158 card**, not a separate
settings window. A second window means a second frameless/transparent surface to
position, style, and test, and the widget's whole value proposition is that it is
one small always-there thing. The setup state only appears when the widget would
otherwise be useless, and it is gone the moment a key is saved.

The key is never displayed back in full after saving — the input is masked and the
stored value is not re-rendered.

### Look

Translucent charcoal (`rgba(18,18,20,0.82)`) with `backdrop-filter: blur(18px)`,
1px `rgba(255,255,255,0.08)` border, 12px radius, subtle shadow. System font stack,
no web fonts. Dark glass was selected by the user — it reads over both light and dark
wallpapers and does not glow at night.

### Window behaviour

| Property | Value |
|---|---|
| `decorations` | `false` — frameless |
| `transparent` | `true` — the rounded glass card needs it |
| `alwaysOnTop` | `true` |
| `skipTaskbar` | `true` — it is an overlay, not an app window |
| `resizable` | `false` |
| `shadow` | `false` (Windows cannot combine shadow with transparency reliably) |
| Initial position | top-right of the primary work area, 24px inset |
| Drag | whole card is a drag region (`data-tauri-drag-region`) |
| Position memory | persisted via `tauri-plugin-window-state` |

### Autostart

Enabled by **default**, managed at runtime by `tauri-plugin-autostart` — the tray
checkbox reads and writes the same state.

Two corrections to the earlier draft of this spec, both now settled:

- **It is logon, not boot.** On Windows, `tauri-plugin-autostart` writes
  `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`. That fires when the user
  *logs in*, not when the machine boots. A true boot-time start needs a Windows
  Service, which is disproportionate for a widget this small and would need
  elevation. The menu item therefore reads **"Start with Windows"** and the
  behaviour is "start when I log in".
- **Runtime-managed, not installer-registered.** No NSIS hooks. The plugin owns the
  registry entry; the checkbox toggles it and reflects its actual state on open.
  This avoids the installer and the running app disagreeing about whether
  autostart is on.

The widget **shows itself at launch**, including when launched by autostart — the
point of the tool is that the number is already on screen. The tray icon remains
the way to hide it.

### Tray icon

Left-click: show/hide the widget. Right-click menu:
- Show / hide widget
- Refresh now
- Open MiniMax console → `https://platform.minimax.io/console/usage` (the official
  "Plan usage" page, per MiniMax's [usage-rules doc](https://platform.minimax.io/docs/m-plan/usage-rules))
- Start with Windows (checkbox → `tauri-plugin-autostart`)
- Quit

---

## 7. Architecture

```
┌──────────────────────────────────────────────┐
│ Rust (src-tauri)                             │
│                                              │
│  poll loop (tokio interval, 5 min)           │
│    └─ quota::fetch()  ──reqwest──▶ api.minimax.io
│         │        (primary URL, then fallback) │
│    key::resolve()                            │
│    ├─ MINIMAX_WIDGET_KEY                     │
│    ├─ %APPDATA%/com.minimaxusage.widget/      │
│    └─ ~/.claude/settings.json                │
│                                              │
│  emit("quota", Quota) ──────┐                │
└─────────────────────────────┼────────────────┘
                              ▼
┌──────────────────────────────────────────────┐
│ Frontend (vanilla TS + Vite)                 │
│  render bars, percentages, countdowns        │
│  tick countdowns locally each second         │
│  format.ts: ms → "3h 50m" / "6d 12h"        │
└──────────────────────────────────────────────┘
```

`tokio` is a direct dependency (with the `time` feature) for the poll interval —
`tauri::async_runtime` re-exports `spawn` and the sync primitives but not
`tokio::time::sleep`.

### Source layout

```
mini-widget/
├── src/                      # frontend
│   ├── main.ts               # event listener + render loop
│   ├── style.css             # dark glass card
│   ├── format.ts             # ms → "3h 50m" / "6d 12h"
│   └── format.test.ts        # node --test unit tests for format.ts
├── src-tauri/
│   ├── src/
│   │   ├── main.rs           # setup, plugins, tray, commands
│   │   ├── quota.rs          # API client + response types
│   │   ├── key.rs            # key resolution
│   │   └── settings.rs       # widget's own config file
│   ├── tauri.conf.json
│   └── Cargo.toml
├── docs/superpowers/specs/
└── scripts/install-toolchain.ps1
```

### Where the duration formatter lives

**In TypeScript, in the frontend** — `src/format.ts`. The frontend owns the per-second
tick, so the formatter belongs with it. The Rust side sends raw milliseconds and
does no formatting.

It is tested with **Node's built-in test runner**, not a framework. Node 24 strips
TypeScript types natively, so `node --test src/format.test.ts` runs the real
shipping module with **zero new dependencies** — verified working on this machine
(Node v24.14.0, native type-stripping, `tests 1 / pass 1`).

The earlier draft of this spec asked for a Rust unit test of "format.rs", which does
not exist in the layout. That was wrong: it would have meant testing a copy of the
formatter that the app never calls. The test now covers the code that actually ships.

### Tauri v2 plugins used

| Plugin | Stable version | Why |
|---|---|---|
| `tauri-plugin-autostart` | 2.7.0 | Launch at Windows logon (user chose Yes) |
| `tauri-plugin-window-state` | 2.5.1 | Remember widget position |
| `tauri-plugin-opener` | 2.7.3 | Open the MiniMax console URL from the tray menu |
| `tauri-plugin-single-instance` | 2.5.5 | Second launch focuses the existing widget instead of starting a duplicate |

(3.x of each plugin exists only as alpha; the stable 2.x line is what Tauri 2.13
targets, so the versions above are pinned.)

The HTTP client is **plain `reqwest` added directly to `Cargo.toml`** — the
`tauri-plugin-http` plugin is not used, because it exposes no Rust-side API and the
frontend never makes network calls (all I/O happens in Rust, §4). `reqwest` needs
an explicit TLS feature: `native-tls` (Windows Schannel, no OpenSSL to vendor) plus
`json`.

Tray itself is core Tauri (`tauri::tray::TrayIconBuilder`), not a plugin.

---

## 8. Error handling

| Situation | Behaviour |
|---|---|
| No key resolvable | Widget shows the **setup state** (§6): a masked key input and Save button. No crash, no silent 0%. |
| Poll fails (network / 401 / 5xx) | Keep last good values, dim the card, dot → amber, retry with exponential backoff (5 min → 10 min → 20 min, capped at 30 min). On a 401 specifically, surface "key rejected" — that needs user action, not a retry. |
| **429 (rate limited)** | Treated as a poll failure, but with its own message ("rate limited, backing off") and it counts toward the same backoff ladder. A 429 does **not** clear the last good values and does **not** turn the dot red — it is a temporary condition, and the backoff ladder already handles it. Because there is no published limit for this endpoint and no `x-ratelimit-*` headers to read, the widget cannot know when it is safe again; it just backs off to the 30-minute cap and stays there until a poll succeeds. |
| Malformed JSON / unexpected shape | Treated as a poll failure; the parser is strict about the fields it needs and lenient about extra fields. |
| `base_resp.status_code != 0` | Treated as an error with `status_msg` surfaced in the tooltip. |
| Primary endpoint 404s / stops parsing | The client falls back to the second URL shape automatically (§5). Both shapes are tried on every failure, so a silent change to one does not blind the widget. |
| Clock skew | Countdowns derive from server-provided ms offsets, so local clock drift only affects the display tick by the drift amount, not the quota numbers. |

---

## 9. Deferred (explicitly out of scope for v1)

- **Threshold notifications** — the API gives everything needed (percent + reset times),
  so "notify me when weekly drops below 20%" is a small follow-up via
  `tauri-plugin-notification`. Not in v1.
- **24-hour usage sparkline** — requires persisting poll history locally
  (`tauri-plugin-store`). Not in v1.
- **Video-model quota row** — the API's `model_remains` array can carry more than one
  entry (e.g. a separate video plan). v1 renders the `general` entry only; a future
  version should render one row per entry.
- **China-region endpoint support** — a config toggle once needed.

---

## 10. Testing

**Rust unit tests** (`cargo test` in `src-tauri/`):
- **Response parser**: a fixture JSON (the captured real response from §5)
  deserializes to the right `Quota` struct; a body with `status_code != 0` is an
  error; a body missing `current_interval_remaining_percent` is an error; extra
  unknown fields are ignored.
- **Status mapping**: `status: 3` → row hidden, `status: 2` → row exhausted,
  `status: 1` → row normal.
- **Key resolution**: given a temp `~/.claude/settings.json` fixture, the resolver
  returns the `env.ANTHROPIC_AUTH_TOKEN` value; `MINIMAX_WIDGET_KEY` wins over both.
- **Config round-trip**: save a key to a temp `config.json`, read it back.

**Frontend unit tests** (`node --test src/*.test.ts`, no new dependency):
- **`format.ts`**: `13807397` ms → `"3h 50m"`, `563450922` ms → `"6d 12h"`,
  `0` → `"0h 0m"`, negative → clamped to `"0h 0m"`, `> 7d` → `"7d 0h"`.

**Manual verification**:
- Run the built app, confirm the numbers match `https://platform.minimax.io/console/usage`
  side by side.
- Drag the widget; restart the app; confirm the position is remembered.
- Restart Windows; confirm the widget auto-launches at logon (Run key) and that the
  tray checkbox reflects reality.
- Block the network; confirm the card dims, the dot turns amber, the last values
  stay visible, and the backoff ladder engages.

---

## 11. Build & packaging

- `npm run tauri dev` for development.
- `npm run tauri build` → NSIS installer at
  `src-tauri/target/release/bundle/nsis/*.exe`.
- The installer does **not** write the autostart registry entry. `tauri-plugin-autostart`
  owns it at runtime, and the app enables it on first run (§6).

---

## 12. What is left for the builder

1. Scaffold the Tauri v2 project (vanilla TS template, npm) into the working dir.
2. Implement `key.rs`, `quota.rs`, `settings.rs`, and `main.rs` (setup, tray, plugins,
   the `get_quota` command, the `save_key` command).
3. Implement the frontend (`main.ts`, `style.css`, `format.ts`), including the setup
   state.
4. Write the tests from §10 (Rust `cargo test` + `node --test`).
5. Build, run, verify numbers against the console.
6. Package the NSIS installer.

### Open items for the user

- The vanilla-TypeScript frontend (§4) is a judgement call; say the word and it
  becomes Vue.

---

## Appendix: sources

- MiniMax-AI/cli issue #249 — quota endpoint, `current_weekly_remaining_percent` /
  `current_interval_remaining_percent` are integers, `https://api.minimax.io/v1/token_plan/remains`
- MiniMax-AI/cli issue #173 — the endpoint conflates "no usage so far" with
  "no allowance at all"; `status: 3` can report 100% remaining while calls fail
- MiniMax-AI/MiniMax-M2 issue #88 — the quota endpoint is undocumented and is not in
  the public API reference
- MiniMax-AI/MiniMax-M2 issue #99 — `current_interval_usage_count` is mislabeled;
  it carries remaining quota, not consumed usage
- farion1231/cc-switch — `GET .../v1/api/openplatform/coding_plan/remains`,
  `Authorization: Bearer sk-cp-…`; status 2 = exhausted, status 3 = hidden
- s3ntin3l8/runway-ai-usage-tracker (minimax collector) — status 1/2 = bucket owned
- mynameistito/opencode-usage-limits — weekly window counted only when
  `current_weekly_status == 1`
- JochenYang/minimax-status — confirms the `sk-cp-` key is the Token Plan key, distinct
  from the standard pay-as-you-go platform key
- MiniMax docs — [M Plan usage rules](https://platform.minimax.io/docs/m-plan/usage-rules)
  (console usage page URL, window semantics), [rate limits](https://platform.minimax.io/docs/guides/rate-limits)
- Tauri v2 docs — `WindowConfig` (`decorations`, `transparent`, `alwaysOnTop`,
  `skipTaskbar`, `shadow`), `TrayIconBuilder`, `async_runtime`, plugin list, v2.13.0 release
- Node.js v24 — native TypeScript type-stripping + built-in `node --test` runner
  (verified locally: `tests 1 / pass 1`, no extra dependency)
