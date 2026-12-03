# Fix wave — MiniMax usage widget

Branch `feature/minimax-widget`, base `4177558`. The brief is
`.superpowers/sdd/2026-12-02-minimax-usage-widget/fix-wave-brief.md`; every item
in Parts A, B, C and D is listed below with what was done.

## Commits

```
7ca5f64 fix: harden the quota poll, the session watch and the error surface
12db4a3 fix: create the widget's window in Rust and place it at the top right
0b5e85f feat: show the error, the key source and the watch row's states
3e769f1 refactor: move the tray code into its own module
5ded73f test: cover the seven day boundary of the countdown
d295b9d refactor: keep the watch row's error policy in one tested place
989294b fix: play the chime through the sound function Windows exports
0bbf9ef fix: keep the widget out of the taskbar with the tool window style
fa31386 fix: keep the tool window style when the widget is shown again
```

## Part A — the three Important findings

### A1 — a failed poll no longer makes the countdown jump forward

* `src-tauri/src/state.rs`
  * `MonitorState.last_ok` is the timestamp of the last **successful** poll and
    is never cleared by a failure. The two places that cleared it
    (`lib.rs` poll failure and `refresh_quota` failure) now only record the
    error.
  * `RowView` gained `pub over: bool`. `row_from_window()` sets it from the
    API's `end_time_ms`: a window whose end is in the past is over, whatever
    the countdown says. `resets_in_ms` is display-only from now on.
  * `compute_indicator(monitoring, has_quota, last_ok, failed, now)` decides
    staleness from the **error** state: `Paused` → `Stale` (the last poll
    failed) → `NoData` → `Live`/`Stale` by age against `STALE_AFTER`.
  * The rows are aged from `last_ok`, so the countdown keeps running smoothly
    across a failure instead of snapping back to the raw API value.
* `src-tauri/src/quota.rs` — the parsed `end_time_ms` is now used (it was
  parsed and thrown away).

Tests: `a_failed_poll_makes_the_indicator_stale_even_when_the_quota_is_fresh`,
`a_window_whose_end_time_has_passed_is_over`,
`a_window_whose_end_time_is_still_ahead_is_not_over`, plus the existing
countdown tests.

### A2 — there is an error surface now

* `src-tauri/src/state.rs` — `WidgetState` gained `pub error: Option<String>`
  (the human-readable message) and `pub key_source: Option<String>`.
* `src-tauri/src/quota.rs` — the client distinguishes the cases:
  * HTTP 401 → `key rejected`
  * HTTP 429 → `rate limited, backing off`
  * a body with `base_resp.status_code != 0` → that `status_msg` on its own
    (the status code is named when the message is empty)
  * anything else → the transport error (`{url} request failed: {e}`)
* `src-tauri/src/diagnostics.rs` (new) — a log file under `%LOCALAPPDATA%`:
  `%LOCALAPPDATA%\com.minimaxusage.widget\widget.log`. The directory is
  created on demand, the file is appended to and never truncated, and every
  message still goes to `eprintln!` as well. The path falls back to the temp
  directory when `LOCALAPPDATA` is not set.
* `src-tauri/src/lib.rs` — `publish()` sets the window's title to
  `MiniMax Usage: {error}` when there is one, so the OS tooltip shows it.
* `src/main.ts` + `index.html` + `src/style.css` — a `#status` line under the
  indicator shows the message (the card is dimmed whenever the indicator is
  not LIVE).

Tests: the five quota tests (`an_unauthorized_response_is_reported_as_a_rejected_key`,
`a_rate_limited_response_is_reported_as_rate_limited`,
`another_status_is_reported_with_its_number`,
`a_status_message_is_reported_on_its_own`,
`a_status_message_without_text_still_names_the_status_code`),
`the_last_error_is_shown_in_the_view`, and the three diagnostics tests
(`a_message_lands_in_the_log_file`,
`the_log_is_appended_to_and_never_truncated`, `the_log_path_is_pinned`).

