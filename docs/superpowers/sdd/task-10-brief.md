### Task 10: The app view types and the wiring — plugins, commands and the three background loops

**Files:**
- Modify: `src-tauri/src/state.rs` (add the view types and `AppState`)
- Modify: `src-tauri/src/lib.rs`

**Interfaces:**
- Consumes: `settings` (Task 2), `key` (Task 3), `quota` (Task 4), `state`'s controller and indicator (Task 5), `session` (Tasks 6–8), `alarm` (Task 9).
- Produces, in `src-tauri/src/state.rs`:
  ```rust
  #[derive(Debug, Clone, Copy, PartialEq, Serialize)]
  #[serde(rename_all = "snake_case")]
  pub enum WatchState { NotWatched, Watching, Alarm, Ended, NotFound }

  #[derive(Debug, Clone, Serialize)]
  pub struct WatchView {
      pub state: WatchState,
      pub short_id: Option<String>,
      pub title: Option<String>,
      pub turns: u32,
  }

  #[derive(Debug, Clone, Serialize)]
  pub struct AlarmView {
      pub turns: u32,
      pub title: Option<String>,
      pub excerpt: String,
  }

  #[derive(Debug, Clone, Serialize)]
  pub struct WidgetState {
      pub indicator: Indicator,
      pub interval: Option<RowView>,
      pub weekly: Option<RowView>,
      pub watch: WatchView,
      pub alarm: Option<AlarmView>,
      pub has_key: bool,
      pub monitoring: bool,
  }

  pub struct WatchRuntime {
      pub state: WatchState,
      pub session_id: Option<String>,
      pub path: Option<PathBuf>,
      pub tailer: Option<Tailer>,
      pub title: Option<String>,
  }

  pub struct AppState {
      pub key: Mutex<Option<String>>,
      pub settings: Mutex<Settings>,
      pub quota: Mutex<Option<Quota>>,
      pub monitor: Mutex<MonitorState>,
      pub watch: Mutex<WatchRuntime>,
      pub alarm: Mutex<AlarmEpisode>,
  }

  impl AppState {
      pub fn new(settings: Settings, key: Option<String>) -> AppState;
      pub fn build_view(&self, now: Instant) -> WidgetState;
  }
  ```
  `AppState::new` takes the key as a parameter rather than resolving it, so tests never touch the real `~/.claude/settings.json`. `run()` passes `key::resolve_default()`.

