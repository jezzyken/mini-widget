# Fix wave — MiniMax usage widget

One implementer, one wave, everything below in a single branch. This is the last
code change before the branch is reviewed end to end, so do the work in one
pass and commit in logical chunks.

## Where to work

- Repository root (a git worktree): `C:\Users\jezre\Documents\proj\mini-widget\.worktrees\minimax-widget`
- Branch: `feature/minimax-widget`
- Base commit for this wave: `4177558` (the tip of the branch when the review ran)

Every `cd /c/Users/jezre/Documents/proj/mini-widget/...` path you see in the
task briefs refers to the worktree root above. Never `cd` into the main
checkout at `C:\Users\jezre\Documents\proj\mini-widget` — it is a different
branch and writing there loses the work.

## Hard rules

- Cargo: `C:/Users/jezre/.cargo/bin/cargo.exe`. Do NOT run `vcvars64.bat`; it is
  not needed and it breaks the session. Cargo links fine on its own.
- Never run `npm run tauri dev` — it blocks forever. `npm run build` is fine.
- Do NOT add any new dependency (no new npm package, no new Cargo crate). The
  dependency set is final: `tauri` (with `tray-icon`), `tauri-plugin-autostart`,
  `tauri-plugin-opener`, `tauri-plugin-single-instance`,
  `tauri-plugin-window-state`, `serde`, `serde_json`, `reqwest` (default
  features off, `native-tls` + `json`), `tokio` (`time`), `notify-rust`,
  `windows` 0.62 (`Win32_Media_Audio`).
- Never dispatch a subagent or spawn a reviewer. Do all of this yourself.
- Conventional commits. No `Co-Authored-By` trailer, no Claude or AI
  attribution anywhere, in the message or the body. `git add` explicit paths.
- Test output must be pristine. The only tolerated cargo warnings are the two
  "unused dependency" manifest warnings for `tauri-plugin-autostart` and
  `tauri-plugin-window-state` — those plugins ARE used, so if you see them,
  something stopped using them; fix the cause rather than silencing it.
- Add a test for every behaviour you change, unless the change is pure
  presentation with no seam to test — in that case say so in the report.
- Before you commit: `cargo test`, `cargo build`, `node --test`, `npm run build`
  all green.

## Part A — the three Important findings from the whole-branch review

### A1. A failed poll makes the countdown jump forward and resurrects expired window data

Where:

- `src-tauri/src/lib.rs:427` — the poll failure path sets `monitor.last_ok = None`.
- `src-tauri/src/lib.rs:698` — `refresh_quota`'s failure path does the same.
- `src-tauri/src/state.rs:375` — `let elapsed_ms = last_ok … .unwrap_or(0)`.
- `src-tauri/src/state.rs:62` — `fn age_row` uses that elapsed value.
- `src-tauri/src/quota.rs:35` — `pub end_time_ms: i64` is parsed and then never
  used for anything.

What happens: `last_ok` is the only clock the view has. Clearing it on failure
sets `elapsed_ms` to 0, so the emitted `resets_in_ms` reverts to the raw
pre-poll `remains_time` the API gave us. The countdown on the card jumps
FORWARD by the whole time since the last good poll — 5 minutes normally, up to
the 30-minute backoff cap — and the "resetting…" rollover state is thrown away.

The spec forbids this: §2 "must not show a number that is quietly wrong", and
§5 defines the window rollover.

Required behaviour:

1. Keep a timestamp of the last SUCCESSFUL poll that is never cleared by a
   failure. A failure must not move it.
2. Age the countdown rows from that timestamp, so a failed poll keeps the
   countdown running smoothly instead of snapping back.
3. Decide staleness from the error state, not from a cleared clock: STALE when
   the last poll failed OR when the elapsed time since the last success is at
   or beyond `STALE_AFTER`.
