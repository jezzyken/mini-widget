# Task 12 — The card: quota rows, bars, countdowns and the status indicator

**Status:** DONE_WITH_CONCERNS
**Commit:** `040d02d feat: render the quota card with bars, countdowns and indicator`
**Branch:** `feature/minimax-widget` (worktree `C:\Users\jezre\Documents\proj\mini-widget\.worktrees\minimax-widget`)

---

## 1. What I implemented

Task 12 replaces the Tauri scaffold's demo frontend with the real widget card. Exactly
three files changed: `index.html`, `src/main.ts`, `src/style.css`.

### `index.html` (32 lines, rewritten)

| Lines | Content |
|---|---|
| `index.html:8` | `<script type="module" src="/src/main.ts">` — modules are deferred by default, so no `defer` attribute is needed. |
| `index.html:12` | `<div id="card" class="card" data-tauri-drag-region="deep">` — the `deep` region covers the card and its subtree; the `<button>`/`<input>` descendants still block the drag because Tauri's drag script refuses to start a drag from a clickable element. |
| `index.html:13-20` | `.card-header`: `span.card-title` ("MiniMax Token Plan"), `span.indicator#indicator` containing `i.dot` + `span.indicator-label#indicator-label`, and `button#monitor-toggle[type=button]` (⏸). |
| `index.html:22` | `div#rows` — the quota-row container, filled by the renderer. |
| `index.html:24` | `div#watch-row.watch-row` — **deliberately empty**; Task 13 owns the watch-row state machine and two renderers writing the same container would fight. |
| `index.html:26-29` | `form#setup.setup` with `input#key-input[type=password]` (placeholder `sk-cp-...`, `autocomplete="off"`) and `button#save-key[type=submit]`. |

### `src/main.ts` (217 lines, rewritten)

| Lines | Content |
|---|---|
| `src/main.ts:1-3` | Imports: `invoke` from `@tauri-apps/api/core`, `listen` from `@tauri-apps/api/event`, `formatDuration` from `./format`. |
| `src/main.ts:5-41` | The six TypeScript mirrors of the Rust view types, exactly as pinned: `Indicator`, `WatchState`, `RowView`, `WatchView`, `AlarmView`, `WidgetState`. JSON field names stay **snake_case** (`remaining_percent`, `resets_in_ms`, `short_id`, `has_key`) — never camelCased. |
| `src/main.ts:43-48` | `INDICATOR_LABELS: Record<Indicator, string>` → `live: "LIVE"`, `paused: "PAUSED"`, `stale: "STALE"`, `no_data: "NO DATA"`. |
| `src/main.ts:50-51` | `let current: WidgetState | null = null;` and `let receivedAt = Date.now();` — the state and the instant it arrived, which is what makes the local countdown tick possible. |
| `src/main.ts:53-59` | DOM references for `#card`, `#indicator`, `#indicator-label`, `#monitor-toggle`, `#rows`, `#setup`, `#key-input`. |
| `src/main.ts:62-64` | `countdownEls` / `percentEls` / `rowEls` maps, keyed `"interval"` / `"weekly"`, so the 1 s tick can update text nodes without rebuilding the DOM. |
| `src/main.ts:67-69` | `effectivePercent(row)` → `row.exhausted ? 0 : row.remaining_percent`. **The bars show REMAINING, never consumed.** 100 % means an untouched window. |
| `src/main.ts:71-75` | `barClass(percent)` → `"green"` at ≥ 50, `"amber"` at 20–49, `"red"` below 20. |
| `src/main.ts:77-79` | `remainingMs(row)` → `row.resets_in_ms - (Date.now() - receivedAt)` — recomputed from the stored anchor on every call, never from a stale captured value. |
| `src/main.ts:81-122` | `renderRow(key, row)`: builds `div.row` > `div.row-main` (`span.row-label`, `div.bar` > `i` with `fill.style.width = \`${percent}%\``, `span.row-percent`) + `div.row-countdown`. The percentage is blanked and the row gets the `resetting` class when `remaining <= 0`; the countdown reads `resetting…` in that case, otherwise `resets in ${formatDuration(remaining)}`. |
| `src/main.ts:124-132` | `renderRows(state)` rebuilds `#rows` via `replaceChildren()` and clears the three maps. |
| `src/main.ts:134-146` | `render(state)`: `card.classList.toggle("dim", state.indicator !== "live")`; `indicatorEl.className = \`indicator ${state.indicator}\``; the indicator label; the monitor button's glyph (⏸ when monitoring, ▶ otherwise) and title; and `setupEl.style.display = state.has_key ? "none" : "flex"`. |
| `src/main.ts:149-171` | `tick()` — runs every second, recomputes `remainingMs` for both rows from `current` + `receivedAt` and updates **only** the countdown text (plus the `resetting` class and the blanked percentage once a window has rolled over). The bars and percentages are deliberately *not* re-interpolated: they are a step function of the last server percentage. |
| `src/main.ts:173-178` | `applyState(state)` — guards on a non-object/missing `indicator`, stores `current`, sets `receivedAt = Date.now()`, then renders. |
| `src/main.ts:180-185` | Monitor toggle → `invoke("set_monitoring", { enabled: !(current?.monitoring ?? false) })` → `applyState`. |
| `src/main.ts:187-196` | Setup form `submit` (with `preventDefault`) → `invoke("save_key", { key: keyInput.value })` → `applyState`. `save_key` is the one command that fails with a message (a rejected key), so its error is logged rather than swallowed; the other two commands always succeed. |
| `src/main.ts:198-207` | **Acknowledgement bound to `mousedown`**, exactly as the brief's code block shows: Tauri's drag script calls `stopImmediatePropagation()` on the document's `mousedown` listener and then starts a modal drag, so `mouseup` never reaches the page and no `click` is ever generated on a drag region. A `mousedown` listener on `#card` runs *before* the document's bubble-phase listener, so it always fires. |
| `src/main.ts:209-211` | `listen<WidgetState>("widget-state", …)` → `applyState(event.payload)`. |
| `src/main.ts:213-215` | Initial `invoke<WidgetState>("get_state")` → `applyState`. |
| `src/main.ts:217` | `setInterval(tick, 1000)`. |

