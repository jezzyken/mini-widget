# Task 10a report — the widget view types

Scope: the brief's Step 1 (failing tests) and Step 3 (the view types and
`AppState` in `src-tauri/src/state.rs`). Step 4 (`lib.rs` wiring, plugins,
commands, the three background loops) and Step 5 (the commands) were **not**
done — they are Task 10b.

Worktree: `C:\Users\jezre\Documents\proj\mini-widget\.worktrees\minimax-widget`

## What was implemented

All in `src-tauri/src/state.rs`.

### The view types

- `WatchState` enum — `src-tauri/src/state.rs:176` — `NotWatched`, `Watching`,
  `Alarm`, `Ended`, `NotFound`, `snake_case` serde, `Copy + PartialEq`.
- `WatchView` — `src-tauri/src/state.rs:191` — `state`, `short_id`, `title`,
  `turns`.
- `AlarmView` — `src-tauri/src/state.rs:204` — `turns`, `title`, `excerpt`.
- `WidgetState` — `src-tauri/src/state.rs:215` — `indicator`, `interval`,
  `weekly`, `watch`, `alarm`, `has_key`, `monitoring`.
- `WatchRuntime` — `src-tauri/src/state.rs:233` — `state`, `session_id`,
  `path`, `tailer`, `title`. It has a hand-written `new()` plus a `Default`
  impl that delegates to it, matching the file's existing style
  (`PollController` does exactly this). `Tailer` has no `Default`, so
  `Option<Tailer>` starts as `None`.
- `AppState` — `src-tauri/src/state.rs:266` — the six mutexes the brief
  specifies.

### `AppState::new`