4. Use the parsed `end_time_ms` as the authoritative rollover marker. A window
   whose `end_time_ms` is in the past is over, whatever the countdown says —
   that is what the "resetting…" state is for. `resets_in_ms` becomes
   display-only.

### A2. There is no error surface, so a rejected or rate-limited key is indistinguishable from a working one

Where:

- `src-tauri/src/state.rs:183` — `pub last_error: Option<String>` is written
  (`src-tauri/src/lib.rs:424`, `:697`) and NEVER read.
- `WidgetState` carries no error field.
- `src/main.ts` has no error display and no tooltip.
- `src-tauri/src/main.rs:2` — `#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]`
  means every `eprintln!` is discarded in a release build. There is no console
  and no log file.

The spec (§8) requires: a 401 to read as "key rejected", a 429 to read as
"rate limited, backing off", and `base_resp.status_msg` to be surfaced in the
tooltip when `base_resp.status_code != 0`. None of that exists. Today a wrong
or expired key shows a dim STALE card that never explains itself, and the
user has no way to find out why.

Required behaviour:

1. `WidgetState` gains an error field — an `Option<String>` carrying a
   human-readable message, or a small enum. Whichever you pick, the frontend
   must be able to render it.
2. The quota client must distinguish the cases: HTTP 401 → "key rejected",
   HTTP 429 → "rate limited, backing off", a body whose
   `base_resp.status_code != 0` → that `status_msg`, anything else → the
   underlying transport error.
3. The card renders the error: a status line under the indicator is enough.
   Set the same text as the window's `title` so the OS tooltip shows it.
4. Release builds need somewhere to put diagnostics. Write them to a log file
   under `%LOCALAPPDATA%` (create the directory if needed). Keep `eprintln!`
   too — it is still useful in a debug build.

### A3. A single transient transcript read error permanently disarms the alarm

Where:

- `src-tauri/src/session.rs:305` and `:340` report ANY IO error as
  `missing: true`.
- The watch loop then sets `watch.state = WatchState::Ended`
  (`src-tauri/src/lib.rs:473`).
- `src-tauri/src/state.rs:322` — `pub fn watch_is_armed` requires
  `watch.state == WatchState::Watching`.

So one AV scan, one editor lock, one momentary sharing violation and the watch
is disarmed FOREVER: the row shows "session ended" and the alarm can never
fire again for that session. This is the app's central promise.

Required behaviour: a transient read error must not disarm the alarm.

1. Distinguish "the file is gone" from "the file could not be read right now".
   A not-found is a real end; a permission error or a sharing violation is not.
2. Only treat the watch as ended after the file has been missing for several
   consecutive polls, or keep the armed state and carry a separate `ended`
   flag — whichever is cleaner. A missed file must not leave the row claiming
   "ended" after one poll either.
3. The armed flag and the display state must be separable, so the row can
   change without the trigger being disarmed.

## Part B — Minors from the same review

Fix these too; each is small.

- **B4 — a ROTATED transcript is not treated as "ended".** The spec (§8) says a
  transcript that is deleted OR rotated ends the session. Only the missing-file
  case is implemented, and the shrink path is swallowed by `session.rs`'s
  suppress path. Detect the shrink and end the watch.
- **B5 — R8 is only half-implemented: window focus does not acknowledge the
  alarm.** No focus listener exists in `src/main.ts`. The single-instance
  callback in `src-tauri/src/lib.rs` shows and focuses the window WITHOUT
  acknowledging. Only the tray-show path (`src-tauri/src/lib.rs:214 fn
  show_widget`) and the card mousedown (`src/main.ts:373`) acknowledge. Add
  focus-based acknowledgement, and make the single-instance path acknowledge
  too.