### `src/style.css` (253 lines, rewritten)

| Lines | Content |
|---|---|
| `src/style.css:1-13` | `html`/`body` → `background: transparent; margin: 0; overflow: hidden;` (required for the transparent Tauri window); `body` is 300 × 224 with a system font stack. |
| `src/style.css:15-30` | `#card` → `width: 300px; height: 224px; box-sizing: border-box; padding: 10px 12px; border-radius: 12px; background: rgba(18,18,20,0.82); backdrop-filter: blur(18px); border: 1px solid rgba(255,255,255,0.08); color: #e8e8ea; display: flex; flex-direction: column; gap: 6px; overflow: hidden;` — matches `src-tauri/tauri.conf.json`'s 300 × 224 window exactly. |
| `src/style.css:32-34` | `.card.dim { opacity: 0.55; }` — the card dims whenever the indicator is not `live`. |
| `src/style.css:38-85` | Header rules: `.card-header`, `.card-title`, `.indicator` + `.dot`, and the four dot colours — `.live` `#3fb950` (green), `.paused` / `.stale` `#d29922` (amber), `.no_data` `#f85149` (red). |
| `src/style.css:87-104` | `#monitor-toggle` (22 × 22, dark, `cursor: pointer`) plus a hover state. |
| `src/style.css:107-180` | Row rules: `#rows`, `.row`, `.row-main`, `.row-label`, `.row-percent` (tabular numerals), `.bar` (6 px track, `overflow: hidden`), `.bar > i` (the fill), `.bar.green > i` `#3fb950` / `.bar.amber > i` `#d29922` / `.bar.red > i` `#f85149`, `.row.resetting { opacity: 0.6; }`, `.row-countdown`. |
| `src/style.css:184-203` | `.watch-row` (the empty container Task 13 fills) and `.watch-row.alarming` with the `@keyframes alarm-pulse` animation. |
| `src/style.css:207-252` | `.setup { display: none; }` — hidden by default; the renderer flips it to `flex` only when `state.has_key` is false. Plus `#key-input` and `#save-key` styling. |

---

## 2. Verification

`npm run build` was deliberately **not** run (a concurrent Rust agent is compiling, and Tauri
embeds `dist/` at compile time). The two safe equivalents were run from the worktree root:

