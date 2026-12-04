# MiniMax Usage Widget — Design

**Date:** 2026-12-02
**Status:** Approved — ready to plan
**Working dir:** `C:\Users\jezre\Documents\proj\mini-widget`

**Revision note.** This revision adds three features at the user's request:
manual start/stop of the usage monitor with a persisted setting (§6), watching a
chosen Claude Code session (§6), and an audible alarm when that session
finishes a turn (§6). Everything marked *verified* below was checked against
this machine — live API responses, the actual transcript files, and compiled
crate sources — rather than taken from documentation.

**Builder-check note.** A second pass over the full transcript corpus (154,051
lines, 318 files) corrected two claims in the earlier revision — where subagent
transcripts live, and the stated reason for the `isSidechain` clause — and
resolved twelve implementation-detail questions that the previous draft left to
the builder: which files "use latest" may consider, what counts as a complete
line, when a resume polls, what happens when a completion lands on a ringing
alarm, which events acknowledge it, how the byte offset advances, which
`ai-title` is shown, the pause-state display, what a restored watch does, the key
storage format, and one contradiction about the notification dependency. The
answers are folded into §6, §7, §8, §9 and §10 below.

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
- **Manual start/stop of the usage monitor**, on by default, with a persisted
  setting controlling whether it auto-starts on launch (§6).
- **Watch a chosen Claude Code session** and **raise an audible alarm when that
  session goes idle** — its agent has finished a turn *and* nothing is still
  running in the background — so a long task completing is noticed from across
  the room without checking the console (§6).

### Non-goals
- Not a general MiniMax console. No model picker, no account management, no
  ability to change plans.
- Not cross-platform. Windows only.
- Not a general-purpose alerting system. The widget raises exactly one kind of
  alert: **"the Claude session you are watching finished a turn"** (§6). Quota
  threshold alerts are deliberately deferred, see §9.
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
- **Must not** fire the session alarm on a false positive. A finished subagent, a
  truncated response, or a synthetic local message must never trigger it — see §6.
- **Must not** fire the session alarm while the session is still working. A turn
  that ends while a background agent is still running is **not** the end of the
  session's work, so the alarm is held until the session is idle — see §6.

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
| The Claude Code transcript format is **internal and undocumented** — `.jsonl` files under `~/.claude/projects/<encoded-cwd>/<session-id>.jsonl` | Live inspection of 317 files | The completion trigger is defined defensively (§6) and matches only one exact shape, so a format change degrades to "no alarm" rather than to a wrong alarm |
| Transcripts reach **25 MB** and are append-only | Live measurement | The watcher tails by **byte offset** and never re-reads a file from the start (§6) |
| Windows Focus Assist / Do Not Disturb can suppress toasts | Platform behaviour | The alarm's primary channel is a **synthesised WAV played through `PlaySoundW`**, which bypasses toast suppression. The toast is a secondary channel only (§6) |
| Windows only displays a toast for an **AppUserModelID that is registered**, which comes from an installed Start-menu shortcut | Platform behaviour | The toast is verified in the **installed** build, not in `tauri dev`. The chime is unaffected and rings in both (§6) |
| `tauri-plugin-notification` v2 cannot brand its toasts on Windows | Verified in the crate sources | The toast uses `notify-rust` directly with the widget's own AppUserModelID, so it appears under the widget's name instead of "Windows PowerShell" (§6) |
| `PlaySoundW` is a `windows`-crate API that Tauri does not expose | Compiled locally against `windows 0.62.2` | `windows = { version = "0.62", features = ["Win32_Media_Audio"] }` — the same `0.62` line Tauri 2.13 already depends on, so it unifies rather than duplicating the crate (§7) |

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

The entire UI is a header, two progress bars, two countdowns, a status
indicator, a watch row, and a setup form. That is a few hundred lines of
TypeScript with no framework involved. **Chosen: vanilla TypeScript + Vite.** A
framework would add a dependency and a build step for components that do not
recur. (User has `@vue/cli` installed globally, so Vue would be a familiar
choice — this is a judgement call, easy to change if they prefer it.)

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

### Layout (300 × 224 logical px, frameless)

```
┌────────────────────────────────────┐
│ MiniMax  Token Plan      ● LIVE  ⏸ │
│                                    │
│ 5-HOUR    ▓▓▓▓▓▓▓░░░          95% │
│ resets in 3h 50m                   │
│                                    │
│ WEEKLY   ▓▓▓▓▓▓▓▓░░          97% │
│ resets in 6d 12h                   │
│ ────────────────────────────────── │
│ 🔔 WATCH  "MiniMax usage widget"   │
│ e7bf25f2 · listening            ×  │
└────────────────────────────────────┘
```

While the alarm is ringing the watch row is replaced by the alarm state:

```
│ 🔔 ALARM — 2 turns finished         │
│ "MiniMax usage widget"      [Stop] │
```

The card grew from 280×158 because the session watch row and the monitor toggle
were added. The exact height is tuned at build time so the content fits without
scrolling; the width stays at 300 px.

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
- **One indicator, four states.** The header carries a single status indicator — a
  coloured dot and a label — so nothing on the card can contradict anything else:

  | State | Colour | Label | Meaning |
  |---|---|---|---|
  | `LIVE` | green | `LIVE` | Polling is on, the last poll succeeded, and the last good value is younger than 2× the poll interval (10 min at the default 5-min cadence) |
  | `PAUSED` | amber | `PAUSED` | The user paused the monitor. The numbers are the last known ones and are **not** being refreshed |
  | `STALE` | amber | `STALE` | Polling is on, but the last poll failed, or the value is older than 2× the poll interval |
  | `NO DATA` | red | `NO DATA` | No value has ever been received |

  The **card is dimmed whenever the indicator is not `LIVE`**. One rule, one
  cause: "dimmed" always means "these numbers are not currently live", whether
  the reason is a pause or a failure. There is no separate dot colour to keep in
  sync with the badge — there is only the badge.