- **B6 — dead code.** `src-tauri/src/lib.rs:671 async fn refresh_now` is
  registered at `:784` but never invoked by the frontend (the tray calls
  `refresh_quota` directly). `src-tauri/src/state.rs:252 pub path:
  Option<PathBuf>` is written at lib.rs:342 and cleared at :627 and never
  read. `src-tauri/src/state.rs:140 pub fn next_delay` is exercised only by
  tests. `src-tauri/src/alarm.rs:274 pub fn fire(…, _now: Instant)` ignores its
  `_now`. `src-tauri/src/quota.rs:35 pub end_time_ms` is parsed and unused.
  Remove the genuinely dead items or wire them up; if you wire one up, say so
  in the report.
- **B7 — command return types deviate from the brief's contract table.**
  `set_monitoring`, `unwatch_session`, `ack_alarm` return a plain `WidgetState`
  and `refresh_now` returns `Result<(), String>`, where the brief specifies
  `Result<WidgetState, String>` for all four. Align them. Every command must
  still emit `"widget-state"` as well as returning the view.
- **B8 — no diagnostics sink in release** is covered by A2. Also: the chime WAV
  is written once at startup to `%TEMP%\minimax-widget-chime.wav` and play
  errors are discarded (`let _ = alarm::play_chime(&alarm::chime_path());` at
  `src-tauri/src/lib.rs:517` and `:556`), so a temp cleanup can mute the alarm
  silently. Rewrite the file if a play fails.
- **B9 — `PlaySoundW` with `SND_ASYNC` can cut off the user's music.** Use
  `PlaySoundEx` with `SND_NODEFAULT` instead, which fails softly instead of
  stopping other audio.
- **B10 — key precedence surprises.**
  - `MINIMAX_WIDGET_KEY` wins at startup, so a key the user saved in the UI is
    silently overridden while that environment variable is set. Make the UI-saved
    key win, or surface the override in the UI.
  - `key::resolve_default()` and `AppState::new(Settings::load(), …)` each read
    the config file — two reads at startup. Read it once.
  - The key is resolved ONCE at startup, not per poll as the spec's §7 diagram
    shows, so a key changed in `~/.claude/settings.json` is not picked up until
    restart. Resolve it per poll, or at least per refresh.
- **B11 — every mousedown on the card triggers `ack_alarm` → `publish` →
  `refresh_tray` → `app.autolaunch().is_enabled()` (a registry read) even when
  nothing is ringing.** Skip the IPC when no alarm is active.
- **B12 — two entries in the deferred list are stale.** "The API key stays in the
  DOM after a successful save" is already fixed (`src/main.ts` clears
  `keyInput.value`), and "the key is not trimmed before it is saved" is fixed on
  the save path (`src-tauri/src/lib.rs:573 let trimmed = key.trim();`) — but
  `key.rs::non_empty` still returns UNTRIMMED values from the environment or
  from the Claude settings file. Trim there too.

## Part C — the runtime findings, measured on the installed build

These were measured by inspecting the running installed app's window with a
Python + ctypes probe. They are not review opinions; they are what the shipped
binary does.

The installed build under test was `C:\Users\jezre\AppData\Local\MiniMax Usage
Widget\minimax-usage-widget.exe`, built 2026-12-03 21:36:02 — i.e. AFTER the
branch tip `4177558` (21:23:00), so it was current.

### C1. The window is at the bottom-right and mostly off-screen

Measured logical rect `(1192,834)-(1492,1058)` on a 1536×864 logical screen:
the window is 300×224 at the very bottom-right corner, with about 243 PHYSICAL
pixels of it below the bottom edge of the display. Nothing in the Rust source
sets a position (grep for `set_position`/`position(`/`center()` finds only
`set_focus` at `src-tauri/src/lib.rs:218` and `:727`) and `tauri.conf.json` has
no `x`/`y`.

The spec (line 647) requires the widget at the **top-right of the primary work
area, 24 px inset**. Fix it.

### C2. `skipTaskbar` did not take effect

`WS_EX_TOOLWINDOW` (0x80) is ABSENT and `WS_EX_APPWINDOW` (0x40000) is
PRESENT, so the widget still owns a taskbar button.

### C3. Transparency did not take effect

