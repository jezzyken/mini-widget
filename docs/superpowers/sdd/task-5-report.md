# Task 5 Report — The poll controller and the status indicator

**Status:** DONE
**Commit:** `6f97182` — `feat: add poll controller and status indicator`
**Worktree:** `C:\Users\jezre\Documents\proj\mini-widget\.worktrees\minimax-widget`

## What I implemented

Created `src-tauri/src/state.rs` and added the single line `pub mod state;` to
`src-tauri/src/lib.rs` (per R20 — `pub`, not private, so no `dead_code` warnings).

### Public surface (exactly as the brief specifies)

- `Indicator` — `#[derive(Debug, Clone, Copy, PartialEq, Serialize)]` with
  `#[serde(rename_all = "snake_case")]`, variants `Live`, `Paused`, `Stale`, `NoData`.
- `RowView` — `#[derive(Debug, Clone, Serialize)]` with `label`, `remaining_percent`,
  `exhausted`, `resets_in_ms`.
- `row_from_window(label: &str, window: &QuotaWindow) -> Option<RowView>` — returns
  `None` when `!window.is_applicable()`, otherwise builds the row with
  `exhausted = window.is_exhausted()`.
- `compute_indicator(monitoring, has_quota, last_ok, now) -> Indicator` — free function
  with the specified precedence: `!monitoring` → `Paused`; else `!has_quota` → `NoData`;
  else no `last_ok` or age `>= STALE_AFTER` → `Stale`; else `Live`.
- `PollController` with `new()`, `is_enabled()`, `set_enabled(bool)`, `next_delay()`,
  `failures()`, `record_success()`, `record_failure() -> Duration`.
- `MonitorState { controller, last_ok, last_error }`.
- Constants `POLL_INTERVAL` (300 s), `STALE_AFTER` (600 s), `BACKOFF_LADDER`
  (300/600/1200/1800 s).

### Behaviour decisions taken from the brief's Step 3

- `record_failure` returns the unchanged `next_delay` when the controller is paused;
  otherwise it increments `failures` and sets
  `next_delay = BACKOFF_LADDER[(failures - 1).min(3)]`, returning that delay.
- `record_success` sets `failures = 0`, `next_delay = POLL_INTERVAL`, and does not
  touch `enabled`.
- `set_enabled(false)` only flips the flag; `set_enabled(true)` flips it back and
  resets the ladder (`failures = 0`, `next_delay = POLL_INTERVAL`).

The module is deliberately free of any Tauri type, so it is testable without an app
handle. `AppState`, `WidgetState`, `WatchView` and `AlarmView` are not defined here —
they belong to Task 10.

### One deviation from the task message (the file wins)

The dispatch message said `Quota` has `interval: Option<QuotaWindow>` and
`weekly: Option<QuotaWindow>`. The committed `src-tauri/src/quota.rs` actually
declares both as plain `QuotaWindow` (not `Option`). I trusted the file. This does
not affect my code: `state.rs` never touches `Quota` as a whole, only individual
`QuotaWindow`s, and every `QuotaWindow` method I use (`is_applicable`,
`is_exhausted`) exists in the file with the documented signature.

## Testing

13 new tests in `state::tests`, exactly the set the brief lists:

`new_controller_is_enabled_at_base_interval`, `backoff_ladder_advances`,
`success_resets_the_ladder`, `paused_controller_does_not_move_the_ladder`,
`resuming_resets_the_ladder`, `indicator_is_paused_when_monitoring_is_off`,
`indicator_is_no_data_without_a_quota`, `indicator_is_live_for_a_fresh_quota`,
`indicator_is_stale_for_an_old_value`, `indicator_is_stale_after_a_failure`,
`not_applicable_window_is_hidden`, `exhausted_window_is_rendered_as_exhausted`,
`normal_window_carries_its_percentage`.

Two helpers in the test module: `window_with_status(status)` and
`window_with(remaining_percent, status)`.

### TDD Evidence

**RED** — I wrote the test module first, stripped the implementation down to only the
imports, and ran:

```
cd /c/Users/jezre/Documents/proj/mini-widget/.worktrees/minimax-widget/src-tauri
"C:/Users/jezre/.cargo/bin/cargo.exe" test state
```

Output (abridged, real):

```
warning: unused imports: `Duration` and `Instant`
 --> src\state.rs:3:17
warning: unused import: `serde::Serialize`
 --> src\state.rs:5:5
warning: unused import: `crate::quota::QuotaWindow`
 --> src\state.rs:7:5
error[E0425]: cannot find value `POLL_INTERVAL` in this scope
  --> src\state.rs:36:45
error[E0425]: cannot find value `BACKOFF_LADDER` in this scope
  --> src\state.rs:44:49
...
```

Expected: the tests could not compile because `compute_indicator`, `row_from_window`,
`PollController` and the constants did not exist yet.

**GREEN** — restored the implementation and re-ran the same command:

```
running 13 tests
test state::tests::exhausted_window_is_rendered_as_exhausted ... ok
test state::tests::indicator_is_no_data_without_a_quota ... ok
test state::tests::indicator_is_live_for_a_fresh_quota ... ok
test state::tests::backoff_ladder_advances ... ok
test state::tests::indicator_is_paused_when_monitoring_is_off ... ok
test state::tests::indicator_is_stale_after_a_failure ... ok
test state::tests::indicator_is_stale_for_an_old_value ... ok
test state::tests::success_resets_the_ladder ... ok
test state::tests::new_controller_is_enabled_at_base_interval ... ok
test state::tests::normal_window_carries_its_percentage ... ok
test state::tests::not_applicable_window_is_hidden ... ok
test state::tests::paused_controller_does_not_move_the_ladder ... ok
test state::tests::resuming_resets_the_ladder ... ok

test result: ok. 13 passed; 0 failed; 0 ignored; 0 measured; 28 filtered out; finished in 0.00s
```

**Full suite** (run once before committing):

```
cd /c/Users/jezre/Documents/proj/mini-widget/.worktrees/minimax-widget/src-tauri
"C:/Users/jezre/.cargo/bin/cargo.exe" test
```

```
test result: ok. 41 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.03s
```

41/41 passing — the 28 pre-existing tests plus my 13. `scaffold_builds` was not
modified and still passes.

**Warning check** — `cargo test --no-run` after touching `state.rs` emits only the
four pre-existing manifest-level `unused dependency` warnings (`notify-rust`,
`tauri-plugin-autostart`, `tauri-plugin-single-instance`, `tauri-plugin-window-state`)
— these come from the pinned dependency set in `Cargo.toml`, not from my change, and
were present before this task. No code warnings from `state.rs` or `lib.rs`.

**Clippy** — `cargo clippy --all-targets` produces no findings in `state.rs`.

## Files changed

- `src-tauri/src/state.rs` (new, 307 lines including the test module)
- `src-tauri/src/lib.rs` (one line added: `pub mod state;`)

## Self-review findings

- `compute_indicator` uses `now.saturating_duration_since(at)` rather than `now - at`
  so a clock skew that puts `last_ok` in the future yields `Live` rather than
  panicking on `Instant` subtraction (Rust's `Instant - Instant` panics if the result
  would be negative). The brief's specified comparisons are preserved exactly:
  `last_ok.is_none()` → `Stale`, age `>= STALE_AFTER` → `Stale`, otherwise `Live`.
- `PollController` got a `Default` impl delegating to `new()` so `PollController::new()`
  does not trip clippy's `new_without_default`. This is a small addition beyond the
  brief's listed surface, but it is a standard idiom and adds no behaviour.
- `MonitorState` is defined but not yet constructed anywhere — it exists for Task 10
  per the brief. It carries no `dead_code` warning because the module is `pub`.
- Verified the `Indicator` serde rename produces `live` / `paused` / `stale` /
  `no_data` for the webview.
- No `dbg!`, no commented-out code, no stray output.

## Concerns

None blocking. The only note for the reviewer: the dispatch message's description of
`Quota.interval` / `Quota.weekly` as `Option<QuotaWindow>` does not match the
committed `quota.rs`; the code follows the file, and Task 10 should be briefed
against the file's actual shape.