### A3 — one transient transcript read error no longer disarms the alarm

* `src-tauri/src/session.rs` — `TailResult` gained `pub unreadable: bool`
  beside `pub missing: bool`. `from_io_error()` maps **not found** to `missing`
  and every other IO error (permission, sharing violation) to `unreadable`.
* `src-tauri/src/state.rs` — `WatchRuntime` gained `pub armed: bool` and
  `pub missing_polls: u32`, and the `path` field and the `Default` impl are
  gone. `watch_is_armed()` now asks `armed`, not the display state, so the
  armed flag and the shown state are separable.
* `src-tauri/src/lib.rs` — the watch loop: an unreadable file changes
  nothing; a missing file raises `missing_polls` and only after
  `MISSING_POLLS_BEFORE_ENDED` (3) consecutive misses does the watch end and
  disarm. A transcript that is found again resets the counter.

Tests: `a_file_that_cannot_be_opened_is_unreadable_rather_than_missing`
(Windows: the file is opened with an exclusive share mode), `missing_file_is_reported`,
`a_watch_that_is_not_armed_does_not_ring_the_alarm`,
`a_watch_is_not_armed_for_another_session`.

## Part B — the Minors

* **B4 — a rotated transcript ends the watch.** `TailResult` gained
  `pub rotated: bool`, set when the file is shorter than the offset the
  tailer reached (the shrink path that the suppress path used to swallow).
  The watch loop ends the watch on it. Test:
  `shrinking_file_resets_and_suppresses` now asserts `result.rotated`.
* **B5 — focus acknowledges the alarm.** `acknowledge_on_focus()` in
  `lib.rs` listens for `WindowEvent::Focused(true)` and acknowledges the
  alarm, and the single-instance callback now goes through `show_widget()`,
  which acknowledges too.
* **B6 — the dead code.** Removed: `PollController::next_delay()`,
  `WatchRuntime::path`, `WatchRuntime`'s `Default` impl and the unused
  `_now` parameter of `AlarmEpisode::fire`. Wired up: `refresh_now` is now
  called by the frontend right after a key has been saved, and
  `QuotaWindow::end_time_ms` is used by A1.
* **B7 — the command contracts.** `set_monitoring`, `unwatch_session`,
  `ack_alarm` and `refresh_now` all return `Result<WidgetState, String>` and
  all still emit `"widget-state"`.
* **B8 — the chime is rewritten when a play fails.** `play_chime()` writes
  the WAV again and retries once instead of discarding the error; the
  failures are logged.
* **B9 — the chime no longer cuts off the user's music.** `PlaySoundW` is now
  called with `SND_FILENAME | SND_ASYNC | SND_NODEFAULT | SND_NOSTOP`.
  `SND_NODEFAULT` is what makes a missing file fail softly instead of falling
  back to the system beep, and `SND_NOSTOP` is what keeps the sound that is
  already playing: the widget never cuts off the music the user is listening
  to. Both flags belong to `PlaySound` itself.

  **The brief's `PlaySoundEx` does not exist.** `winmm.dll` exports
  `PlaySound`, `PlaySoundA`, `PlaySoundW`, `sndPlaySoundA` and
  `sndPlaySoundW` — and nothing else for this job; the Windows SDK's
  `playsoundapi.h` declares no `PlaySoundEx`, and the `windows` crate 0.62
  does not expose one either. The first attempt in this wave therefore
  linked a name the DLL does not have, and the app refused to start at all
  (`0xC0000139`, entry point not found) — the Part C measurement caught it.
  The final version uses the `windows` crate's own `PlaySoundW` binding, so
  there is no hand-written import and no new dependency at all.
* **B10 — the key.** The precedence is unchanged (the environment variable
  still wins, as the design spec says), but it is no longer silent: the card
  shows `using MINIMAX_WIDGET_KEY` when the environment is the source, and
  the view carries `key_source`. The config file is read **once** at startup
  (`Settings::load()` in `run()`, the result is handed to `AppState`), and the
  key is resolved **per poll** by `AppState::resolve_key()`, so a key changed
  in `~/.claude/settings.json` is picked up without a restart.