- **Countdowns** tick locally every second from the millisecond offsets captured at
  poll time, so they stay smooth without extra API traffic.
- **Never blank.** On poll failure the widget dims and the indicator reads
  `STALE`, keeping the last known percentages visible but clearly marked as not
  current.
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

### Manual start / stop of monitoring

**One persisted switch, `monitoring_enabled`, defaulting to `true`.**

The user asked for the monitor to start by default and for a setting to control
that. That is a single boolean, persisted in the widget's own config file
(`%APPDATA%\com.minimaxusage.widget\config.json`, alongside the API key), and it
is **both** the runtime state and the launch state:

| Situation | Behaviour |
|---|---|
| First run, no config file | `monitoring_enabled = true` → polling starts immediately |
| User clicks ⏸ in the card header, or unticks the tray checkbox | Polling stops. The state is persisted, so it stays off across restarts |
| User clicks ▶ again | Polling resumes at the next scheduled tick, and the backoff ladder resets |
| App launches with `monitoring_enabled = false` | The widget shows, but does not poll. The indicator reads `PAUSED` |

**Resume is not an instant poll.** The poll loop is a single long-lived interval
that is *gated* by `monitoring_enabled`, not torn down and rebuilt on pause.
While paused the tick fires and does nothing — no request, no backoff state. On
resume, the next poll is the next tick on the launch-anchored 5-minute cadence,
so it can be up to 5 minutes away; **Refresh now** is there for when the user
wants the number immediately. Anchoring the cadence to launch rather than to the
last poll also keeps the request pattern predictable across pause/resume cycles.

**While paused:** no requests are made, and no backoff timer is running. The card
keeps displaying the last known percentages, dimmed, with the indicator reading
`PAUSED`, and the countdowns keep ticking (they are local, §6). Nothing is
blanked, and nothing is stale-but-undisclosed — the `PAUSED` label says plainly
that the numbers are not being refreshed.

**Refresh now** still performs a single poll while paused, because a manual
refresh is an explicit user action and refusing it would be surprising. It does
**not** re-enable the scheduled polling — that would silently undo a pause the
user just set. A successful manual refresh updates the numbers but leaves the
indicator reading `PAUSED`: the indicator describes the *monitoring mode*, not
the freshness of the numbers, and the mode really is paused.

The switch is presented in two places, both bound to the same boolean and always
in sync: a **⏸ / ▶ button in the card header**, and a **checkbox in the tray
menu**. The tray is the right home for it when the card is hidden; the card is
the right home when the card is visible.

### Watching a Claude Code session

The user wants to be told when a watched Claude Code session finishes a turn,
without watching the console.

**Input: a session id, pasted.** The user chose this over a picker list. The
session id is the transcript file's name stem — Claude Code prints it in
`/status` and accepts it back via `claude --resume <id>`. The card shows an
inline input in the watch row for pasting it.

The watch row carries four controls: the **input**, a **Watch** button, the
**"Use latest"** convenience button, and — once a session is armed — an **×**
that un-watches it. In the `alarm` state the row shows a **Stop** button instead
of `×` (acknowledging the alarm is a different act from un-watching), and in the
`ended` state it shows **Watch again**.

To make pasting practical without turning into a list-picker, one convenience
button sits next to the input: **"Use latest"**, which fills the field with the
session id of the **most recently modified main transcript** under
`~/.claude/projects/`. In practice that is the session the user is currently
working in. It fills the field but does **not** arm the watcher — the user still
presses **Watch**.

**Two kinds of file live under `~/.claude/projects/`, and only one of them is a
session:**

| Path shape | What it is |
|---|---|
| `projects/<encoded-cwd>/<session-id>.jsonl` | A **main** session transcript. The file stem is the session id |
| `projects/<encoded-cwd>/<session-id>/subagents/agent-<hex>.jsonl` | A **subagent** transcript. Its stem is not a session id and it can never be watched |

The distinction is load-bearing, not pedantry. A recursive "most recently
modified `.jsonl`" search currently returns a **subagent** file — on this machine
the newest transcript under `~/.claude/projects/` is
`…/mini-widget/<session-id>/subagents/agent-<hex>.jsonl`, newer than the main
session file it belongs to. Feeding that stem to the watcher would either fail
to resolve, or arm the watcher on a file in which every assistant entry is a
subagent entry — which never satisfies the completion trigger. That is a
silently deaf widget, the worst failure mode this feature has.

So both **"Use latest"** and **resolution** are restricted to **depth-2 main
transcripts**: `projects/*/<uuid>.jsonl`. The stem must parse as a UUID; anything
else is rejected as "session not found" rather than being half-matched.

**Resolution.** The watcher looks for `~/.claude/projects/*/<session-id>.jsonl`
among the main transcripts only. If several project directories contain the
same id, the most recently modified one wins. If none matches, the card shows
**"session not found"** and the previous watch is left untouched.

**Identity, so the user can confirm they picked the right session.** Once
resolved, the watch row shows the session's `ai-title` if the transcript has one
(Claude Code writes `{"type":"ai-title","aiTitle":"…"}`), the decoded project
directory name otherwise, plus the short id (`e7bf25f2`). The title is what makes
this trustworthy — it is the same label Claude Code shows for the session.

