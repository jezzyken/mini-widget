# Final review — shared context

Read this file first, then your assigned diff slice. This file is deliberately a CONDENSATION:
the full spec (`docs/superpowers/specs/2026-12-02-minimax-usage-widget-design.md`, 64 KB) and the
full ledger (`.superpowers/sdd/2026-12-02-minimax-usage-widget/progress.md`, 185 KB) exist on
disk. You are NOT required to read either — everything you need to judge is below. If you do want
the spec for a specific point, read only that section.

## 1. What was built

A Windows desktop widget ("MiniMax Usage Widget") that floats frameless, transparent and
always-on-top, and shows the current MiniMax **Token Plan** usage:

- a 5-hour rolling window and a weekly window, each with a bar showing the percentage **still
  remaining** (never the percentage consumed) and a live countdown to the window's reset;
- a manual start/stop switch for the usage monitor, persisted across restarts;
- a Claude **session watcher**: paste a session id; the widget tails that session's transcript
  and fires an ALARM — a synthesised WAV chime plus a Windows toast, repeating the chime every
  30 s until acknowledged — every time the watched session completes a turn;
- a system-tray icon and menu: toggle the card, refresh now, a monitoring checkbox, a
  watched-session item, stop alarm, open the MiniMax console, an autostart checkbox, quit;
- login-time autostart, window position memory, a dark-glass 300×224 card.

## 2. Global constraints (binding — from the plan)

- Target Windows 11 only. Rust edition 2024, MSVC toolchain. `cargo` lives at
  `C:\Users\jezre\.cargo\bin\cargo.exe`; the MSVC linker resolves through the registry, so **do
  not** call `vcvars64.bat`.
- Tauri `2.13.0`. The `tray-icon` feature is **not** a default feature —
  `tauri = { version = "2", features = ["tray-icon"] }` is mandatory or the tray API will not exist.
- `bundle.identifier` = `com.minimaxusage.widget`. That string is also the config directory
  (`%APPDATA%\com.minimaxusage.widget`) and the AppUserModelID used for toasts.
- Quota endpoint, called **directly** against `api.minimax.io` — never through the
  `127.0.0.1:18787` local proxy. Primary `https://api.minimax.io/v1/token_plan/remains`, fallback
  `https://api.minimax.io/v1/api/openplatform/coding_plan/remains`.
- Only `current_interval_remaining_percent` / `current_weekly_remaining_percent` are rendered.
  Every `*_count` / `*_total_count` field is ignored.
- Percentages are integers and are rendered exactly as received; the bar is a step function of the
  last received integer, never interpolated. The countdown is the only continuously-moving value.
- Poll cadence 300 s, anchored at launch. Backoff ladder after consecutive failures:
  5 min → 10 min → 20 min → 30 min (capped). Staleness threshold = 2 × 300 s = 600 s.
- Watcher tick 2 s. Alarm chime repeat 30 s. The toast is shown once per alarm episode, never
  repeated.
- The completion trigger requires **all** of: `type == "assistant"`, `isSidechain != true`,
  `message.stop_reason == "end_turn"`, `message.model != "<synthetic>"`, and `message.content` is
  an array containing a block with `"type": "text"`.
- Only main transcripts count: `~/.claude/projects/*/<uuid>.jsonl`, exactly two levels deep. A
  stem that is not a UUID is rejected.
- Window: 300 × 224, `decorations: false`, `transparent: true`, `alwaysOnTop: true`,
  `skipTaskbar: true`, `resizable: false`, `shadow: false`.
- Card look: `rgba(18,18,20,0.82)` background, `backdrop-filter: blur(18px)`,
  `1px solid rgba(255,255,255,0.08)` border, `12px` radius, system font stack, no web fonts. Bar
  colour: green ≥ 50 % remaining, amber 20–49 %, red < 20 %; an exhausted row is a 0 % red bar.
- No new npm dependencies. Frontend tests run with `node --test` (Node 24 strips TypeScript types
  natively).
- The API key is read from `MINIMAX_WIDGET_KEY`, then
  `%APPDATA%\com.minimaxusage.widget\config.json`, then `~/.claude/settings.json` →
  `env.ANTHROPIC_AUTH_TOKEN`. It is stored plaintext in the user's own profile.
- Commit messages are conventional, with **no** `Co-Authored-By` trailer and **no** Claude/AI
  attribution.

## 3. The seam contract — the Rust ↔ TypeScript boundary