`WS_EX_LAYERED` (0x80000) is ABSENT, and a `PrintWindow` capture of the card
shows the rounded corners as pure black `(0,0,0,255)` rather than see-through —
over a light wallpaper that reads as black corner triangles around the card.

For the record, what DID work: the window IS frameless (the measured outer size
equals the client size, 300×224, with a 0 px non-client area — so
`decorations: false` took effect), and `WS_EX_TOPMOST` IS set, so
`always_on_top` took effect.

### The remedy for C1–C3

Tauri has runtime setters `Window::set_decorations`, `set_always_on_top` and
`set_skip_taskbar`, but NO `set_transparent` — transparency can only be chosen
when the window is created. So create the window explicitly in Rust instead of
letting the config create it:

- In `setup()`, build the window with `WebviewWindowBuilder::new(app, "main",
  WebviewUrl::App("index.html".into()))` and set, explicitly:
  `.title("MiniMax Usage")`, `.inner_size(300.0, 224.0)`,
  `.decorations(false)`, `.transparent(true)`, `.always_on_top(true)`,
  `.skip_taskbar(true)`, `.resizable(false)`, `.shadow(false)`.
- Then position it at the top-right of the primary monitor, 24 px inset, using
  the monitor's position and size and its scale factor so the placement is
  correct on a scaled display. Use a physical position.
- Because the window is created in Rust, `tauri.conf.json`'s `app.windows` must
  no longer create one — set it to an empty list, and repin the existing
  `scaffold_builds` test (which currently asserts the config's window values)
  to the new source of truth: the builder's values, or whatever seam you choose
  to make that testable. The test must still fail if the width, height,
  identifier or frameless-ness changes.
- `tauri-plugin-window-state` restores the user's dragged position on later
  launches. It looks for `.window-state.json` in the app's config directory
  (`tauri-plugin-window-state-2.5.1/src/lib.rs:36` gives
  `pub const DEFAULT_FILENAME: &str = ".window-state.json";`). Apply the
  top-right placement ONLY when that file does not exist yet, so a user who
  drags the widget somewhere keeps it there, and the widget still starts in the
  right place on a fresh install.
- The capabilities file already names the window by label (`"windows":
  ["main"]`), so it keeps working with the window created in Rust.

### Verify C1–C3 empirically, and report the numbers

Your environment cannot run the GUI interactively, but you CAN measure a
running window. A working Python + ctypes probe exists in the SDD workspace
(`winscan.py`, `winscan2.py`, `printwin.py`) — reuse it rather than starting
over. `Add-Type` and `Assembly.LoadFrom` are BLOCKED in this environment
("Access to the path … is denied"), so do not waste time on PowerShell C#.

To measure: build and install, launch the exe, then read the window's rect and
ex-styles. Report, in your final message:

- the window's logical rect and physical rect, and whether the whole 300×224 is
  inside the screen,
- whether `WS_EX_TOOLWINDOW` is set and `WS_EX_APPWINDOW` is not,
- whether `WS_EX_LAYERED` is set,
- whether the card's rounded corners are see-through or black.

If transparency still does not take effect with the explicit builder, say so
plainly and do not fake it — then make the card look deliberate anyway (match
the window's background to the card's own colour so the corners read as an
edge, not as a hole) and report exactly what you did.

## Part D — the curated deferred list

Each item is a real finding that was deferred earlier to keep the task loop
cheap. Fix them now.

**D1 — Task 12 M5:** a failed `save_key` gives the user NO visible feedback.
This is the one failure mode a user can actually hit, so it must be visible.

**D2 — Task 12 M2:** extract `effectivePercent()` and `barClass()` out of
`src/main.ts` into a side-effect-free module (e.g. `src/quota.ts`) with a
`src/quota.test.ts` beside it, and TEST them. They cannot be tested where they
are now: importing `src/main.ts` runs its `listen`/`invoke` side effects, which
throw under `node --test`. Mirror the `src/format.ts` + `src/format.test.ts`
split that Task 11 established.

**D3 — Task 12 M4:** when a window rolls over, the bar keeps its pre-rollover
fill next to the "resetting…" text. Zero the fill when the window is over.

**D4 — Task 12 M8:** delete the unreferenced `src/assets/vite.svg`,
`src/assets/tauri.svg`, `src/assets/typescript.svg` (Task 12 removed the
`<img>` tags that used them).

**D5 — Task 13 M2:** a stale watch error outlives its cause — `watchError` is
cleared only inside `startWatch`. Fix site `src/main.ts:351`. Clear it when the
watch succeeds and when the watch is removed.

**D6 — Task 13 M3 (FRONTEND ONLY):** refuse an empty session id with "enter a
session id first". The backend half of this finding (carry the full id in the
`ended` view) is deliberately OUT OF SCOPE — do not change the backend's
`WatchView` shape.