The title is taken from the **last `ai-title` entry in the first 1 MB** of the
transcript (84 of the 142 main transcripts have one, sometimes many, and two of
them are *revised* mid-session), and it is then kept **live**: the tailer
already reads every appended line, so a later `ai-title` entry simply replaces
the displayed title. The 1 MB cap keeps arming cheap on a 25 MB transcript. The
title is cosmetic, and a stale one is corrected by the live update within a
tick or two.

**Tailing.** The watcher polls the transcript file every 2 seconds, tracking a
**byte offset**. Each tick it reads only the bytes appended since the last tick,
splits them into complete lines, and holds any trailing partial line in a buffer
until the rest arrives. A file that is 25 MB is never re-read from the start.

**A complete line is one terminated by `\n`.** The corpus supports that model:
all 318 transcripts end with `\n`, and not one mid-file line lacks its
terminator. The largest single line is 2 MB, so the buffer is capped at **8 MB**;
on overflow the buffer is dropped and the reader resyncs at the next `\n`, so one
pathological line can never grow the buffer without bound.

**Idle flush.** A newline is the normal terminator, but a writer that dies
mid-write leaves a final line without one — and that line may be exactly the
completion the user is waiting for. So: if the file has not grown for **3 ticks
(6 seconds)** and the buffered bytes parse as a complete JSON object, the buffer
is treated as a complete line and processed. This cannot produce a false alarm,
because the trigger is an exact shape — a truncated line simply does not parse.
The flush applies only to the trailing buffer.

**The offset advances by the bytes actually read**, not by the file length
observed before the read. A write landing between the metadata read and the file
read would otherwise be silently skipped — a missed turn, and so a missed alarm,
with no error anywhere.

**If the file shrinks** (length below the offset) it was replaced or rotated, so
the offset resets to **0** and the file is re-scanned — with the alarms from that
re-scan **suppressed**. The re-scan is a re-arm, not a replay: only turns that
complete *after* the reset can ring. Without the suppression, replacing a
transcript would fire a burst of alarms for turns that had already finished.

The path is resolved **once, at arm time**. A session does not move between
project directories, and re-resolving every tick would only add failure modes.

The watcher **arms at the current end of the file**. Turns that completed before
the watcher was armed do not fire the alarm — the user is asking to be told
about things that happen *from now on*. **A watch restored from the config on
app restart arms the same way**, at the current end of the file: turns that
finished while the app was closed do not alarm. Opening with a burst of alarms
for old turns would be worse than missing them, and the user is at the machine
when the app starts.

#### The completion trigger

**Fires when, and only when, a newly appended line is:**

```json
{"type":"assistant","isSidechain":false,
 "message":{"stop_reason":"end_turn","content":[{"type":"text","text":"…"}]}}
```

That is: `type == "assistant"`, `isSidechain` is not `true`, `message.stop_reason
== "end_turn"`, and `message.content` contains a block with `"type":"text"`.

**Every clause of that rule is load-bearing, and the reasoning was measured
against the transcripts on this machine (154,051 lines across 318 files):**

| Clause | Why |
|---|---|
| `stop_reason == "end_turn"` | `tool_use` means the agent is still working. `stop_sequence` is a synthetic/local message (`"model":"<synthetic>"`, zero usage). `max_tokens` is a truncated response. `null` is mid-turn. None of them are "done" |
| `isSidechain != true` | **Correction to an earlier draft of this spec.** Subagent turns are *not* appended to the same file — Claude Code writes them to a separate `subagents/agent-<hex>.jsonl`. All 32,081 assistant entries in the 142 main transcripts have `isSidechain: false`, and all 17,075 `isSidechain: true` entries live in the subagent files. The clause is therefore **belt-and-braces** on the files actually watched. It is kept because it costs nothing and because the rule is a *safety* rule — "never alarm on something that is not this session's own turn" — that should hold even if Claude Code changes where it puts subagent transcripts. The clause is right; only its stated reason was wrong |
| **`content` contains a `text` block** | **A `thinking`-only `end_turn` is followed by another assistant entry with `end_turn` + `text` — in 108 of 108 observed cases, with zero exceptions.** Firing on every `end_turn` would therefore double-fire on most turns: 266 of the 397 main-chain `end_turn` entries are thinking-only. Firing on the `end_turn` that carries the text fires exactly once per completed turn — verified against 66 sampled user-prompt segments, 66 of which produced exactly one fire |

Also measured: `end_turn` entries never carry an empty text block (0 out of 294),
so "has a text block" and "has a non-empty text block" are equivalent and no
extra guard is needed. `content` is an array in 49,145 of 49,145 assistant
entries; text blocks carry exactly `{type, text}`; no `end_turn` entry has a
synthetic model; and no non-assistant entry type carries
`message.stop_reason == "end_turn"`. The `turn_duration` system entry was
rejected as a trigger because its count does not match the `end_turn` count
(35 vs 28 in one file) — it is emitted per turn, not per completion.

Each completion is processed exactly once because it is read from a byte offset
that only moves forward.

#### The idle gate

**A completion is not an alarm. A completion is a HELD ANSWER, released only when
the session is idle.**

The completion trigger above fires at the end of every turn, and a turn can end
while a background agent is still running. Measured over 144 transcripts on this
machine, **125 of 618 real turn ends (20%) had a background agent still
running** — firing at the turn end would ring the alarm a fifth of the time
while the work was still in progress.

Claude Code writes the counter the user sees — the harness's own
`Waiting for 1 background agent to finish` — into the transcript. Immediately
after each finished turn it appends a `system` / `turn_duration` record:

```json
{"type":"system","subtype":"turn_duration","durationMs":12345,"messageCount":7,
 "pendingBackgroundAgentCount":2}
```

**`pendingBackgroundAgentCount` is ABSENT when nothing is pending. It is never
`0`.** The field sits at the top level of the record, beside `type` and
`subtype`.