```
$ npx tsc
TSC_EXIT=0            # no output, exit 0 — tsconfig has "noEmit": true, so nothing was emitted

$ npx vite build --outDir .vite-verify --emptyOutDir
vite v8.4.1 building client environment for production...
transforming...
✓ 9 modules transformed.
rendering chunks...
computing gzip size...
.vite-verify/index.html                 1.10 kB │ gzip: 0.53 kB
.vite-verify/assets/index-C5gZQq21.css  2.76 kB │ gzip: 0.99 kB
.vite-verify/assets/index-CKM29C2d.js   4.44 kB │ gzip: 1.96 kB
✓ built in 104ms
VITE_EXIT=0

$ rm -rf .vite-verify
$ git status --short
                   # clean — the scratch directory is gone and nothing else is dirty
```

Both commands succeeded with no errors. `src/format.ts` and `src/format.test.ts` were **not**
touched (`git diff 7052b28 HEAD -- src/format.ts src/format.test.ts` is empty).

---

## 3. Files changed

- `index.html` — 47 lines changed
- `src/main.ts` — 225 lines changed
- `src/style.css` — 288 lines changed

Total: 3 files, 440 insertions(+), 120 deletions(-). No Rust file, no `src/format.ts`,
no config file was modified.

---

## 4. Self-review findings

- **Countdown recomputes from the anchor, not from a stale value.** `remainingMs()` is
  `row.resets_in_ms - (Date.now() - receivedAt)` (`src/main.ts:77-79`) and is called fresh
  from both `renderRow` and the 1 s `tick` (`src/main.ts:83`, `src/main.ts:160`). There is no
  captured remaining value anywhere. ✔
- **Bars show REMAINING, never consumed.** `effectivePercent()` (`src/main.ts:67-69`) returns
  `remaining_percent`, and the fill width is that value (`src/main.ts:98`). A full bar means
  an untouched window. Not inverted. ✔
- **Bar colours follow the pinned thresholds.** `barClass()` (`src/main.ts:71-75`): green
  ≥ 50, amber 20–49, red < 20; an exhausted row renders 0 % in red. ✔
- **`#setup` hides when there is a key.** `display: none` in CSS (`src/style.css:207-208`) and
  `setupEl.style.display = state.has_key ? "none" : "flex"` in the renderer
  (`src/main.ts:143`). With a key the form is not visible. ✔
- **Acknowledgement is on `mousedown`, not `click`** (`src/main.ts:203`), with the reason
  written out in the comment above it. ✔
- **`#card` is `data-tauri-drag-region="deep"`** (`index.html:12`); the button and input
  descendants still block the drag. ✔
- **Card is 300 × 224** in CSS (`src/style.css:16-17`) and matches `tauri.conf.json`. ✔
- **Watch row is empty.** Nothing in `src/main.ts` writes to `#watch-row`; the container and
  the `.alarming` animation exist for Task 13. ✔
- **`src/format.ts` untouched.** ✔
- **Commit hygiene.** `git log -1 --format=%B` shows the subject line and an **empty body** —
  no `Co-Authored-By`, no Claude/AI attribution. Only the three intended paths were staged
  (`git add index.html src/main.ts src/style.css`, never `-A`); the concurrent Rust agent's
  work was not touched by this commit.
- **Backend cross-check (read-only).** The concurrent Rust backend exists and is compatible
  with this frontend: `src-tauri/src/state.rs:17` (`#[serde(rename_all = "snake_case")]` on
  `Indicator`), `src-tauri/src/state.rs:30-40` (`RowView { label, remaining_percent, exhausted,
  resets_in_ms }`), `src-tauri/src/state.rs:58-69` (`row_from_window` → `None` for status 0/3,
  `exhausted` = status 2), `src-tauri/src/state.rs:73-90` (`compute_indicator` precedence),
  `src-tauri/src/lib.rs:268/283/306/384` (`get_state`, `save_key`, `set_monitoring`,
  `ack_alarm`), `src-tauri/src/lib.rs:28-41` (`emit_view` / `publish`, so every command
  re-emits `"widget-state"`). No Rust change was needed.

### Minor observations (no change made)

- `mousedown` on the ⏸/▶ button also bubbles to `#card` and therefore acknowledges the alarm.
  This is **intended**: the spec §6 says "clicking anywhere on the card (including the ⏸/▶
  header button) acknowledges a ringing alarm".