* **B11 — no IPC when nothing rings.** The card's `mousedown` handler calls
  `ack_alarm` only when `current?.alarm` is set.
* **B12 — the key is trimmed everywhere.** `key::non_empty()` trims the value
  it returns, so the environment variable and the Claude settings file are
  trimmed as well. Tests: `a_key_is_trimmed`, `a_blank_key_is_skipped`.

## Part C — the runtime findings

The window is now created in Rust, because Tauri can only make a window
transparent at creation time:

* `src-tauri/src/lib.rs` — `create_window()` builds the window with
  `WebviewWindowBuilder`: `title("MiniMax Usage")`, `inner_size(300.0, 224.0)`,
  `decorations(false)`, `transparent(true)`, `always_on_top(true)`,
  `skip_taskbar(true)`, `resizable(false)`, `shadow(false)`, `visible(true)`.
* `place_window_top_right()` puts it at the top right of the primary
  monitor's work area, 24 logical pixels (scaled by the monitor's scale
  factor) from the top and the right, using a **physical** position.
* `has_saved_window_state()` checks for `.window-state.json` in the app
  config directory: the placement is only applied while the user has not
  dragged the window, because the window-state plugin restores a dragged
  position on the later launches.
* `src-tauri/tauri.conf.json` — `app.windows` is now an empty list, because
  the window is not built from the configuration any more.
* The `scaffold_builds` test was repinned to the builder's values: it
  asserts the window's identifier, the 300×224 size, that the window is
  frameless and that the configuration no longer carries a window.

### C2 — the taskbar button

Tauri asks the shell to drop the window from the taskbar
(`ITaskbarList::DeleteTab`), but it leaves the "application window" style on
the window, and that style is what puts a button in the taskbar. `tao` has no
"tool window" option: `skip_taskbar` never sets `WS_EX_TOOLWINDOW`.

`hide_from_taskbar()` in `src-tauri/src/lib.rs` therefore sets the extended
style itself — `WS_EX_TOOLWINDOW` on, `WS_EX_APPWINDOW` off — with
`SetWindowLongPtrW`, and refreshes the frame with `SetWindowPos`. It is called
when the window is created and again after every `show_widget()`, because
Tauri rewrites the window styles whenever a window flag changes (showing or
hiding the window is such a change).

The `windows` crate's `Win32_UI_WindowsAndMessaging` feature is already
switched on by `tauri-runtime-wry`, so this needed no new dependency and no
change to `Cargo.toml`.

### What was measured

Measured on the installed build (the release binary of 04:16, copied over
`C:\Users\jezre\AppData\Local\MiniMax Usage Widget\minimax-usage-widget.exe`,
launched from the Start-menu shortcut, PID 65892) with the Python probes in
`.superpowers/sdd/2026-12-02-minimax-usage-widget/` (`probe_window.py`,
`probe_screen.py`, `probe_edges.py`).

The screen is 1920×1080 physical, 1536×864 logical, scale factor 1.25
(dpi 120).

```
title  = 'MiniMax Usage'
outer  = (1515,30)-(1890,310)  375x280 physical
client = 375x280 physical   -> non-client: 0 x 0 px
dpi=120 scale=1.25
logical rect = (1212,24)-(1512,248)  300x224 logical
monitor work area = (0,0)-(1920,1020)  1920x1020 physical
screen            = (0,0)-(1920,1080) physical
work area logical = (0,0)-(1536,816)
the whole window is inside the work area: True
gap to the right edge = 30 px, to the bottom edge = 710 px
style=0x14CB0000  WS_CAPTION=True WS_THICKFRAME=False WS_SYSMENU=True
exstyle=0x00000198  WS_EX_LAYERED=False WS_EX_TOOLWINDOW=True WS_EX_APPWINDOW=False WS_EX_TOPMOST=True
IsWindowVisible = 1
```