So the gate is:

| The turn-end record says | The alarm |
|---|---|
| `pendingBackgroundAgentCount` is absent, or `0` | **released** — the session is idle |
| `pendingBackgroundAgentCount` is `2` | **held** — two subagents are still running; the finished turn is still **counted** |
| `pendingBackgroundAgentCount` is present but not a number | **held** — a malformed count is never read as "idle" |

The harness's counter is the authority. The widget does **not** re-implement the
count: tracking the agents itself is unreliable — 15 of 121 background-command
launches never produce a matching notification, and 129 notifications arrive for
commands launched elsewhere — and a self-computed count risks never releasing
the alarm at all.

Measured consequences, over 103 sessions that carry turn-end records: 140 turn
ends reported a pending agent, and **129 of them (92%) are eventually followed
by a turn-end record with the field absent** — that is the release point. The
remaining 8% are sessions whose transcript simply stops while an agent was
outstanding (the session was closed or abandoned); there, silence is the right
outcome, so there is no timeout fallback. A timeout would ring the alarm during
a genuinely long-running agent, which is exactly what this gate exists to
prevent.

The gate holds the **latest** completion's excerpt, so when the alarm finally
rings it reports the session's final answer rather than an earlier "I will wait
for…" message. It is **per watched session**: a completion held for one session
can never be released by another session's turn-end record.

**The gate also counts the turns it holds.** A turn that finishes while a
background agent is still running is a **finished turn**: it is held, it is
counted, and it is only the *alarm* that waits. The count therefore starts at
the first turn the gate **holds**, not at the moment the alarm first rings — a
turn that is deferred by a pending record is still a turn that finished, and it
is counted when the gate is finally released. The count is drained at the
release and handed to the alarm, which adds it to the episode's total.

**Dismissing the alarm clears the episode, not the gate.** Acknowledging the
alarm empties the episode's own count, but a turn the gate is still holding
stays counted: it is handed to the next release and counted in the next
episode.

The gate releases on **any** idle turn-end record, not on a record paired with
the completion it held. This is deliberate: the harness's counter says whether
*something* is still running, not which turn is waiting for it, and the
transcripts show that a pending record is followed by an idle record once the
background work is done. Pairing a completion with its own turn-end record
would add no accuracy and would risk holding the alarm forever when the pair
never arrives.

**Re-watching a session discards a held answer.** The gate belongs to the watch
and a watch starts empty, and the tailer arms at the end of the transcript: the
turn-end record that would have released the held answer has already been read
and can never be read again. That turn therefore never rings the alarm.

**Background shell commands do not hold the alarm.** The harness's counter
deliberately does not count them, so a long-running build does not delay the
notification — by the user's explicit decision.

**This is not a Claude Code hook.** Claude Code supports a `Stop` hook, but the
user's `~/.claude/settings.json` has no `Stop` hook and adding one would mean
editing their global Claude configuration. Tailing the transcript is read-only
and touches nothing.

### The alarm

When a held completion is **released** — that is, when the session is idle (§6)
— the widget raises an alarm on **two channels**.

**Channel 1 — the chime (primary).** A short, synthesised WAV is played through
the Windows `PlaySoundW` API:

- The WAV is **synthesised in Rust at runtime** — a 3-note ascending arpeggio
  (880 → 1108 → 1318 Hz), 120 ms per note with a soft attack/decay envelope,
  44.1 kHz 16-bit mono PCM. No audio asset is shipped, so there is nothing to
  license and nothing to download.
- It is written once to `%TEMP%\minimax-widget-chime.wav` at startup, because
  `PlaySoundW` with `SND_FILENAME` takes a path.
- Played with `SND_FILENAME | SND_ASYNC`, which is non-blocking and does not
  interrupt the UI thread.
- This channel bypasses **Focus Assist / Do Not Disturb**, which can suppress
  toasts. That is why it is the primary channel and the toast is not.

**Channel 2 — the toast (secondary).** A Windows toast titled *"Claude session
finished"* whose body is the session label and the first ~140 characters of the
agent's final answer, newlines collapsed. The toast is shown **once** when the
alarm first fires, not on every repeat — a toast every 30 seconds would be noise.

The toast is produced with the **`notify-rust` crate directly**, not with
`tauri-plugin-notification`. The reason is concrete, and was verified in the
crate sources rather than assumed:

- `tauri-plugin-notification` v2.8.1 delegates to `notify-rust` on Windows and
  **exposes no `app_id` setter**. `notify-rust`'s Windows backend falls back to
  `Toast::POWERSHELL_APP_ID` when no app id is supplied, so every toast would
  be branded **"Windows PowerShell"** with the PowerShell icon — exactly the
  behaviour the plugin's own docs describe (*"Shows powershell name & icon in
  development"*).
- Calling `notify_rust::Notification::new().app_id("com.minimaxusage.widget")`
  directly lets the toast carry the widget's own identity instead.

The trade-off of calling `notify-rust` directly is that it is a plain crate
rather than a Tauri plugin: no plugin registration, no JS permission entries, no
frontend involvement — the toast is raised from Rust, which is where the alarm
lives anyway.

**The toast only appears once the app is installed.** Windows only displays a
toast for an AppUserModelID that is registered, and registration comes from a
Start-menu shortcut — which the NSIS installer creates using the bundle
identifier. So:

- In `tauri dev`, the toast is dropped and **only the chime rings**. That is
  expected, not a bug.
- In the installed build, the toast appears branded as the widget.
- Either way **the chime rings**, because it goes through `PlaySoundW` and is
  subject to no notification settings at all.