**D7 — Task 13 M4:** `latest_session_id` failures are `.catch(() =>
undefined)`, which is indistinguishable from "no sessions yet". Distinguish
them.

**D8 — Task 13 M5:** the `alarm` safety-net branch omits the session label and
does not pulse, because the pulse class is toggled on the payload rather than
on the state. Make the safety net consistent with the real alarm.

**D9 — Task 13 M1:** extract the watch-row state machine into a pure
`src/watch-row.ts` with a `src/watch-row.test.ts`, mirroring the `src/format.ts`
split, so the five-state precedence and the "alarm wins" rule become assertable.

**D10 — Task 11 M46 + M47:** `// @ts-ignore` → `// @ts-expect-error` (it
suppresses only the expected error, and it fails loudly if the error
disappears), and say WHICH error each one suppresses.

**D11 — Task 11 M48:** add boundary tests at exactly 1440 minutes and at exactly
`CAP_MS`.

**D12 — Task 2 M10:** `fs::write` truncates in place, so a crash mid-write
corrupts the config file that holds the API key. Write to a temp file in the
same directory and rename it over the target.

**D13 — Task 2 M11:** a config containing `{"monitoring_enabled": null}`
currently DISCARDS the saved API key, because the whole file fails to
deserialize and the defaults win. Treat a null value as the default and keep
the rest of the file.

**D14 — Task 2 M9 + Task 3 M16:** the tests leave temp dirs behind, and the
directory name derives from the test name alone, so two checkouts would share
it. Write ONE shared helper that creates a unique temp dir and removes it
afterwards, and use it everywhere.

**D15 — Task 2 M8:** add a test that pins the config path.