Every field below is part of a wire format. A field the Rust side emits but the TypeScript never
reads is dead data; a field the TypeScript reads but the Rust side never emits is `undefined` at
runtime. Check both directions.

**Rust (`src-tauri/src/state.rs`) — what is serialised:**

```
Indicator   #[derive(Serialize)] #[serde(rename_all = "snake_case")]
            Live | Paused | Stale | NoData   ->  "live"|"paused"|"stale"|"no_data"
RowView     { label: String, remaining_percent: u8, exhausted: bool, resets_in_ms: i64 }
WatchState  #[serde(rename_all = "snake_case")]
            NotWatched | Watching | Alarm | Ended | NotFound
            -> "not_watched"|"watching"|"alarm"|"ended"|"not_found"
WatchView   { state: WatchState, short_id: Option<String>, title: Option<String>, turns: u32 }
AlarmView   { turns: u32, title: Option<String>, excerpt: String }
WidgetState { indicator: Indicator, interval: Option<RowView>, weekly: Option<RowView>,
              watch: WatchView, alarm: Option<AlarmView>, has_key: bool, monitoring: bool }
```

**TypeScript (`src/main.ts`) — what it expects:**

```
type Indicator = "live" | "paused" | "stale" | "no_data";
type WatchState = "not_watched" | "watching" | "alarm" | "ended" | "not_found";
interface RowView    { label: string; remaining_percent: number; exhausted: boolean; resets_in_ms: number; }
interface WatchView  { state: WatchState; short_id: string | null; title: string | null; turns: number; }
interface AlarmView  { turns: number; title: string | null; excerpt: string; }
interface WidgetState{ indicator: Indicator; interval: RowView | null; weekly: RowView | null;
                       watch: WatchView; alarm: AlarmView | null; has_key: boolean; monitoring: boolean; }
```

**Commands** (Tauri lower-cases and camel-cases Rust parameter names into the JS argument keys):

| Rust command | JS argument key | Returns |
|---|---|---|
| `get_state(app)` | — | `WidgetState` |
| `save_key(app, key: String)` | `{ key }` | `Result<WidgetState, String>` |
| `set_monitoring(app, enabled: bool)` | `{ enabled }` | `Result<WidgetState, String>` |
| `watch_session(app, session_id: String)` | `{ sessionId }` | `Result<WidgetState, String>` |
| `unwatch_session(app)` | — | `Result<WidgetState, String>` |
| `ack_alarm(app)` | — | `Result<WidgetState, String>` |
| `latest_session_id(app)` | — | `Option<String>` |
| `refresh_now(app)` | — | `Result<WidgetState, String>` |

**Event:** the single event name is `"widget-state"`, carrying a `WidgetState`. Every command emits
it AND returns the view. The background loops emit it too.

**The countdown:** the Rust side publishes `resets_in_ms` — milliseconds remaining until the
window resets, measured at the moment of the emission. `state.rs::age_row` subtracts the time
elapsed since the last successful poll. The TypeScript computes
`remainingMs = row.resets_in_ms - (Date.now() - receivedAt)` and re-anchors `receivedAt` on every
state application.

**The alarm trigger** (Rust, `session.rs`): a completed turn is a transcript line where
`type == "assistant"`, the entry's top-level `isSidechain` is not `true`,
`message.stop_reason == "end_turn"`, `message.model != "<synthetic>"`, and `message.content` is
an array holding a block whose `"type"` is `"text"`. A `tool_use` stop reason, a `stop_sequence`
(synthetic) stop, a `max_tokens` stop, a null stop reason, and a sidechain entry are all NOT
completions.

## 4. Settled rulings — do NOT re-litigate these

These are the controller's recorded decisions. They are settled; report only if you find that the
IMPLEMENTATION contradicts one of them, not that you would have ruled differently.

- **R1/R13 — paths.** Every plan path means the worktree root
  `C:\Users\jezre\Documents\proj\mini-widget\.worktrees\minimax-widget`.
- **R4 — the tray's live handles live in their own managed state** (`Mutex<Option<TrayUi>>` via
  `app.manage`), NOT inside `AppState`. `AppState` keeps exactly its six fields (`key`, `settings`,
  `quota`, `monitor`, `watch`, `alarm`).
- **R5 — the tray's `watched` item is informational.** It does NOT copy to the clipboard (that
  would need `tauri-plugin-clipboard-manager`, deliberately not a dependency); clicking it focuses
  the widget.