`notify-rust 4.19` depends on `tauri-winrt-notification 0.8`, which depends on
`windows ^0.62` — the same `windows` line Tauri 2.13 and the chime use — so the
`windows` crate appears **once** in the dependency tree, not three times.

**Repetition.** The chime repeats every **30 seconds until acknowledged**, so
a user who is away from the desk hears it and can come silence it. The toast
does not repeat.

**One alarm episode, several completions.** If another turn completes while the
alarm is already ringing, it is the *same* episode: the 30-second timer is **not**
restarted (the next chime still comes at the next 30-second boundary, so the
alarm stays urgent rather than being pushed out by continued activity), the toast
is **not** shown again (a toast every 30 seconds would be noise), and the card
shows the **count** of turns that have finished in this episode —
`🔔 ALARM — 2 turns finished`. The count is the number of **finished turns**,
and a turn that the gate held counts the moment it finishes, not the moment the
alarm rings: a turn deferred by a pending background agent is already a finished
turn, so it is in the count even though the alarm waited for it. Acknowledging
clears the alarm and the count together.

**Acknowledgement.** Any of these stops the alarm and returns the card to its
normal state:

- clicking anywhere on the widget card (including the ⏸/▶ header button),
- the widget window regaining focus,
- **showing the card from the tray** — walking over and opening the widget is
  the user checking on it, which is exactly the act the alarm was asking for,
- the tray menu item **"Stop alarm"**,
- the watch row's **Stop** button while the alarm is ringing,
- un-watching the session.

Acknowledgement is idempotent and reaches the Rust side through an `ack_alarm`
command; every listed event is wired to it.

**The watch row is a small state machine**, and the alarm state has precedence
over the others:

| State | Shown as | Meaning |
|---|---|---|
| `not-watched` | input + **Watch** button | No session id configured |
| `watching` | `e7bf25f2 · listening` | Armed and tailing |
| `alarm` | pulsing `🔔 ALARM — N turns finished` + **Stop** | A completion fired and is not yet acknowledged |
| `ended` | `session ended` + **Watch again** | The transcript was deleted or rotated |
| `not-found` | `session not found` + the input | The pasted id resolved to nothing |

`alarm` wins over `watching` and over `ended`. In particular, **if the watched
transcript is deleted while the alarm is ringing, the alarm keeps ringing** —
the file disappearing *is* the completion the user wanted to hear about — and the
row stays in the `alarm` state. Only after the alarm is acknowledged does the
row fall back to `ended`.

The **Stop** button in the `alarm` state acknowledges the alarm; it is not the
same control as un-watching. Un-watching (clearing the id) is a separate `×`
next to the input, and it also acknowledges.

**While the alarm is ringing**, the watch row shows a pulsing `🔔 ALARM` state
with the session label and a **Stop** button. The alarm is owned by the Rust
side, so it keeps ringing while the card is hidden — which is the entire point.

**Volume** is whatever the system volume is set to; `PlaySoundW` offers no
per-sound volume control, and adding a `waveOut` mixer handle for one chime is
not worth it. If the temp file cannot be written, the alarm degrades to the
toast alone and logs the reason.

