# Task 14 — The tray icon and menu

Status: **DONE**
Commit: `4177558 feat: add tray icon and menu` (branch `feature/minimax-widget`, worktree
`.worktrees/minimax-widget`)

## What I implemented

### The tray icon and menu (`src-tauri/src/lib.rs`)

* The eight menu items of the brief, built with `MenuItem::with_id` / `CheckMenuItem::with_id`
  and assembled with `Menu::with_items`:
  `toggle`, `refresh`, `monitoring` (check), `watched`, `stop-alarm`, `console`,
  `autostart` (check), `quit`.
* The tray icon itself: `TrayIconBuilder` with the app's `default_window_icon()` (cloned; no
  `Image::from_bytes`, whose feature is not enabled), the tooltip `MiniMax usage`,
  `show_menu_on_left_click(false)`, `on_menu_event` and `on_tray_icon_event`.
  The handler is registered **only** on the tray builder, never on `tauri::Builder::on_menu_event`,
  so a click is handled once.
* A left click on the icon (`MouseButton::Left` + `MouseButtonState::Up`) toggles the window.
* **R4**: the live handles live in their own managed state, `Mutex<Option<TrayUi>>`, registered
  with `app.manage(...)` in `setup`. `AppState` keeps its six fields and `build_view`'s signature
  exactly as they were.
* **R5**: no clipboard copying (no new dependency). The `watched` item is informational: its label
  is `Watched session: <short id> — "<title>"` or `Watched session: none`, it is disabled while
  nothing is watched, and clicking it shows and focuses the widget.
* **R8**: showing the card acknowledges a ringing alarm. `show_widget` calls the same
  `acknowledge_alarm` that the `ack_alarm` command uses, so the `toggle` item (when it shows the
  window) and the `watched` item both acknowledge.
* The `monitoring` check reflects `PollController::is_enabled()`; toggling it calls
  `apply_monitoring`, which sets the controller and persists `monitoring_enabled`.
* The `autostart` check reflects the autostart plugin's `is_enabled()`; toggling it calls
  `enable()` / `disable()` on the plugin (login-time, never a hand-written registry key) and then
  re-publishes, which puts the check back where the plugin says it belongs.
* The `refresh` item runs one poll through the shared `refresh_quota` helper and does not
  re-enable monitoring.
* The `console` item opens `https://platform.minimax.io/console/usage` through the opener plugin;
  `quit` calls `app.exit(0)`.
* The tray stays in sync with the widget: the single `publish(...)` now also calls
  `refresh_tray(...)`, and every state change (poll loop, watch loop, every command) goes through
  `publish`. `refresh_tray` sets the `toggle` label from the real window visibility, the
  `monitoring` check from the widget's state, the `watched` label and enabled state from the
  watch, the `stop-alarm` enabled state from the ringing alarm, and the `autostart` check from the
  plugin.

### Fix 1 (R45) — the countdown must not jump forward (`src-tauri/src/state.rs`)

`build_view(&self, now: Instant)` now computes the time that passed since the last successful
poll and takes it off both countdowns, so every emission carries an emission-relative remaining
time:

```rust
let elapsed_ms = last_ok
    .map(|at| now.saturating_duration_since(at).as_millis() as i64)
    .unwrap_or(0);
```

`last_ok` is read out of the monitor lock into a local and the guard is released before the quota
mutex is taken, so the six mutexes of `AppState` are still never held two at a time. The rows are
aged with `saturating_sub`. The pinned `RowView` interface and the frontend's formula were not
touched, and no wall-clock time was introduced — the monotonic `Instant` is used.

### Fix 2 (R44a) — a failed manual refresh still emits (`src-tauri/src/lib.rs`)

The body of `refresh_now` moved into `async fn refresh_quota(app)`, which is now shared with the
tray's `refresh` item. On the error path the monitor is updated, the view is **published** (so the
card and the tray show the failure right away), and only then is the error returned.

### Fix 3 (R44b) — no alarm for a session that was just un-watched (`src-tauri/src/state.rs`)

`AppState::fire_alarm(session_id, title, excerpt, now)` takes the **alarm** lock first and then
re-checks, still under that lock, that the watch is still armed and still points at the session
the completions were collected for (`AppState::watch_is_armed`). If it is not, the completions are
dropped, the watch is not resurrected and the alarm state is left untouched. The watch loop now
captures the watched session id while it holds the watch lock and passes it to `fire_alarm`.

The alarm-then-watch order is the only nesting in the crate (no path takes the watch first and the
alarm second), so the two locks cannot deadlock.

## What I tested and the results

| Command | Result |
| --- | --- |
| `npm run build` | built in 167 ms |
| `C:/Users/jezre/.cargo/bin/cargo.exe test` | `test result: ok. 100 passed; 0 failed; 0 ignored` (plus the two empty suites) |
| `C:/Users/jezre/.cargo/bin/cargo.exe clippy --all-targets` | 1 warning — the pre-existing `chunks_exact` one in `src/alarm.rs`; no new warnings |
| `C:/Users/jezre/.cargo/bin/cargo.exe build` | finished, no warnings |

New tests (all in `src-tauri/src/state.rs`):

* `the_countdown_is_relative_to_the_moment_of_the_emission` — a quota fetched 60 s ago is emitted
  with `13_807_397 - 60_000` ms left on both rows.