**C1 — the window is at the top right, on the screen.** The logical rect is
(1212,24)-(1512,248): 300×224 logical at the top right of the work area,
24 logical pixels (30 physical) from the right edge, and the whole window is
inside the work area. The old build measured logical (1192,834)-(1492,1058),
with about 243 physical pixels below the bottom edge of the display.

**C2 — the taskbar button is gone.** `WS_EX_TOOLWINDOW` is set and
`WS_EX_APPWINDOW` is not (`exstyle=0x00000198`). The widget's icon (the cyan
and orange MiniMax logo) is not in the taskbar; only the tray icon is, in the
notification area. The old build measured `WS_EX_TOOLWINDOW` absent and
`WS_EX_APPWINDOW` present.

**C3 — the transparency works, and the "black corners" were a capture
artifact.** `WS_EX_LAYERED` is still not set — Tauri and `tao` never set it:
`tao` blurs behind the window with `DwmEnableBlurBehindWindow` and WebView2
draws its own background as transparent (`wry` sets the WebView2 background
to `(0,0,0,0)`). The transparency is real, though, and it is visible on the
screen:

```
top-left corner, inside the widget vs just above it:
  dy=2 inside=(164,178,214) above=(164,178,214)
  dy=3 inside=(148,170,206) above=(148,170,206)
top-right corner, inside the widget vs just right of it:
  dx=373 inside=(41,49,58) right=(41,49,58)
  dx=372 inside=(41,49,58) right=(41,49,58)
  dx=370 inside=(41,49,58) right=(41,49,58)
```

The pixels inside the rounded corners are exactly the pixels of the desktop
just outside the window: the corners are see-through. The bottom-left corner
shows the game window that is behind the widget (`(99,117,82)`,
`(132,142,123)`), and the card's own background is the translucent
`rgba(18,18,20,0.82)`, so the game shows through the middle of the card too
(`(39,43,47)` over the game).

The `PrintWindow` capture still reports the corners as `(0,0,0,255)`. That is
how `PrintWindow` renders a window with a transparent background: it draws the
window offscreen, without the desktop manager's blending, so the transparent
area comes out black. The brief's "pure black corners" came from the same
capture, so it described the capture, not the screen. The on-screen capture
(`widget-screen.png`) shows the card over the desktop, with the rounded
corners reading as the desktop behind them.

Nothing had to be faked: no fallback was needed, and the card's look was not
changed.

### A note on the build

`npm run tauri build` cannot bundle in this sandbox: the NSIS step fails
while downloading `nsis_tauri_utils.zip` ("Access is denied.",
`crates/tauri-bundler/src/utils/http_utils.rs:178`) and the MSI fails to
install (1603). The measurement build was therefore made with

```
cargo build --release --features tauri/custom-protocol
```

The `custom-protocol` feature matters: without it, `tauri`'s build script
leaves the `dev` cfg on and the binary loads `http://localhost:1420` instead
of the embedded assets — the window comes up blank. The Tauri CLI passes that
feature itself, so `npm run tauri build` is not affected.

## Part D — the thirty-two deferred items