- The API key is left in `#key-input.value` after a successful save. The form is hidden once
  `has_key` is true, so it is not visible; clearing it is not specified by the brief, so I
  did not add it.

---

## 5. Concerns

### C1 (cross-task contract mismatch, needs a decision): the countdown jumps forward on
### non-poll emissions

**This is the one substantive issue, and it is not a code defect in this task's files** —
it is a mismatch between what the pinned frontend formula assumes and what the Rust backend
actually sends.

- The pinned frontend formula (brief `task-12-brief.md:39`, plan
  `docs/superpowers/plans/2026-12-02-minimax-usage-widget.md:1128`) is
  `resets_in_ms - (Date.now() - receivedAt)`, with `receivedAt` reset on **every**
  `"widget-state"` event. That formula is only correct if `resets_in_ms` is "remaining as of
  *this* emission".
- The Rust side stores `resets_in_ms` = the API's `remains_time`
  (`src-tauri/src/quota.rs:121`, `:127`) — a duration captured **at poll time** — and
  `row_from_window` passes it through verbatim (`src-tauri/src/state.rs:67`). Its own doc
  comment reads "Milliseconds until the window resets", i.e. emit-time-relative, but the
  implementation is poll-time-relative. `QuotaWindow` even carries the absolute
  `end_time_ms` (`src-tauri/src/quota.rs:35`) that would make the value exact, but it is
  not exposed in `RowView`.
- The backend re-emits the *same* stored quota snapshot (and therefore the same stale
  `resets_in_ms`) on events that are not polls: the poll-failure branch
  (`src-tauri/src/lib.rs:151`), the watch-state-change branch (`src-tauri/src/lib.rs:243`),
  and every command that ends in `publish()` (`ack_alarm` at `src-tauri/src/lib.rs:384-391`,
  `set_monitoring`, `save_key`). Each of those re-anchors `receivedAt` in the frontend, so
  the countdown re-starts from the full stale `resets_in_ms` and **displays too much time by
  (now − last successful poll)** — up to ~300 s in the normal case (POLL_INTERVAL 300 s) and
  up to ~1800 s during a backoff streak (`BACKOFF_LADDER [300, 600, 1200, 1800]`,
  `src-tauri/src/state.rs:54`).
- The bars and percentages are unaffected (they are a step function of the last server
  percentage, per spec §5), and the steady state between polls is accurate, because the
  successful-poll emission re-anchors at ≈ poll time.

**Recommended fix (Rust side — the value's contract is the Rust side's to define).** Make
`resets_in_ms` emit-relative, e.g. in `build_view`/`row_from_window` compute
`window.end_time_ms - now_epoch_ms` (epoch ms — `Instant` is monotonic and cannot be
subtracted from the epoch `end_time_ms`), or expose `end_time_ms` in `RowView` and let the
frontend compute `end_time_ms - Date.now()`. The latter changes the pinned `RowView`
interface and would ripple into Tasks 13–15, so the Rust-side recomputation is the
smaller change.

**Frontend-only alternative (deliberately NOT implemented).** Keep the per-row anchor and
only re-anchor a row when its `resets_in_ms` actually changes (which happens only when a
new poll lands). That would fix the symptom without touching Rust — but it deviates from
the formula the brief and the plan pin explicitly, and it grows `src/main.ts` past the scope
this task was given ("if it starts growing beyond that, that is a signal to report as
DONE_WITH_CONCERNS rather than to restructure"). Flagging it here so the controller can
pick the fix; my default is to leave the frontend exactly as pinned.

### C2 (informational, no action needed)

`src-tauri/src/lib.rs` has `watch_session` / `unwatch_session` commands that this task's
pinned interface does not mention. The frontend does not use them — Task 13 owns the watch
row — so this is harmless.

---

## 6. Report of what was NOT done (per the task's constraints)

- No Rust file was modified (the backend was written by a concurrent task).
- `src/format.ts` and `src/format.test.ts` were not modified.
- `tsconfig.json`, `package.json`, `vite.config.ts` were not modified.
- `npm run build`, `npm run tauri dev` and `cargo` were never run.
- The original repository root at `C:\Users\jezre\Documents\proj\mini-widget` was never
  entered; all work happened in the worktree.
- No subagent was dispatched.