* `a_fresh_quota_keeps_its_countdown` — a quota fetched now keeps `13_807_397` ms.
* `a_completion_of_the_watched_session_rings_the_alarm` — the alarm rings for the watched session.
* `a_completion_of_a_session_that_was_unwatched_does_not_ring_the_alarm` — the alarm stays silent
  when the session was un-watched after the completions were collected.

The tray itself cannot be exercised without a live app, so its behaviour is covered by the
compilation and by the state that `refresh_tray` is fed; the two fix tests cover the backend rules.

## TDD evidence

### RED — Fix 1 (the countdown)

The original `state.rs` plus only the new countdown test:

```
$ cd src-tauri && C:/Users/jezre/.cargo/bin/cargo.exe test --lib state::
   Compiling minimax-usage-widget v0.1.0
test state::tests::the_countdown_is_relative_to_the_moment_of_the_emission ... FAILED

---- state::tests::the_countdown_is_relative_to_the_moment_of_the_emission stdout ----
thread 'state::tests::the_countdown_is_relative_to_the_moment_of_the_emission' panicked at src\state.rs:645:9:
assertion `left == right` failed
  left: 13807397
 right: 13747397
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace

test result: FAILED. 20 passed; 1 failed; 0 ignored; 0 measured; 76 filtered out
```

The failure is the expected one: the row still carried the API's snapshot value `13_807_397`
instead of the value that is true 60 s later (`13_747_397`).

### RED — Fix 3 (the un-watched session)

The original `state.rs` plus only the new test:

```
$ cd src-tauri && C:/Users/jezre/.cargo/bin/cargo.exe test --lib state::
   Compiling minimax-usage-widget v0.1.0
error[E0599]: no method named `fire_alarm` found for struct `state::AppState` in the current scope
   --> src\state.rs:647:25
    |
266 | pub struct AppState {
    | ------------------- method `fire_alarm` not found for this struct
...
647 |         let fired = app.fire_alarm(
    |                         ^^^^^^^^^^ method not found in `state::AppState`
error: could not compile `minimax-usage-widget` (lib test) due to 1 previous error
```

The behaviour did not exist yet: there was no way to fire an alarm that knew which session it was
firing for, so the re-check was impossible.

### GREEN

After the implementation:

```
$ cd src-tauri && C:/Users/jezre/.cargo/bin/cargo.exe test --lib state::
test state::tests::the_countdown_is_relative_to_the_moment_of_the_emission ... ok
test state::tests::a_fresh_quota_keeps_its_countdown ... ok
test state::tests::a_completion_of_the_watched_session_rings_the_alarm ... ok
test state::tests::a_completion_of_a_session_that_was_unwatched_does_not_ring_the_alarm ... ok
...
test result: ok. 24 passed; 0 failed; 0 ignored; 0 measured; 76 filtered out; finished in 0.00s
```

And the whole suite before the commit:

```
$ cd src-tauri && C:/Users/jezre/.cargo/bin/cargo.exe test
test result: ok. 100 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.40s
```

## Files changed

* `src-tauri/src/lib.rs` — the tray (items, builder, handlers, the managed `TrayUi` state, the
  refresh of the menu), `refresh_quota` with the publishing error path, the watch loop's use of
  `fire_alarm`, `publish` refreshing the tray, and the small de-duplication of
  `set_monitoring` / `ack_alarm` / `unwatch_session` onto `apply_monitoring` /
  `acknowledge_alarm`.
* `src-tauri/src/state.rs` — `age_row` and the emission-relative countdowns in `build_view`,
  `watch_is_armed` and `fire_alarm` on `AppState`, and the four new tests.

Nothing else was touched: no dependency was added, `Cargo.lock` was not regenerated, the frontend
was not changed, and `dist/` and `src-tauri/icons/` were not committed.

## Self-review findings

* The first version of the watch-loop change read the watched session id with a `let mut` that was
  overwritten inside the block, which produced a warning. The id is now the value of the block, so
  it is read under the same lock as the completions.
* `TrayUi` originally kept the handles of the items that never change (`refresh`, `console`,
  `quit`), which produced dead-code warnings. Only the items whose label or check state changes
  are kept now; the others live in the menu itself.
* The `set_monitoring` and `ack_alarm` commands duplicated the logic that the tray needs. They now
  call `apply_monitoring` and `acknowledge_alarm`, so there is one place that turns the polling on
  and off and one place that acknowledges the alarm.
* The tray's items are cloned out of their mutex before they are read or changed: changing a label
  waits for the main thread, and holding the lock across that wait could deadlock against a
  command that runs on the main thread.
* The menu handler is registered on the tray builder only, so no click is handled twice.

## Issues or concerns

* The tray was not exercised against a live Windows desktop in this environment (no interactive
  terminal, and `npm run tauri dev` is forbidden), so the menu was verified by compilation, by the
  review of the pinned Tauri 2.13.0 / muda 0.22.0 sources, and by the state that `refresh_tray`
  is fed. The visual behaviour of the menu (the Windows native menu) and the tray icon's
  appearance are untested at runtime.
* The autostart item reflects the plugin's `is_enabled()`. The plugin is registered with
  `MacosLauncher::LaunchAgent` and no arguments, so on Windows the login item is written to
  `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` by the plugin — the widget itself never
  writes a registry key.
* `refresh_quota` publishes on the error path but not on the "no API key" path, because nothing
  changed in that case.