- **R6/R32 — the chime is exactly 15 876 samples**: each note is 114 ms of tone followed by 6 ms
  of silence, three notes, 44 100 Hz 16-bit mono. The silence comes OUT of each note's 120 ms,
  never on top of it.
- **R7 — `WatchState::NotFound` means "a persisted watch could not be restored at startup".** A
  user-initiated `watch_session` that fails returns `Err(message)` and leaves the watch runtime
  completely untouched, so an already-watching session stays armed.
- **R8 — window focus and tray-show both acknowledge the alarm.**
- **R9 — `refresh_now` never re-enables monitoring**; the indicator stays `paused`.
- **R12 — the settings' hand-written `Default` wins** over any derived `Default`: monitoring
  defaults to ON, and `#[serde(default)]` on that bool must also produce `true`.
- **R15 — every command emits `"widget-state"` itself AND returns the view.**
- **R17 — the config regression test parses `tauri.conf.json` directly** with `serde_json` +
  `env!("CARGO_MANIFEST_DIR")`; it must NOT use `tauri::generate_context!()` (that needs the
  gitignored `dist/` at compile time).
- **R20 — every module declaration is `pub mod X;`**, not `mod X;`.
- **R23 — `Quota.interval` and `Quota.weekly` are plain `QuotaWindow` values**, not `Option`s.
  Each row hides itself through `is_applicable()` when its own status is 3 (not applicable) or 0.
- **R25 — a blank excerpt is acceptable**; the toast's preview line is optional.
- **R27 — `read_title` takes the LAST `ai-title` within the first 1 MiB**, and the watch loop
  refreshes the title live from any `ai-title` line the tailer encounters.
- **R28 — `WatchView.turns` and `AlarmView.turns` both come from the alarm episode's counter.**
- **R33 — a reviewer must never run cargo while an implementer holds the build lock.**
- **R38 — the tailer's `reset` flag is PER-POLL and NON-STICKY.** The watch loop ignores that
  poll's `lines` whenever `reset` is true, and never latches `reset`. The arming poll returns
  `reset: true` with an EMPTY `lines` list; the next poll returns a genuinely new line with
  `reset: false`, which MUST be processed.
- **R40 — `AppState::new` seeds the `PollController` from `settings.monitoring_enabled`**, so a
  persisted "monitoring off" survives a restart.
- **R41/R42 — the watch runtime stays inside its mutex and is mutated in place**; the loop holds
  the watch lock across `tailer.poll()` and copies the completions out, so the alarm is fired
  after the watch lock is released.
- **R43 — the alarm fires only after re-checking, under the alarm lock, that the watch is still
  armed and still points at the same session id the completions were collected for.**
- **R44 — `refresh_now`'s error path publishes the view BEFORE returning `Err`.**
- **R45 — `state.rs::build_view` subtracts the elapsed time since the last successful poll from
  each row's `resets_in_ms`**, using the local monotonic clock, so the countdown never jumps
  forward when the state is re-published. `last_ok` is copied out of the monitor lock before the
  quota lock is taken. This is applied in `build_view` — NOT only on the poll path.
- **R46 — the alarm acknowledgement is bound to `mousedown` on the card, not `click`.** A modal
  Windows window drag consumes the `mouseup`, so `click` never fires on a drag region. The
  accepted consequence: grabbing the card to MOVE it also silences a ringing alarm. The
  alternatives (a frontend drag guard, a Rust `WindowEvent::Moved` flag, de-duplicating
  `ack_alarm`) are all more fragile than the defect. This is a recorded, accepted trade-off.

## 5. Known deferred findings — already queued for the fix wave

Do NOT report these as new findings. Confirm the list is complete, and say which of them
actually matter to a user.

- **Task 12:** the `effectivePercent()` / `barClass()` helpers are untested (they are not
  exported from `main.ts`, so they cannot be tested as they stand — they should move to a
  side-effect-free module with their own `node --test` file); the API key stays in the DOM after
  a successful save (a Task 13 change already clears it); the bar keeps its pre-rollover fill
  next to "resetting…"; a failed `save_key` gives no VISIBLE feedback; the DOM references are
  cast rather than null-checked; the row label is a fixed 44 px and renders uppercase; the three
  unreferenced `src/assets/*.svg` files remain.
- **Task 11:** the two `// @ts-ignore` comments above the Node builtin imports suppress every
  error on the line (`// @ts-expect-error` would be stricter) and do not say which error they
  suppress; no case at exactly 1440 minutes or exactly `CAP_MS` pins the boundary from both
  sides.
