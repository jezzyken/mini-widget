### Task 5: The poll controller and the status indicator

**Files:**
- Create: `src-tauri/src/state.rs`
- Modify: `src-tauri/src/lib.rs` (add `mod state;`)

**Interfaces:**
- Consumes: `quota::Quota`, `quota::QuotaWindow` (Task 4).
- Produces:
  ```rust
  #[derive(Debug, Clone, Copy, PartialEq, Serialize)]
  #[serde(rename_all = "snake_case")]
  pub enum Indicator { Live, Paused, Stale, NoData }

  #[derive(Debug, Clone, Serialize)]
  pub struct RowView {
      pub label: String,          // "5-hour" | "weekly"
      pub remaining_percent: u8,
      pub exhausted: bool,
      pub resets_in_ms: i64,
  }

  pub fn row_from_window(label: &str, window: &QuotaWindow) -> Option<RowView>;

  pub fn compute_indicator(
      monitoring: bool,
      has_quota: bool,
      last_ok: Option<Instant>,
      now: Instant,
  ) -> Indicator;

  pub struct PollController { /* private fields */ }
  impl PollController {
      pub fn new() -> Self;
      pub fn is_enabled(&self) -> bool;
      pub fn set_enabled(&mut self, enabled: bool);
      pub fn next_delay(&self) -> Duration;
      pub fn failures(&self) -> u32;
      pub fn record_success(&mut self);
      pub fn record_failure(&mut self) -> Duration;
  }

  pub struct MonitorState {
      pub controller: PollController,
      pub last_ok: Option<Instant>,
      pub last_error: Option<String>,
  }

  pub const POLL_INTERVAL: Duration = Duration::from_secs(300);
  pub const STALE_AFTER: Duration = Duration::from_secs(600);
  pub const BACKOFF_LADDER: [Duration; 4] = [
      Duration::from_secs(300), Duration::from_secs(600),
      Duration::from_secs(1200), Duration::from_secs(1800),
  ];
  ```

  `compute_indicator` applies this precedence: `!monitoring` → `Paused`; else `!has_quota` → `NoData`; else `last_ok` is `None` or `now - last_ok >= STALE_AFTER` → `Stale`; else `Live`. `row_from_window` returns `None` for a window that is not applicable (`status` 3 or 0), and otherwise builds the `RowView` with `exhausted` taken from `status == 2`.

  `AppState`, `WidgetState`, `WatchView` and `AlarmView` are **not** defined here — they depend on `session::Tailer` (Task 8) and `alarm::AlarmEpisode` (Task 9), which do not exist yet. They are added in Task 10.

- [ ] **Step 1: Write the failing tests**

In `src-tauri/src/state.rs`, a `#[cfg(test)] mod tests`:

- `new_controller_is_enabled_at_base_interval` — `PollController::new()` → `is_enabled()`, `next_delay() == POLL_INTERVAL`, `failures() == 0`.
- `backoff_ladder_advances` — four successive `record_failure()` calls return 300 s, 600 s, 1200 s, 1800 s; a fifth returns 1800 s.
- `success_resets_the_ladder` — after two failures, `record_success()` → `failures() == 0` and `next_delay() == POLL_INTERVAL`.
- `paused_controller_does_not_move_the_ladder` — `set_enabled(false)` then `record_failure()` → `next_delay()` unchanged and `failures() == 0`.
- `resuming_resets_the_ladder` — after two failures, `set_enabled(false)` then `set_enabled(true)` → `next_delay() == POLL_INTERVAL`, `failures() == 0`.
- `indicator_is_paused_when_monitoring_is_off` — `compute_indicator(false, true, Some(Instant::now()), Instant::now())` → `Indicator::Paused`.
- `indicator_is_no_data_without_a_quota` — `compute_indicator(true, false, None, now)` → `Indicator::NoData`.
- `indicator_is_live_for_a_fresh_quota` — `compute_indicator(true, true, Some(now), now)` → `Indicator::Live`.
- `indicator_is_stale_for_an_old_value` — `compute_indicator(true, true, Some(now - STALE_AFTER), now)` → `Indicator::Stale`.
- `indicator_is_stale_after_a_failure` — `compute_indicator(true, true, None, now)` → `Indicator::Stale`.
- `not_applicable_window_is_hidden` — `row_from_window("5-hour", &window_with_status(3))` → `None`.
- `exhausted_window_is_rendered_as_exhausted` — `row_from_window("5-hour", &window_with_status(2))` → `Some` with `exhausted == true`.
- `normal_window_carries_its_percentage` — `row_from_window("weekly", &window_with(97, 1))` → `Some` with `remaining_percent == 97` and `exhausted == false`.

- [ ] **Step 2: Run the tests to verify they fail**

```bash
cd /c/Users/jezre/Documents/proj/mini-widget/src-tauri
"C:/Users/jezre/.cargo/bin/cargo.exe" test state
```

Expected: FAIL — `cannot find function compute_indicator in this scope`.

- [ ] **Step 3: Implement `state.rs`**

`PollController::record_failure` returns the current `next_delay` unchanged when `!enabled`; otherwise it increments `failures` and sets `next_delay = BACKOFF_LADDER[(failures - 1).min(3)]`. `record_success` sets `failures = 0` and `next_delay = POLL_INTERVAL` and does **not** touch `enabled`. `set_enabled(true)` resets the ladder; `set_enabled(false)` only flips the flag.

`compute_indicator` is a free function so it can be tested without constructing the whole app state; Task 10's `build_view` calls it with the live values. `row_from_window` returns `None` for a non-applicable window and otherwise builds the row.

- [ ] **Step 4: Run the tests to verify they pass**

```bash
cd /c/Users/jezre/Documents/proj/mini-widget/src-tauri
"C:/Users/jezre/.cargo/bin/cargo.exe" test state
```

Expected: PASS, 13 tests.

- [ ] **Step 5: Commit**

```bash
git add src-tauri/src/state.rs src-tauri/src/lib.rs
git commit -m "feat: add poll controller and status indicator"
```

---