`src-tauri/src/state.rs:286`. Takes `settings: Settings` and `key: Option<String>`
so tests never touch `~/.claude/settings.json`. The poll controller is
seeded from `settings.monitoring_enabled` so a persisted "paused" state is
honoured at startup — this is what makes the `paused_indicator_wins_over_a_fresh_quota`
test meaningful (the controller's default is enabled).

### `AppState::build_view`

`src-tauri/src/state.rs:309`. Assembles the view as the brief specifies:

- `indicator` = the existing `compute_indicator(monitoring, has_quota, last_ok, now)`.
- `interval` = `row_from_window("5-hour", &q.interval)`, `weekly` =
  `row_from_window("weekly", &q.weekly)` — the existing function, so a window
  whose status is not 1 or 2 is omitted.
- `monitoring` = `monitor.controller.is_enabled()`; `has_key` =
  `key.lock().unwrap().is_some()`.
- `watch.state` = the runtime's state, except a ringing alarm forces
  `WatchState::Alarm`.
- `watch.short_id` = `session::short_id(&id)` over the runtime's session id.
- `watch.turns` **and** `alarm.turns` both come from the alarm episode's
  `alarm.turns()` — the runtime has no turn counter.
- `alarm` is `Some(AlarmView { .. })` only while `alarm.is_ringing()`;
  `AlarmView.title` is `alarm.title().map(str::to_owned)` and `excerpt` is
  `alarm.excerpt().to_owned()`.

Each mutex is locked and released before the next one is taken (the reads are
scoped blocks that copy out what they need), so `build_view` never holds two
locks at once and cannot deadlock against Task 10b's commands.

### Module doc

`src-tauri/src/state.rs:1` now reads "The poll controller, the status indicator
shown in the card's header, and the view types the frontend renders."

### The seven tests

All added to the existing `#[cfg(test)] mod tests` block in
`src-tauri/src/state.rs` (the new tests start at `src-tauri/src/state.rs:521`), reusing the
existing `window_with_status` / `window_with` helpers:

| Test | Location |
| --- | --- |
| `paused_indicator_wins_over_a_fresh_quota` | `src-tauri/src/state.rs:535` |
| `build_view_reports_both_quota_rows` | `src-tauri/src/state.rs:551` |
| `build_view_omits_a_non_applicable_row` | `src-tauri/src/state.rs:563` |
| `build_view_reports_the_short_id_and_turns` | `src-tauri/src/state.rs:574` |
| `alarm_wins_over_the_watch_state` | `src-tauri/src/state.rs:592` |
| `watching_a_session_does_not_change_the_monitor` | `src-tauri/src/state.rs:612` |
| `the_cadence_constants_are_what_the_design_pins` | `src-tauri/src/state.rs:632` |

Two local test helpers were added: `quota_with_weekly_status(status)` and
`app_with(settings, key)`.

## RED

Command (from the worktree's `src-tauri`):

```
"C:/Users/jezre/.cargo/bin/cargo.exe" test state
```

Relevant output:

```
error[E0425]: cannot find type `AppState` in this scope
   --> src\state.rs:323:59
    |
323 |     fn app_with(settings: Settings, key: Option<&str>) -> AppState {
    |                                                           ^^^^^^^^ not found in this scope

error[E0433]: cannot find type `AppState` in this scope
error[E0433]: cannot find type `WatchState` in this scope
error: could not compile `minimax-usage-widget` (lib test) due to 6 previous errors; 4 warnings emitted
```

This failure is exactly the expected one: the seven tests were written first
and the types they need (`AppState`, `WatchState`, `build_view`) did not exist
yet, so the crate would not compile. It matches the brief's expectation
("cannot find function `build_view` in this scope" — here the missing items are
the types and the constructor that carry it).

## GREEN

```
"C:/Users/jezre/.cargo/bin/cargo.exe" test state
```

```
running 20 tests
test state::tests::backoff_ladder_advances ... ok
test state::tests::alarm_wins_over_the_watch_state ... ok
test state::tests::build_view_omits_a_non_applicable_row ... ok
test state::tests::build_view_reports_both_quota_rows ... ok
test state::tests::build_view_reports_the_short_id_and_turns ... ok
test state::tests::indicator_is_live_for_a_fresh_quota ... ok
test state::tests::indicator_is_no_data_without_a_quota ... ok
test state::tests::indicator_is_paused_when_monitoring_is_off ... ok
test state::tests::indicator_is_stale_after_a_failure ... ok
test state::tests::indicator_is_stale_for_an_old_value ... ok
test state::tests::new_controller_is_enabled_at_base_interval ... ok
test state::tests::normal_window_carries_its_percentage ... ok
test state::tests::not_applicable_window_is_hidden ... ok
test state::tests::paused_controller_does_not_move_the_ladder ... ok
test state::tests::paused_indicator_wins_over_a_fresh_quota ... ok
test state::tests::resuming_resets_the_ladder ... ok
test state::tests::success_resets_the_ladder ... ok
test state::tests::the_cadence_constants_are_what_the_design_pins ... ok
test state::tests::watching_a_session_does_not_change_the_monitor ... ok
test result: ok. 20 passed; 0 failed; 0 ignored; 0 measured; 76 filtered out; finished in 0.00s
```

13 pre-existing state tests + 7 new ones = 20, all passing.

## Full suite

```
"C:/Users/jezre/.cargo/bin/cargo.exe" test
```

```
running 96 tests
test result: ok. 96 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.60s
```

Doc-tests and the `main.rs` binary target also report 0 failures.

Compiler output during the suite is limited to the manifest-level
unused-dependency warnings that were already there (`tauri-plugin-autostart`,
`tauri-plugin-window-state`; the other two of the four expected warnings,
`notify-rust` and `tauri-plugin-single-instance`, are already consumed by
`alarm.rs` and `lib.rs` respectively). No new warnings, no `dead_code`.

## Files changed

- `src-tauri/src/state.rs` — the view types, `AppState`, `build_view`, and the
  seven tests.

`src-tauri/src/lib.rs` was **not** touched by me. Its working-tree diff is
still only the placeholder line the interrupted Task 10 attempt left
(`.plugin(tauri_plugin_single_instance::init(|_a,_b,_c| {}))`), exactly as
instructed; Task 10b will replace it.

## Commit

```
7052b28 feat: add widget view types
```

The commit body is empty — no `Co-Authored-By` trailer, no AI attribution.

## Self-review findings

- The seven tests assert real behaviour: the paused indicator really wins over
  a fresh quota, a non-applicable weekly window really disappears from the
  view, the alarm state really overrides the watch state, the short id really
  is the first eight characters, and arming a watch really leaves the poll
  controller alone.
- `watch.turns` and `alarm.turns` both read the alarm episode's counter, as
  the brief requires. `build_view_reports_the_short_id_and_turns` asserts
  `watch.turns == 0` (no episode running); `alarm_wins_over_the_watch_state`
  asserts `alarm.turns == 1` and `watch.turns == 1` after one fired turn.
- Two unused imports (`std::path::Path`, `std::sync::MutexGuard`) were left in
  the file by the interrupted Task 10 attempt and produced warnings; I removed
  them, since the brief requires the output to be pristine apart from the
  manifest warnings. `PathBuf` and `Mutex` are both genuinely used now.
- `AppState::new` seeds `PollController` from `settings.monitoring_enabled`.
  This was not spelled out in the brief, but without it a persisted "monitoring
  off" would be lost on restart and the paused test could not be expressed
  through the public API. Flagging it in case Task 10b expects a different
  source of truth.

## Concerns

- The `monitoring_enabled` seeding described above is the only judgement call
  that goes beyond a literal reading of the brief.
- `WatchRuntime::tailer` holds a `Tailer`, which is neither `Clone` nor
  `Debug`; `WatchRuntime` therefore derives nothing. Task 10b will move the
  runtime in and out of its mutex, which works with a non-`Clone` field as
  long as it moves the whole struct (as the brief's watch loop describes).