- Produces, in `src-tauri/src/lib.rs`: `pub fn run()` and the Tauri commands
  ```rust
  #[tauri::command] fn get_state(app: AppHandle) -> WidgetState;
  #[tauri::command] fn save_key(app: AppHandle, key: String) -> Result<WidgetState, String>;
  #[tauri::command] fn set_monitoring(app: AppHandle, enabled: bool) -> WidgetState;
  #[tauri::command] fn watch_session(app: AppHandle, session_id: String) -> Result<WidgetState, String>;
  #[tauri::command] fn unwatch_session(app: AppHandle) -> WidgetState;
  #[tauri::command] fn ack_alarm(app: AppHandle) -> WidgetState;
  #[tauri::command] fn latest_session_id(app: AppHandle) -> Option<String>;
  #[tauri::command] fn refresh_now(app: AppHandle) -> Result<(), String>;
  ```
  Tauri converts snake_case command arguments to camelCase in JavaScript, so `session_id` is `sessionId` on the frontend.

  The app emits exactly **one** event, `"widget-state"`, whose payload is a `WidgetState`. (The spec's diagram shows three events — `quota`, `watch`, `alarm`; one composed event removes the need to merge three partial updates on the frontend and is the only deviation from the diagram.)

- [ ] **Step 1: Write the failing tests**

Add to `src-tauri/src/state.rs` a `#[cfg(test)] mod tests` block:

- `paused_indicator_wins_over_a_fresh_quota` — an `AppState` with monitoring off and a fresh quota → `build_view(now).indicator == Indicator::Paused`.
- `build_view_reports_both_quota_rows` — a stored quota → the view's `interval` and `weekly` are `Some`.
- `build_view_omits_a_non_applicable_row` — a quota whose weekly window has `status = 3` → the view's `weekly` is `None` and `interval` is `Some`.
- `build_view_reports_the_short_id_and_turns` — a watch runtime with `session_id = Some("e7bf25f2-dc2b-…")` and `state = Watching` → the view's `watch.short_id == Some("e7bf25f2")` and `watch.state == WatchState::Watching`.
- `alarm_wins_over_the_watch_state` — the watch state is `Ended` and the alarm is ringing → the view's `watch.state == WatchState::Alarm` and `view.alarm.is_some()`.
- `watching_a_session_does_not_change_the_monitor` — enabling a watch leaves `monitor.controller.is_enabled()` and `monitor.controller.next_delay()` untouched.

- [ ] **Step 2: Run the tests to verify they fail**

```bash
cd /c/Users/jezre/Documents/proj/mini-widget/src-tauri
"C:/Users/jezre/.cargo/bin/cargo.exe" test state
```

Expected: FAIL — `cannot find function build_view in this scope`.

- [ ] **Step 3: Implement the view types in `state.rs`**

`build_view` assembles the `WidgetState`: the indicator from `compute_indicator(monitoring, quota.is_some(), last_ok, now)`; the two rows from the stored quota via `row_from_window("5-hour", &q.interval)` and `row_from_window("weekly", &q.weekly)`; the watch view from the watch runtime, with `WatchState::Alarm` taking precedence over every other watch state; and the alarm view present only while the alarm is ringing.

- [ ] **Step 4: Implement `lib.rs`**

`run()` registers, in order: `tauri_plugin_single_instance::init(|app, _args, _cwd| { focus the main window })`, `tauri_plugin_window_state::Builder::default().build()`, `tauri_plugin_opener::init()`, `tauri_plugin_autostart::init(MacosLauncher::LaunchAgent, None)`. Then `.manage(AppState::new(Settings::load(), key::resolve_default()))`, then `.setup(...)`, then `.invoke_handler(tauri::generate_handler![...])`.

`setup` creates the tray (Task 14), writes the chime file to `%TEMP%`, spawns the three loops, and emits the initial state.

**Poll loop** — `tauri::async_runtime::spawn`, using `tokio::time::interval(POLL_INTERVAL)` created once (which anchors the ticks to launch) with `MissedTickBehavior::Delay`. Each tick: read `controller.is_enabled()`; if false, `continue` without a request and without touching the ladder. Otherwise, if a backoff deadline is in the future, `continue`. Otherwise read the key; if there is no key, emit the state with `has_key == false` and `continue`. Otherwise call `quota::fetch(&key)`; on success store the quota, set `last_ok = Some(now)`, `controller.record_success()`, clear the backoff deadline; on failure set `last_error`, `controller.record_failure()`, and set the backoff deadline to `now + controller.next_delay()`.

**Watch loop** — `tauri::async_runtime::spawn`, `tokio::time::interval(Duration::from_secs(2))`. Each tick: take the watch runtime out of the mutex. If it has a tailer, call `tailer.poll()`. If `result.missing`, set the watch state to `Ended` (and leave the tailer in place — the alarm is untouched by this). If `result.reset`, ignore the lines for alarm purposes. Otherwise, for each line: if `session::title_from_line(&line)` yields a title, update the stored title; if `session::completion_from_line(&line)` yields a completion, fire the alarm (see below). Put the runtime back.

**Firing the alarm** — when a completion is detected: lock the alarm, call `alarm.fire(title, completion.excerpt, Instant::now())`; if it returned `true`, this is a new episode → play the chime immediately and show the toast once. Then emit the new `widget-state`.

**Alarm loop** — `tauri::async_runtime::spawn`, `tokio::time::interval(Duration::from_secs(1))`. Each tick: lock the alarm, check `alarm.due(Instant::now())`; if true, `alarm.mark_chimed(now)` and remember that a chime is due; drop the lock; if a chime is due, call `alarm::play_chime(&chime_path)` and ignore a failure (the alarm still shows on the card).

- [ ] **Step 5: Implement the commands**

Each command locks the state it needs, mutates it, and returns `app.state::<AppState>().build_view(Instant::now())`; the caller then emits `"widget-state"`.

- `save_key` — trims the key, writes it into `settings.api_key`, saves the settings, sets `state.key`, and returns the view. It must **not** re-enable monitoring.
- `set_monitoring` — calls `controller.set_enabled(enabled)` and persists `monitoring_enabled` into the settings. When `enabled` is true the ladder is reset.
- `watch_session` — trims the id; calls `session::resolve_session(&session::projects_root(), &id)`. On error, returns `Err(message)` **without** touching an existing watch. On success: builds a `Tailer::new(path)` (arming at EOF), reads the title with `session::read_title`, stores the id, path, tailer and title, sets the state to `Watching`, persists `watched_session_id`, and returns the view. A watch restored from the settings at startup goes through the same path, so it also arms at EOF.
- `unwatch_session` — clears the id, path, tailer and title, sets the state to `NotWatched`, persists `watched_session_id = None`, and **also acknowledges the alarm**.
- `ack_alarm` — calls `alarm.acknowledge()` and returns the view. It is idempotent.
- `refresh_now` — performs exactly one `quota::fetch` with the current key, stores the result on success, calls `controller.record_success()`, and **does not** change `controller.is_enabled()`. It returns `Err` when there is no key or the fetch failed.

- [ ] **Step 6: Verify the build and the existing tests**

```bash
cd /c/Users/jezre/Documents/proj/mini-widget/src-tauri
"C:/Users/jezre/.cargo/bin/cargo.exe" test
```

Expected: every test from Tasks 2–9 passes and the crate compiles.

- [ ] **Step 7: Commit**

```bash
git add src-tauri/src/lib.rs src-tauri/src/state.rs
git commit -m "feat: add widget view types, commands and background loops"
```

---