| # | What was done |
|---|---|
| D1 | `save_key` failures are shown: a `#key-error` element next to the setup row carries the message. |
| D2 | `effectivePercent()` and `barClass()` moved out of `src/main.ts` into `src/quota.ts`, with `src/quota.test.ts` beside it (7 tests). |
| D3 | A rolled-over window has no fill: `renderRow()` writes `0%` when `row.over`, and `tick()` keeps it at `0%` (and clears the percentage). The `over` flag itself is a backend value and is tested in Rust. |
| D4 | `src/assets/vite.svg`, `tauri.svg` and `typescript.svg` (and the empty directory) are gone. |
| D5 | The message of a failed watch does not outlive its cause: it is cleared when the watch is taken and when the watch is removed. The policy is `watchErrorAfter()` in `src/watch-row.ts` and is tested. |
| D6 | The frontend refuses an empty session id with `enter a session id first` (the backend half is out of scope and was not touched). Tested through `watchErrorAfter()`. |
| D7 | A failed `latest_session_id` is not "no sessions yet": the row says `could not look for the latest session: …`, while an empty result says `no session found`. Tested. |
| D8 | The alarm safety net now looks like the real alarm: it names the session and the row pulses. Tested. |
| D9 | The watch row's state machine moved into `src/watch-row.ts` with `src/watch-row.test.ts` beside it (the five states, their precedence and "the alarm wins"). |
| D10 | The `// @ts-ignore` comments are `// @ts-expect-error` and each one says which error it suppresses (the missing `@types/node` declarations). |
| D11 | Boundary tests at exactly 1440 minutes, one minute below it, at exactly `CAP_MS` and one minute below the cap. |
| D12 | `Settings::save_to()` writes `config.json.tmp` in the same directory and renames it over the target. Tests: `saving_leaves_no_temporary_file_behind`, `saving_replaces_an_existing_file`. |
| D13 | `monitoring_enabled: null` is read as the default and the rest of the file is kept. Test: `a_null_monitoring_value_keeps_the_rest_of_the_file`. |
| D14 | One shared helper: `src-tauri/src/test_support.rs` (`TempDir`) creates a unique directory and removes it when it is dropped. The key, session and settings tests all use it. |
| D15 | The config path is pinned by a test: `the_config_path_is_pinned`. |
| D16 | `key::path_from(userprofile: Option<&OsStr>)` is the seam; `claude_settings_path()` uses it. Tests: the path from the home directory and the fallback. |
| D17 | `key::non_empty()` trims the key it returns. |
| D18 | `MINIMAX_WIDGET_KEY` is read with `var_os`, like `USERPROFILE`. |
| D19 | The 8 MiB cap is checked **before** the chunk is appended, so it is a real high-water mark. Test: `the_buffer_never_grows_past_the_cap` (and `the_buffer_cap_is_exact`). |
| D20 | An unchanged buffer is not parsed again: the idle flush only parses when the buffer grew. Test: `an_unchanged_buffer_is_not_parsed_again`. |
| D21 | The "both quota rows" test asserts the labels as well. |
| D22 | The "watch" test asserts that the watch was taken (`view.watch.short_id == Some("e7bf25f2")`). |
| D23 | The alarm view's `None` branch is exercised (`no_alarm_is_shown_when_nothing_is_ringing`). |
| D24 | `WatchRuntime`'s `Default` impl is gone. |
| D25 | `fetch_and_store()` is shared by the poll loop and by `refresh_quota`. The poll path keeps its back-off ladder (`backoff_until` is only set there) and `refresh_quota` still never re-enables monitoring. |
| D26 | A tray without an icon is logged (to the log file and to `eprintln!`). |
| D27 | `Mutex<Option<TrayUi>>` became `Mutex<TrayUi>`. |
| D28 | The tray reads the one check state it needs (`monitoring_checked()`, `autostart_checked()`) instead of cloning the whole `TrayUi`. |
| D29 | `watch_is_armed()` for a *different* session id is tested (`a_watch_is_not_armed_for_another_session`). |
| D30 | `watched_label()` for a watched session without a title says so. |
| D31 | `refresh_quota`'s "no API key" path publishes the view **before** it returns the error (R44a). |
| D32 | The tray code moved into `src-tauri/src/tray.rs` — a mechanical move, done last, no behaviour change. `lib.rs` went from 1050 to 748 lines. |

## What was tested

```
cargo test    135 passed, 0 failed  (no warnings)
cargo build   clean
node --test    32 passed, 0 failed
npm run build clean (tsc + vite)
```

## Files changed