**The alarm is per-turn, not per-task.** Every completed turn rings, because
Claude Code turns are the only completion signal that exists (§"The completion
trigger"). A long task that runs for twenty minutes and finishes produces one
ring at the end; a task that pauses for your input and continues produces a ring
at each pause. This is the behaviour the user chose.

### The setup state

The widget has one non-quota state. If no key can be resolved, the card replaces its
contents with a short setup form: a masked single-line input, a **Save** button, and
a one-line hint about where the key comes from. Saving writes
`%APPDATA%\com.minimaxusage.widget\config.json` and re-resolves immediately — no
restart. The card returns to the quota view as soon as a poll succeeds.

This is deliberately a **state of the existing 300×224 card**, not a separate
settings window. A second window means a second frameless/transparent surface to
position, style, and test, and the widget's whole value proposition is that it is
one small always-there thing. The setup state only appears when the widget would
otherwise be useless, and it is gone the moment a key is saved.

The key is never displayed back in full after saving — the input is masked and the
stored value is not re-rendered.

**The key is stored in plaintext** in
`%APPDATA%\com.minimaxusage.widget\config.json`, inside the user's own profile
with the user's own ACL. That is deliberate: the same `sk-cp-…` key is already
sitting in plaintext in `~/.claude/settings.json` (§5), so encrypting it in the
widget's config would add a crypto dependency and a migration story without
adding any real protection. The anti-goal in §2 is about the key ending up in the
*repo* or in a world-readable file, and neither happens here.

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
| Click behaviour | clicking the card acknowledges a ringing alarm (§6) |
| Position memory | persisted via `tauri-plugin-window-state` |

**Acknowledgement is bound to `mousedown`, not `click`.** A modal window drag consumes the
`mouseup`, so a `click` event never fires on a drag region; the implementation therefore
acknowledges the alarm on `mousedown`. The accepted consequence (recorded at build time as
ruling R46): **grabbing the card to move it also silences a ringing alarm.** Every
alternative was considered and rejected — a frontend drag guard cannot work, because the
modal drag swallows the page's `mousemove`/`mouseup` too, and a Rust-side guard fires too
late or re-rings the chime. The practical impact is small, because acknowledging requires
touching the card, and by then the notification has already been delivered by the chime, the
toast and the pulsing alarm row.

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
- **Monitoring** (checkbox → `monitoring_enabled`, §6)
- **Watched session** — `e7bf25f2 — "MiniMax usage widget"`. Clicking it copies the
  session id to the clipboard so it can be pasted elsewhere. When no session is
  watched, this line is a disabled placeholder reading "Watched session: none".
- **Stop alarm** — enabled only while the alarm is ringing (§6)
- Open MiniMax console → `https://platform.minimax.io/console/usage` (the official
  "Plan usage" page, per MiniMax's [usage-rules doc](https://platform.minimax.io/docs/m-plan/usage-rules))
- Start with Windows (checkbox → `tauri-plugin-autostart`)
- Quit

---

## 7. Architecture

```
┌──────────────────────────────────────────────────────┐
│ Rust (src-tauri)                                     │
│                                                      │
│  poll loop (tokio interval, 5 min)   [gated by      │
│    └─ quota::fetch() ──reqwest──▶ api.minimax.io    │
│         │        (primary URL, then fallback)       │
│    key::resolve()                                    │
│    ├─ MINIMAX_WIDGET_KEY                             │
│    ├─ %APPDATA%/com.minimaxusage.widget/              │
│    └─ ~/.claude/settings.json                        │
│                                                      │
│  session watcher (tokio interval, 2 s)               │
│    └─ session::tail(path, offset)                    │
│         ~/.claude/projects/*/<id>.jsonl (append-only)│
│    └─ session::is_completion(line) ──true──▶ alarm   │
│                                                      │
│  alarm::fire()                                       │
│    ├─ synthesise WAV ─▶ %TEMP%\…chime.wav            │
│    ├─ PlaySoundW(SND_FILENAME|SND_ASYNC)  every 30 s │
│    └─ notify-rust toast (once, app_id = bundle id)   │
│                                                      │
│  emit("quota", Quota) ──────┐                        │
│  emit("watch", Watch) ──────┤                        │
│  emit("alarm", Alarm) ──────┤                        │
└─────────────────────────────┼────────────────────────┘
                              ▼
┌──────────────────────────────────────────────────────┐
│ Frontend (vanilla TS + Vite)                         │
│  render bars, percentages, countdowns                │
│  render watch row, alarm state                       │
│  tick countdowns locally each second                 │
│  format.ts: ms → "3h 50m" / "6d 12h"                │
└──────────────────────────────────────────────────────┘
```

**The pause switch gates the poll loop only.** The session watcher has its own
state — it is armed by having a session id configured, and disarmed by clearing
it. The two are independent on purpose: you may want to stop hitting the quota
API for a while and still want to be told when your agent finishes. The card
shows the two states separately (the header indicator for polling, the watch row
for the session) so neither is ever ambiguous.

Everything that can raise an alarm lives in Rust, so the alarm keeps working
while the card is hidden — which is the whole point of the feature.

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
│   │   ├── settings.rs       # widget's own config file
│   │   ├── session.rs        # transcript resolution + completion trigger
│   │   └── alarm.rs          # WAV synthesis, PlaySoundW, repeat timer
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

There is **no notification plugin** in that table, on purpose — see §6, "The
alarm". `tauri-plugin-notification` v2 cannot brand its toasts on Windows, so
the toast is raised through `notify-rust` directly.

The HTTP client is **plain `reqwest` added directly to `Cargo.toml`** — the
`tauri-plugin-http` plugin is not used, because it exposes no Rust-side API and the
frontend never makes network calls (all I/O happens in Rust, §4). `reqwest` needs
an explicit TLS feature: `native-tls` (Windows Schannel, no OpenSSL to vendor) plus
`json`.

The Windows chime uses the **`windows` crate directly**:

```toml
windows = { version = "0.62", features = ["Win32_Media_Audio"] }
```

`0.62` is not arbitrary — Tauri 2.13.0 already depends on `windows ^0.62`, so
this unifies with Tauri's own dependency instead of pulling a second copy of the
crate into the build. The call shape below was **compiled locally against
`windows 0.62.2` on this machine** to confirm the signatures and the flag
`BitOr`s:

```rust
use windows::core::PCWSTR;
use windows::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_FILENAME};

let path: Vec<u16> = wav_path.encode_utf16().chain(std::iter::once(0)).collect();
unsafe { PlaySoundW(PCWSTR(path.as_ptr()), None, SND_FILENAME | SND_ASYNC) };
```

(`hmod` is an `Option<HMODULE>`, hence `None`; the flags support `|`.)

`tauri-plugin-notification` v2's `NotificationBuilder` has no `timeout` or
`urgency` setters, and its `silent()` flag is documented as iOS-specific — so on
Windows the toast is simply built with a title and body, and the *sound* comes
from the `PlaySoundW` channel rather than from the toast.

The toast uses **`notify-rust` directly**, with the widget's AppUserModelID:

```rust
notify_rust::Notification::new()
    .app_id("com.minimaxusage.widget")   // matches bundle.identifier
    .summary("Claude session finished")
    .body(&excerpt)
    .show()?;                            // Result<windows::NotificationHandle>
```

`bundle.identifier` in `tauri.conf.json` is `com.minimaxusage.widget`, which is
also the app's config directory (`%APPDATA%\com.minimaxusage.widget`). The same
string is the AppUserModelID the NSIS installer's Start-menu shortcut registers,
which is what makes the toast display under the widget's name rather than under
"Windows PowerShell".

Tray itself is core Tauri (`tauri::tray::TrayIconBuilder`), not a plugin.

---

## 8. Error handling

| Situation | Behaviour |
|---|---|
| No key resolvable | Widget shows the **setup state** (§6): a masked key input and Save button. No crash, no silent 0%. |
| Poll fails (network / 401 / 5xx) | Keep last good values, dim the card, indicator → `STALE`, retry with exponential backoff (5 min → 10 min → 20 min, capped at 30 min). On a 401 specifically, surface "key rejected" — that needs user action, not a retry. |
| **429 (rate limited)** | Treated as a poll failure, but with its own message ("rate limited, backing off") and it counts toward the same backoff ladder. A 429 does **not** clear the last good values and does **not** turn the dot red — it is a temporary condition, and the backoff ladder already handles it. Because there is no published limit for this endpoint and no `x-ratelimit-*` headers to read, the widget cannot know when it is safe again; it just backs off to the 30-minute cap and stays there until a poll succeeds. |
| Malformed JSON / unexpected shape | Treated as a poll failure; the parser is strict about the fields it needs and lenient about extra fields. |
| `base_resp.status_code != 0` | Treated as an error with `status_msg` surfaced in the tooltip. |
| Primary endpoint 404s / stops parsing | The client falls back to the second URL shape automatically (§5). Both shapes are tried on every failure, so a silent change to one does not blind the widget. |
| Clock skew | Countdowns derive from server-provided ms offsets, so local clock drift only affects the display tick by the drift amount, not the quota numbers. |
| Session id not found | The watch row shows **"session not found"** and any previously watched session stays armed. A typo must not silently disarm a working watch. Only depth-2 main transcripts (`projects/*/<uuid>.jsonl`) are searched, and the id must parse as a UUID — a subagent stem (`agent-<hex>`) is not a session id and is rejected here rather than half-matched |
| Session file deleted or rotated | The watcher notices the shrink or the missing path and the watch row falls back to **"session ended"**. It does not keep polling a dead path. **If the alarm is ringing at that moment, the alarm keeps ringing** and the row stays in the `alarm` state until it is acknowledged (§6) |
| Transcript line is malformed JSON | Skipped. A malformed line never triggers an alarm and never crashes the watcher; a partial trailing line is buffered until the rest of it arrives. The buffer is capped at 8 MB (overflow → drop and resync at the next newline), and a trailing buffer that parses as complete JSON is flushed after 3 idle ticks (§6) |
| Transcript format changes | Unknown entry `type` values are ignored. The completion trigger matches one exact shape, so a format change degrades to **"no alarm"**, never to a false alarm |
| Chime temp file cannot be written | The alarm degrades to the toast alone and the reason is logged. The alarm still fires |
| Toast cannot be shown | The chime still plays. Windows drops toasts for unregistered AppUserModelIDs and for apps whose notifications are switched off — both are expected, and both are exactly why the chime is the primary channel. The failure is logged, never silent-in-a-bad-way: the card shows the alarm state either way |
| Alarm is ringing and the app quits | The repeat timer dies with the process. No orphaned audio |

---

## 9. Deferred (explicitly out of scope for v1)

- **Threshold notifications** — the API gives everything needed (percent + reset times),
  so "notify me when weekly drops below 20%" is a small follow-up.
  `notify-rust` is already a dependency for the alarm, so this needs only a
  percentage check and a toast. Not in v1.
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
- **Config round-trip**: save a key to a temp `config.json`, read it back. The same
  round-trip covers `monitoring_enabled` and the watched session id.
- **Completion trigger** (`session::is_completion`, fed raw JSON lines): a line
  with `stop_reason: "end_turn"` **and** a `text` block → true. The same line with
  `isSidechain: true` → false. `stop_reason: "tool_use"` → false.
  `stop_reason: "stop_sequence"` → false. `stop_reason: "max_tokens"` → false.
  `stop_reason: null` → false. An `end_turn` with only a `thinking` block → false.
  An `end_turn` whose model is `"<synthetic>"` → false. A non-assistant entry →
  false. A `content` that is not an array → false.
- **Transcript tailing**: given a temp file, appending a completing line is
  detected exactly once; appending it again in a new file is a new detection;
  a file that shrinks resets the offset to 0 and **re-scans without firing**;
  a partial trailing line produces no detection until the remainder arrives; a
  trailing buffer that parses as complete JSON is flushed after 3 idle ticks; a
  buffer over 8 MB is dropped and the reader resyncs at the next newline; and
  the offset advances by the **bytes actually read**.
- **Session resolution**: with two temp project directories containing the same
  session id, the more recently modified one wins; a session id that matches
  nothing is an error, not a panic; a subagent stem (`agent-<hex>`) and a
  non-UUID stem are both rejected; and "use latest" picks the newest **main**
  transcript even when a newer subagent file exists alongside it.
- **Alarm state machine**: a second completion while the alarm is ringing does
  not restart the repeat timer and does not re-show the toast, but does
  increment the turn count; acknowledging clears both the alarm and the count;
  a delete of the transcript while the alarm is ringing does not silence it.
- **WAV synthesis** (`alarm::synthesise_chime`): the output starts with a `RIFF`
  header, its declared data length matches the actual sample count, and the
  samples are not all zero (i.e. it is audible).

**Frontend unit tests** (`node --test src/*.test.ts`, no new dependency):
- **`format.ts`**: `13807397` ms → `"3h 50m"`, `563450922` ms → `"6d 12h"`,
  `0` → `"0h 0m"`, negative → clamped to `"0h 0m"`, `> 7d` → `"7d 0h"`.

**Manual verification**:
- Run the built app, confirm the numbers match `https://platform.minimax.io/console/usage`
  side by side.
- Drag the widget; restart the app; confirm the position is remembered.
- Restart Windows; confirm the widget auto-launches at logon (Run key) and that the
  tray checkbox reflects reality.
- Block the network; confirm the card dims, the indicator reads `STALE`, the last
  values stay visible, and the backoff ladder engages.
- Press ⏸; confirm no further requests reach the network (check the tray's
  "Refresh now" still works once), the indicator reads `PAUSED`, the card dims,
  and the state survives an app restart. After a manual refresh while paused,
  the numbers update but the indicator **stays** `PAUSED`.
- Paste the current session's id into the watch row, press **Watch**, and confirm
  the row shows the session's `ai-title` — so the user can tell it is the right one.
- Click **"Use latest"** while a subagent transcript is the newest file on disk;
  confirm it fills a real session id, not `agent-<hex>`.
- Send a prompt that finishes a turn; confirm the chime plays, the card shows the
  pulsing alarm state, and the chime repeats every 30 s until acknowledged. Click
  the card — the alarm stops. (In `tauri dev` the toast is expected to be
  absent; see §6.)
- Finish a second turn while the first alarm is still ringing; confirm the count
  goes to 2, the chime does not restart its 30-second cycle, and no second toast
  appears.
- **After installing**, repeat the same test and confirm the toast now appears,
  branded as the widget and not as "Windows PowerShell".
- Confirm the alarm does **not** fire for a turn that ends in a tool call, and
  does **not** fire when a subagent finishes.
- **The idle gate.** Start a background agent, then finish a turn: confirm the
  alarm does **not** ring while the agent is outstanding — the card stays quiet
  even though the turn ended. When the agent finishes and the session goes
  idle, confirm the alarm rings once, and that the card reports the session's
  final answer rather than the earlier "I will wait for…" message. Repeat with
  a background *shell command* instead of an agent: confirm the alarm rings as
  soon as the turn ends, because background commands do not hold it.
- Hide the widget (tray), then trigger a completion; confirm the chime still
  plays while the card is hidden, and that showing the card from the tray
  acknowledges the alarm.
- Restart the app with a watch already configured; confirm it re-arms silently
  and does **not** fire for turns that finished while the app was closed.

---

## 11. Build & packaging

- `npm run tauri dev` for development.
- `npm run tauri build` → NSIS installer at
  `src-tauri/target/release/bundle/nsis/*.exe`.
- `bundle.identifier` is `com.minimaxusage.widget`. It determines the config
  directory (`%APPDATA%\com.minimaxusage.widget`), the AppUserModelID, and the
  Start-menu shortcut the NSIS installer creates — which is what registers the
  AUMID that lets the toast display (§6).
- The installer does **not** write the autostart registry entry. `tauri-plugin-autostart`
  owns it at runtime, and the app enables it on first run (§6).
- **No audio asset is packaged.** The chime is synthesised in Rust at runtime
  (§6), so the installer carries no `.wav` and the build has nothing to download.

---

## 12. What is left for the builder

1. Scaffold the Tauri v2 project (vanilla TS template, npm) into the working dir.
   Set `bundle.identifier` to `com.minimaxusage.widget` and the window config
   from §6 (frameless, transparent, always-on-top, skipTaskbar, 300 × 224).
2. Implement `key.rs`, `quota.rs`, `settings.rs`, and `main.rs` (setup, tray,
   plugins, the `get_quota` command, the `save_key` command).
3. Implement `session.rs`: resolve a session id to a **main** transcript path
   (depth-2 `projects/*/<uuid>.jsonl` only — reject subagent stems), read the
   session's `ai-title` (last one in the first 1 MB, kept live), tail the file
   by byte offset (advance by bytes actually read; re-scan a shrunken file with
   alarms suppressed; flush a parseable trailing buffer after 3 idle ticks; cap
   the buffer at 8 MB), and implement `is_completion` **exactly** as specified in
   §6 — including the `text`-block clause, which is the difference between one
   alarm per turn and two.
4. Implement `alarm.rs`: synthesise the chime WAV, write it to `%TEMP%`, play it
   with `PlaySoundW` (the call shape in §7), repeat every 30 s until
   acknowledged, and raise the `notify-rust` toast once per alarm episode with
   the widget's AppUserModelID.
5. Wire the manual start/stop switch (§6): one persisted `monitoring_enabled`
   boolean, a header button and a tray checkbox bound to it, and a poll loop
   that honours it. "Refresh now" polls once without re-enabling the loop.
6. Implement the frontend (`main.ts`, `style.css`, `format.ts`), including the
   setup state, the watch row (with its five states), the alarm state, and the
   single status indicator.
7. Write the tests from §10 (Rust `cargo test` + `node --test`).
8. Build, run, verify numbers against the console.
9. Package the NSIS installer, **install it**, and re-verify the toast.

### Open items for the user

- The vanilla-TypeScript frontend (§4) is a judgement call; say the word and it
  becomes Vue.
- `monitoring_enabled` is a **single** switch that is both the runtime state and
  the launch state, so pausing survives a restart. The alternative — a separate
  "start on launch" setting plus a transient pause — is a one-line change if
  that is what you would rather have.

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
- Tauri notification plugin docs — "Only works for installed apps. Shows powershell
  name & icon in development."
- `tauri-plugin-notification` 2.8.1 source — no `app_id` setter; delegates to `notify-rust` on Windows
- `notify-rust` 4.19.0 source — `app_id()` is public API; the Windows backend falls back
  to `Toast::POWERSHELL_APP_ID` when no app id is given; Windows dep is `tauri-winrt-notification 0.8`,
  which depends on `windows ^0.62` (unifies with Tauri's own `windows` dep)
- `windows` 0.62.2 — `PlaySoundW(PCWSTR, Option<HMODULE>, SND_FLAGS)` with
  `SND_FILENAME | SND_ASYNC | SND_LOOP` and `SND_PURGE`; compiled locally against the
  exact call shape in §7
- Windows toast AppUserModelID registration — a toast only displays for an AUMID that a
  Start-menu shortcut registers, which the NSIS installer creates
- Node.js v24 — native TypeScript type-stripping + built-in `node --test` runner
  (verified locally: `tests 1 / pass 1`, no extra dependency)