**D16 — Task 3 M12:** no test covers `claude_settings_path()` or
`resolve_default()`. Add the reviewer's seam — a `path_from(userprofile:
Option<&OsStr>)` helper — because Rust 2024 requires `unsafe { std::env::set_var }`
for the environment-based test, and a seam avoids that entirely.

**D17 — Task 3 M13:** trim the key in `key.rs` before returning it, not only on
the save path.

**D18 — Task 3 M14:** `std::env::var` is UTF-8-only for `MINIMAX_WIDGET_KEY`
while the code uses `var_os` for `USERPROFILE`. Use `var_os` consistently.

**D19 — Task 8 M43:** the 8 MiB buffer cap is checked AFTER the chunk is
appended, so the buffer transiently reaches 12 MiB. Check before appending, so
the cap is a real high-water mark.

**D20 — Task 8 M42:** the tailer re-parses the whole buffer every poll once
`idle_ticks >= 3`, so a stalled 2 025 062-byte line costs ~2 MB of JSON per
poll, forever. Do not re-parse an unchanged buffer.

**D21 — Task 10a M53:** the "both quota rows" test asserts only `is_some()`, so
swapping the "5-hour"/"weekly" labels would pass. Assert the labels.

**D22 — Task 10a M54:** the "watch" test never asserts that the watch was
actually taken.

**D23 — Task 10a M55:** the alarm view's `None` branch is unexercised.

**D24 — Task 10a M56:** `WatchRuntime`'s `Default` impl has no caller. Remove
it.

**D25 — Task 14:** the poll loop and `refresh_quota` duplicate their fetch and
store blocks. Extract a shared helper — but it must NOT change the poll path's
backoff-ladder behaviour (`backoff_until` is set only on the poll path) and it
must NOT make `refresh_quota` re-enable monitoring (ruling R9).

**D26 — Task 14:** the tray fails silently when it has no icon. Add an
`eprintln!` and log it to the new log file.

**D27 — Task 14:** `Mutex<Option<TrayUi>>` where the `Option` is never `None`.
Use the inner type directly.

**D28 — Task 14:** the tray clones the whole `TrayUi` to read one check state.
Read the one field instead.

**D29 — Task 14:** `watch_is_armed`'s "watching a DIFFERENT session id" branch
is untested.

**D30 — Task 14:** `watched_label`'s `(Some(short_id), None)` branch has no
title.

**D31 — Task 14:** R44a is not applied to `refresh_quota`'s "no API key" path.
One line.

**D32 — Task 14:** `src-tauri/src/lib.rs` is ~780 lines and now holds the tray
code, the window setup, the three loops and the commands. Move the tray code
into `src-tauri/src/tray.rs`. This is a MECHANICAL move — do it LAST, after
everything else in this wave is working, and do not change behaviour while
moving it.

## Part E — explicitly out of scope. Do NOT do these.

- Task 1 M3 — a tab indent in `package.json`. Pure style.
- Task 1 M5 — `dist` is gitignored while `generate_context!()` needs it, so a
  fresh clone's `cargo build` fails until `npm run build` has run once. That is
  normal for a Tauri project and `beforeBuildCommand` covers the real build.
  Document it in the README instead of changing the build.
- Task 2 M7, Task 3 M15 — style-only duplicates.
- Task 8 M41 — `String::from_utf8_lossy` substituting U+FFFD in an excerpt.
  Acceptable.
- Task 8 M45 — the test suite writes ~25 MB per run. Acceptable.
- Task 12 M6 — DOM references cast rather than null-checked. Every element
  exists.
- Task 12 M7 — the 44 px uppercase row labels. Cosmetic.
- Task 13 M6 — no frontend test framework. D2 and D9 resolve this by
  extraction.
- Task 13 M7 / Task 12 W2 — the card's layout headroom. Measured: the card
  renders with roughly 90 px of unused space at the bottom, so this is NOT a
  problem.
- The "last_ok = None on a failed poll makes the countdown jump" deferral — A1
  replaces it.
- The "tailer reports IO errors as missing" deferral — A3 replaces it.
- The two stale deferred entries — B12 replaces them.
- The visual design. Do not restyle the card.
- Any change to the completion trigger in `session.rs`. It is verified against a
  real transcript corpus. Leave it alone.

## Part F — acceptance criteria

Before you report back:

1. `cargo test` — all green, output pristine.
2. `cargo build` — clean.
3. `node --test` — all green.
4. `npm run build` — clean.
5. The window checks from Part C — measured, with the numbers in your report.
6. Every item in Parts A, B, C and D is either fixed or explicitly reported as
   not fixed with the reason.

## Report

Write your full report to
`.superpowers/sdd/2026-12-02-minimax-usage-widget/fix-wave-report.md`:
what you changed per finding, the tests you added, the commands you ran with
their relevant output, the window measurements from Part C, and anything you
could not do.

Then reply with ONLY:

- **Status:** DONE | DONE_WITH_CONCERNS | BLOCKED | NEEDS_CONTEXT
- Commits created (short SHA + subject)
- One-line test summary
- The Part C window measurements (rect, TOOLWINDOW, LAYERED, corner pixels)
- Your concerns, if any
- The report file path