```
src-tauri/src/alarm.rs        src-tauri/src/lib.rs         src/format.test.ts
src-tauri/src/diagnostics.rs  src-tauri/src/quota.rs        src/main.ts
src-tauri/src/key.rs          src-tauri/src/session.rs      src/quota.ts
src-tauri/src/settings.rs      src-tauri/src/state.rs        src/quota.test.ts
src-tauri/src/test_support.rs src-tauri/src/tray.rs         src/watch-row.ts
src-tauri/tauri.conf.json     index.html                   src/watch-row.test.ts
                                                             src/style.css
deleted: src/assets/vite.svg, src/assets/tauri.svg, src/assets/typescript.svg
```

## Notes on the choices

* **The key precedence (B10) was surfaced, not inverted.** The design spec
  (`docs/superpowers/specs/2026-12-02-minimax-usage-widget-design.md:212`
  and `:906`) says that `MINIMAX_WIDGET_KEY` wins, so the precedence was kept
  and the override is now visible on the card instead of silent.
* **A3 uses the "missing for several polls" rule** (three consecutive
  misses) with a separate `armed` flag, as the brief allows either way.
* **B4 detects a rotation as a shrink** — the transcript is shorter than the
  offset the tailer reached — because that is what a rotation looks like on
  disk.
* **No new dependency.** The chime plays through the `windows` crate's own
  `PlaySoundW` binding; nothing was added to `Cargo.toml`.

## Not done, and why

* The card's **visual design** was not touched (Part E), nor was the
  completion trigger in `session.rs`, nor the backend's `WatchView` shape.
* The frontend has no DOM test framework (Task 13 M6 is out of scope), so two
  pure-DOM behaviours have no automated test: the `#key-error` line of D1 and
  the fill of D3. Everything behind them is tested — D3's `over` flag in Rust
  and D5/D6/D7's policy in `src/watch-row.test.ts`.
* The old `printwin.py` and `winscan2.py` probes match the window by its
  exact title, which no longer works now that the title carries the error
  message. Three new probes do the work, all under
  `.superpowers/sdd/2026-12-02-minimax-usage-widget/` (the directory is
  git-ignored, so they are not part of the commits):
  * `probe_window.py` — the rects, the scale, the work area, the style bits
    and a `PrintWindow` capture.
  * `probe_screen.py` — a capture of the widget **on the screen**, which is
    the only way to tell whether the corners really are see-through.
  * `probe_edges.py` — the pixels inside the widget's corners next to the
    pixels just outside them.
* The installer could not be rebuilt in this sandbox: the NSIS step of
  `npm run tauri build` fails while downloading `nsis_tauri_utils.zip`
  ("Access is denied.") and the MSI fails to install (1603). The measurement
  was taken with the release binary copied over the installed one. Nothing
  in the project's own build or install path was changed for this.

## Self-review

* Every item of Parts A, B, C and D was re-read against the brief after the
  implementation and is listed above.
* The diff was read back in full. Two things were found and fixed during the
  review: the countdown boundary tests were missing the two ends of the
  seven-day cap (added), and the watch row's error policy lived in
  `src/main.ts`, where it could not be tested (moved into
  `src/watch-row.ts` as `watchErrorAfter()`).
* One `Edit` call was silently corrupted by the tooling during the work
  (it reported success and changed nothing); every edit after that was
  verified with a search before it was relied on.
* The crate is not `rustfmt`-clean, and it was not clean at the base commit
  either; the wave did not reformat it, so the diff stays readable.
* The runtime measurement found a defect that no unit test could have found:
  the hand-written sound import of B9 named a function `winmm.dll` does not
  export, and the app could not start. The sound is now played through the
  `windows` crate's own binding. The import table of the new binary was
  checked against the DLLs on the machine before the measurement was taken.
* The runtime measurement also found a regression of the C2 fix: setting the
  tool window style from inside the window event handler made the window come
  up hidden (Tauri rewrites the window styles whenever a window flag changes,
  and the handler ran in the middle of that). The style is now set when the
  window is created and again after every `show_widget()`, and the event
  handler only acknowledges the alarm (commit `fa31386`). The final
  measurement confirms the window is visible (`IsWindowVisible = 1`) with
  `WS_EX_TOOLWINDOW` set.