- **Task 13:** the `not_found` watch state is never emitted by the backend (it is a defensive
  branch only — the user-visible "session not found" comes from the failed `watch_session`
  path); the watch row has no test coverage; two states show one element more than the brief's
  list (`not_found` also shows Watch so the input is submittable; `ended` also shows the input so
  "Watch again" can target a new id); the key input is not cleared on a failed save; the
  `session-input` is not cleared after a successful watch; `not_found` is unreachable dead code.
- **Task 10b:** the watch loop holds a `std::sync::Mutex` across a Tokio await point (a single
  command cannot deadlock because the watch loop never awaits inside the locked scope, but enough
  concurrent calls could occupy every runtime worker); `lib.rs` has no test coverage of the
  wiring at all; `save_key` sets the in-memory key in a separate scope after the settings lock is
  released (a concurrent poll between the scopes sees the old key for one tick — benign);
  `latest_session_id` does a full directory scan per call.
- **Task 8:** `String::from_utf8_lossy` silently substitutes U+FFFD for invalid UTF-8; the
  JSON-parse check re-parses the whole buffer on every poll once the idle counter reaches 3; the
  buffer cap is checked AFTER the chunk is appended, so the buffer transiently reaches 12 MiB;
  any IO error is reported as `missing: true`, so "file gone" cannot be distinguished from
  "permission denied"; the suite writes ~25 MB per run.
- **Task 3:** the key is not trimmed before it is saved or returned.
- **Task 2:** `true` is duplicated between `default_true()` and `Default`; the config path is not
  pinned by a test; the temp dirs are never removed; `fs::write` truncates in place; a
  `{"monitoring_enabled":null}` body discards the key.

## 6. The five user-visible failure modes the plan named — check each explicitly

1. A wrong or stale quota number shown as if it were current.
2. A mistyped session id silently disarming a working watch.
3. The alarm firing for something that is not a completed turn.
4. The alarm not firing when it should.
5. The widget failing to start, or failing to draw.

## 7. The commit list (21 commits, base `19ac497` → head `4177558`)

```
4177558 feat: add tray icon and menu
0b061d5 feat: add session watch row, alarm state and key setup
e0a2e9f docs: record the mousedown acknowledgement trade-off
040d02d feat: render the quota card with bars, countdowns and indicator
4ead99d fix: hold the watch lock while polling the transcript
906c1b5 feat: add widget view types, commands and background loops
7052b28 feat: add widget view types
86afebb feat: add duration formatter with unit tests
09d9fa1 fix: arm the transcript tailer at EOF when the file appears later
0bbf521 feat: add the alarm chime, toast and episode state machine
119a8a8 feat: tail Claude transcripts by byte offset
cdb36cd feat: resolve Claude session ids to main transcripts
6732812 feat: detect completed Claude turns in transcripts
6f97182 feat: add poll controller and status indicator
2a48020 test: pin the token survives a non-string sibling value
6adbdb6 fix: report the API status message when the error body has no buckets
f904ad1 feat: add MiniMax quota client and response parser
1838d66 feat: resolve the MiniMax token plan key
65a5305 feat: add widget config file with monitoring flag
4ef2872 test: assert the scaffold pins its window configuration
6dae2e7 feat: scaffold Tauri app with widget dependencies
```

Every commit message body is EMPTY — no `Co-Authored-By`, no Claude/AI attribution. The two
generated lockfiles (`src-tauri/Cargo.lock`, `package-lock.json`) and the binary icons are NOT in
your diff slice; they were verified separately — `Cargo.lock` contains exactly one `windows`
0.62.2 (plus `windows-core` 0.62.2 and the `windows-*` family sub-crates — no second copy of the
`windows` crate), `tauri` 2.13.0, `notify-rust` 4.19.0, `reqwest` 0.12.28, `tokio` 1.54.1, and
only the four pinned Tauri plugins; `package-lock.json` is the stock scaffold lockfile plus
nothing new; the icons are the stock scaffold icon set.

## 8. Test state at review time

`cargo test` — 100 Rust tests passing. `node --test` — 5 tests passing. `npm run build` — clean.
`cargo build --release` — clean. The app was built, installed and launched from the Start-menu
shortcut, and the numbers it displayed were checked against
`https://platform.minimax.io/console/usage` by the controller.
