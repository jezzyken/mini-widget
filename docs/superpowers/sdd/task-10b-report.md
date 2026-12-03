# Task 10b report — the `lib.rs` wiring

**Status:** DONE
**Scope:** Step 4 (plugins, `setup`, the three background loops) and Step 5 (the eight
commands) of the Task 10 brief. Task 10a (the view types in `state.rs`) was already
committed as `7052b28` and was **not** touched.

**Files changed:** `src-tauri/src/lib.rs` only.

---

## 1. What was implemented

Everything lives in `src-tauri/src/lib.rs`.

### Helpers

| Location | What it does |
| --- | --- |
| `src-tauri/src/lib.rs:28` `emit_view(app, view)` | Emits `"widget-state"` with the view. A failed emit is logged, not fatal. |
| `src-tauri/src/lib.rs:38` `publish(app) -> WidgetState` | Builds the view with `build_view(Instant::now())`, emits it and returns it. Every command ends with this, which is how Ruling R15 ("emit **and** return") is satisfied in one place. |
| `src-tauri/src/lib.rs:50` `start_watch(state, session_id)` | The single path a watch takes. Trims the id, resolves the transcript, and on error returns `Err` **before** the watch mutex is ever touched, so a failed watch leaves an existing watch alone. On success it stores the id, the path, a `Tailer::new(path)` (arming at EOF) and the title read with `session::read_title`, sets `WatchState::Watching`, and persists `watched_session_id`. Both the `watch_session` command and the startup restore go through it (Ruling R27). |

### The eight commands (`src-tauri/src/lib.rs:266`–`src-tauri/src/lib.rs:409`)

| Command | Behaviour |
| --- | --- |
| `get_state` (`:267`) | `publish` — the current view, emitted and returned. |
| `save_key` (`:275`) | Trims the key, writes it into `settings.api_key`, saves the settings, then sets `state.key`. **Does not touch the monitoring.** If the save fails the in-memory key is rolled back and `Err` is returned. |
| `set_monitoring` (`:300`) | `controller.set_enabled(enabled)` (which resets the ladder when turning it on — the existing behaviour, not reimplemented) and persists `monitoring_enabled`. A failed settings save is logged, not fatal (the command returns a plain view). |
| `watch_session` (`:321`) | `start_watch`; on a resolution error returns `Err(message)` without touching the watch. |
| `unwatch_session` (`:332`) | Clears the id, path, tailer and title, sets `WatchState::NotWatched`, persists `watched_session_id = None`, **and acknowledges the alarm**. |
| `ack_alarm` (`:362`) | `alarm.acknowledge()` — idempotent. |
| `latest_session_id` (`:373`) | `session::latest_session_id(&session::projects_root())`. |
| `refresh_now` (`:383`) | Exactly one `quota::fetch` with the current key. Stores the quota, sets `last_ok`, clears `last_error`, calls `controller.record_success()`. It **never** touches `controller.is_enabled()`, so a manual refresh while paused leaves the indicator `PAUSED` (Ruling R9). `Err` when there is no key or the fetch failed. |

`refresh_now` is an `async fn` (the brief writes it as `fn`), because `quota::fetch` is
async and a synchronous command cannot await it. The frontend call is unchanged.

All eight are registered with `tauri::generate_handler![...]` at
`src-tauri/src/lib.rs:465`. Tauri converts `session_id` to `sessionId` in JavaScript.

### `run()` and `setup` (`src-tauri/src/lib.rs:411`)

Plugin order, exactly as the brief asks:

1. `tauri_plugin_single_instance::init(|app, _args, _cwd| …)` — the placeholder
   `init(|_a,_b,_c| {})` is **replaced**; the real callback gets the `"main"`
   webview window and calls `show()`, `unminimize()` and `set_focus()`, handling the
   `Option` gracefully.
2. `tauri_plugin_window_state::Builder::default().build()`
3. `tauri_plugin_opener::init()`
4. `tauri_plugin_autostart::init(MacosLauncher::LaunchAgent, None)`

Then `.manage(AppState::new(Settings::load(), key::resolve_default()))`, then
`.setup(...)`, then `.invoke_handler(...)`.

`setup` (`:428`):

- writes the chime file (`alarm::write_chime(&alarm::chime_path())`, a failure is
  logged and ignored — the alarm still shows on the card);
- calls `alarm::ensure_app_id()` **once** (a failure is logged), so the toast is
  branded as the widget rather than as "Windows PowerShell";
- restores the watched session from the settings **through `start_watch`**, so the
  restored watch also arms at EOF and reads the title (Ruling R27);
- spawns the three loops;
- emits the initial `"widget-state"`.

**No tray code** — `tauri::tray` is not imported anywhere (Ruling R14).

### The three background loops

**Poll loop** (`src-tauri/src/lib.rs:80`) — `tauri::async_runtime::spawn`, with
`tokio::time::interval(POLL_INTERVAL)` created **once** (anchoring the ticks to
launch) and `MissedTickBehavior::Delay`. Each tick:

- `controller.is_enabled()` is false → `continue`: no request, and the ladder is not
  touched;
- a backoff deadline in the future → `continue`;
- no key → emit the state (which carries `has_key == false`) and `continue`;
- otherwise `quota::fetch(&key)`. On success: store the quota, `last_ok = Some(now)`,
  clear `last_error`, `record_success()`, clear the backoff deadline, emit. On
  failure: set `last_error`, **`last_ok = None`** (Ruling R26 — otherwise the widget
  would keep showing `live` for up to ten minutes after the API started failing),
  `record_failure()`, set the deadline to `now + controller.next_delay()`, emit.

**Watch loop** (`src-tauri/src/lib.rs:151`) — `tauri::async_runtime::spawn`,
`tokio::time::interval(Duration::from_secs(2))`. Each tick:

- the whole `WatchRuntime` is **moved out of the mutex** with `std::mem::take` and
  put back afterwards, because `WatchRuntime` is neither `Clone` nor `Debug` and the
  `Tailer` inside it is neither either (Ruling R41). The tick is skipped entirely
  when there is no tailer, so the runtime is not churned while nothing is watched;
- `tailer.poll()`: `result.missing` → the watch state becomes `Ended` (the tailer
  stays in place, the alarm is untouched); otherwise, if `result.reset` is **false**,
  every line is processed — `session::title_from_line` updates the stored title,
  `session::completion_from_line` fires the alarm;
- `reset` is handled **per poll and is not sticky** (Ruling R38): that poll's lines
  are skipped, and the next poll — which carries a genuinely new line with
  `reset == false` — is processed normally. Nothing latches.

**Firing the alarm** (`src-tauri/src/lib.rs:195`–`:227`): the alarm is locked,
`alarm.fire(title, excerpt, now)` is called, and when it returns `true` (a new
episode) the chime is played immediately and the toast is shown once, with the title
literally `"Claude session finished"`. The state is emitted afterwards.

**Alarm loop** (`src-tauri/src/lib.rs:237`) — `tauri::async_runtime::spawn`,
`tokio::time::interval(Duration::from_secs(1))`. Each tick: the alarm is locked,
`alarm.due(now)` is checked, and when it is true `alarm.mark_chimed(now)` is called
and a chime is remembered as due. **The lock is dropped** before
`alarm::play_chime(&alarm::chime_path())`, whose failure is ignored (the alarm still
shows on the card).

`WatchView.turns` and `AlarmView.turns` both come from the alarm episode's turn
counter; `AppState::build_view` already does this and nothing was duplicated
(Ruling R28).

---

## 2. Verification

`cargo build`:

```
   Compiling minimax-usage-widget v0.1.0 (…\src-tauri)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 25.92s
```

`cargo test`:

```
test result: ok. 96 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.39s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests minimax_usage_widget_lib
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

**96 passing tests — unchanged.** No tests were added or removed.

`cargo clippy --all-targets`:

```
warning: using `chunks_exact` with a constant chunk size
   --> src\alarm.rs:376:21
    |
376 |             samples.chunks_exact(2).any(|pair| pair != [0, 0]),
    |                     ^^^^^^^^^^^^^^^ help: consider using `as_chunks` instead: `as_chunks::<2>().0.iter()`

warning: `minimax-usage-widget` (lib test) generated 1 warning
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 1.27s
```

**No new warning.** The only warning left is the pre-existing `src/alarm.rs:376`
one, which was not touched. The two manifest-level "unused dependency" warnings for
`tauri-plugin-autostart` and `tauri-plugin-window-state` are **gone**, as expected —
both plugins are registered now.

---

## 3. Self-review

- Every command emits `"widget-state"` **and** returns the view (`publish`), or emits
  it and returns `Ok(())` in `refresh_now`'s case (Ruling R15).
- `reset` is per-poll and non-sticky (Ruling R38) — `else if !result.reset` skips
  that poll only; no state is latched.
- `last_ok` is set to `None` on a failed poll (Ruling R26).
- `refresh_now` never touches `controller.is_enabled()` (Ruling R9).
- The restored watch goes through `start_watch` (Ruling R27).
- No tray code, no `tauri::tray` import (Ruling R14).
- `state.rs` was not modified; the view types are consumed exactly as Task 10a left
  them. No defect was found in `state.rs`.
- The file grew to roughly 480 lines. It is wiring only — plugins, eight commands,
  three loops — and the brief's scope was not exceeded.

---

## 4. Deliberate decisions worth a reviewer's eye

1. **`refresh_now` sets `last_ok`.** The brief lists "stores the result on success,
   calls `controller.record_success()`" but does not mention `last_ok`. Without it the
   indicator would stay `stale` right after a successful manual refresh, so it is set
   to `Some(now)` together with clearing `last_error`. This mirrors what the poll
   loop does on success.

2. **`mark_chimed` after a new episode.** The brief asks the watch loop to "play the
   chime immediately" for a new episode, and the alarm loop to chime whenever
   `alarm.due()` is true. `AlarmEpisode::fire` clears `last_chime`, so `due()` is
   true on the very next alarm-loop tick and the chime would play **twice** within a
   second. The watch loop therefore calls `alarm.mark_chimed(now)` when it plays the
   first chime of an episode, so the 30-second repeat grid starts at that chime.
   This changes no other behaviour.

3. **An empty key clears the key.** `save_key` stores `None` for a key that is empty
   after trimming, instead of `Some("")`. Otherwise `has_key` would be `true` for an
   empty key and every poll would fail.

4. **The backoff deadline follows the ladder reset.** The poll loop clears its
   pending backoff deadline whenever `controller.failures() == 0`, which is the
   case after `set_enabled(true)` (the controller resets the ladder) and after a
   successful poll or refresh. Without this, turning the monitoring back on after a
   failure would still wait out the old backoff.

5. **The watch loop skips its tick when nothing is watched.** This keeps the
   take/put-back window (below) closed in the common case.

---

## 5. Concerns

- **The take/put-back window.** Ruling R41 requires the whole `WatchRuntime` to be
  moved out of the mutex for the duration of a watch tick. During that window
  (a file read, and a chime plus a toast when a turn finishes) `build_view` would
  report `WatchState::NotWatched`, and a concurrent `unwatch_session` or
  `watch_session` could be overwritten by the runtime that is put back. The window
  is short and the pattern is mandated by the ruling, so it was not worked around —
  but it is a real (if unlikely) race.
- **`refresh_now` is `async fn`.** The brief lists it as a plain `fn`; it cannot be
  synchronous because `quota::fetch` is async.
- **Frontend files are dirty in the worktree.** `index.html`, `src/main.ts` and
  `src/style.css` were modified in the worktree during this task by something other
  than this task (this task never touched `src/`). They were **not** staged and
  **not** committed — the commit contains `src-tauri/src/lib.rs` only.
- **The single-instance callback** focuses the `"main"` window. The window label in
  `tauri.conf.json` is `"main"`, so the match is correct, but the widget's window
  geometry/visibility rules are Task 14's business and were not touched.

---

## Fix round 1 — findings I1 and I2, minors 3-6

Commit: `4ead99d fix: hold the watch lock while polling the transcript`
Scope: `src-tauri/src/lib.rs` only. No other file was touched, and only
`src-tauri/src/lib.rs` was staged and committed (`index.html`, `src/main.ts` and
`src/style.css` are still dirty in the worktree from another agent and were left
alone).

### What changed

**IMPORTANT 1 — the watch loop no longer takes the runtime out of the mutex.**
`src-tauri/src/lib.rs:158-247` (the locked scope is `src-tauri/src/lib.rs:175-211`).
The `std::mem::take` / `*watch = runtime` pair is gone. The runtime stays in
`state.watch` for the whole tick and is mutated in place: the tailer is polled
through `watch.tailer.as_mut()`, and `watch.state` / `watch.title` are written
into the same guard. The completions found in a poll are copied into a local
`Vec<(Option<String>, String)>` and the alarm is fired *after* the locked scope
ends (`src-tauri/src/lib.rs:213-231`), so the alarm mutex is never taken while
the watch mutex is held. The old early `continue` for "nothing is watched" was
folded into the locked scope: when there is no tailer, `polled` is `None`,
`changed` stays `false`, and the loop does nothing — the same observable
behaviour as before.

**IMPORTANT 2 — a failed manual refresh is mirrored onto the monitor state.**
`src-tauri/src/lib.rs:417-429`. `quota::fetch(&key).await?` became a `match`; the
error branch sets `monitor.last_error = Some(error.clone())` and
`monitor.last_ok = None` before returning `Err(error)`. The controller ladder is
deliberately *not* touched: the brief pins `refresh_now` to `record_success()`
only and forbids changing `is_enabled()`, and the finding asked for exactly the
`last_error`/`last_ok` mirror.

**MINOR 3 — the two blocking commands moved off the main thread.**
`#[tauri::command(async)]` on `watch_session` (`src-tauri/src/lib.rs:342`) and on
`latest_session_id` (`src-tauri/src/lib.rs:397`). In tauri-macros 2.8.0 an
`async fn` command, or a command carrying the `async` attribute, leaves the
`Blocking` execution context (`tauri-macros-2.8.0/src/command/wrapper.rs:158`,
`:243`); a command with the `async` attribute but a synchronous body is reported
as `sync_threadpool` (`tauri-macros-2.8.0/src/command/wrapper.rs:256`) and its
body runs inside the responder's future, i.e. on the Tokio worker rather than on
the UI thread. The bodies were left synchronous and unchanged apart from the
attribute: `watch_session` still returns `Result<WidgetState, String>`, still
takes the same argument `session_id` (so the frontend still sends `sessionId`),
and still returns the published view. `start_watch` resolves the transcript and
reads the title *before* it takes the watch mutex, so the blocking I/O never
happens under a lock. Tauri resolves `AppHandle` by type, so the argument name
is irrelevant to the IPC layer.

**MINOR 4 — the toast failure is logged.**
`src-tauri/src/lib.rs:235-239`. `let _ = alarm::show_toast(...)` became
`if let Err(error) = alarm::show_toast("Claude session finished", &excerpt) {
eprintln!("widget: could not show the toast: {error}"); }`, matching how the
chime write and the settings saves are reported. The toast title is unchanged.

**MINOR 5 — the unused handle is gone.**
`src-tauri/src/lib.rs:398`: `fn latest_session_id(_app: AppHandle)`.

**MINOR 6 — the monitor mutex is taken once per decision.**
`src-tauri/src/lib.rs:96-118`: `is_enabled()` and `failures()` are now read from
the same guard, so a `set_monitoring(false)` that lands between two reads can no
longer let a request out after the user paused. The failure path was folded in
the same way (`src-tauri/src/lib.rs:141-150`): `record_failure()` returns the new
delay, so the delay is read from the guard that recorded the failure instead of
from a second acquisition.

### The new watch loop, verbatim

```rust
/// Follows the watched transcript and fires the alarm when a turn finishes.
fn spawn_watch_loop(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let mut ticker = tokio::time::interval(Duration::from_secs(2));

        loop {
            ticker.tick().await;

            let state = app.state::<AppState>();
            let now = Instant::now();

            let mut changed = false;
            // The completions are collected while the watch lock is held and
            // fired after it is released, so the alarm lock is never taken
            // while the watch lock is.
            let mut completions: Vec<(Option<String>, String)> = Vec::new();

            {
                // The runtime stays inside the mutex for the whole tick and
                // is mutated in place. A `watch_session` that arrives while
                // the transcript is being read waits for the lock and then
                // writes its watch, instead of having it overwritten by a
                // stale runtime.
                let mut watch = state.watch.lock().unwrap();

                // Nothing is being watched: the runtime is left alone.
                let polled = watch.tailer.as_mut().map(|tailer| tailer.poll());

                if let Some(result) = polled {
                    if result.missing {
                        // The transcript is gone: the session ended. The
                        // tailer stays in place and the alarm is untouched.
                        if watch.state != WatchState::Ended {
                            watch.state = WatchState::Ended;
                            changed = true;
                        }
                    } else if !result.reset {
                        // `reset` marks the lines of a poll as history: they
                        // are ignored for this poll only, and the next poll
                        // is processed normally.
                        for line in &result.lines {
                            if let Some(title) = session::title_from_line(line) {
                                watch.title = Some(title);
                                changed = true;
                            }

                            if let Some(completion) = session::completion_from_line(line) {
                                completions.push((watch.title.clone(), completion.excerpt));
                                changed = true;
                            }
                        }
                    }
                }
            }

            // The watch lock is released here: the alarm is fired without it.
            let mut new_episode: Option<String> = None;

            for (title, excerpt) in completions {
                let fired = {
                    let mut alarm = state.alarm.lock().unwrap();
                    let fired = alarm.fire(title, excerpt.clone(), now);
                    if fired {
                        // The chime played below is this episode's first
                        // chime, so the thirty second grid starts here
                        // rather than with the alarm loop's next tick.
                        alarm.mark_chimed(now);
                    }
                    fired
                };
                if fired {
                    new_episode = Some(excerpt);
                }
            }

            if let Some(excerpt) = new_episode {
                let _ = alarm::play_chime(&alarm::chime_path());
                // A toast that cannot be shown is the difference between
                // "the user was told" and silence, so it is logged.
                if let Err(error) = alarm::show_toast("Claude session finished", &excerpt) {
                    eprintln!("widget: could not show the toast: {error}");
                }
            }

            if changed {
                emit_view(&app, &state.build_view(now));
            }
        }
    });
}
```

### Interleaving analysis

**A `watch_session` arrives during the read.** The command calls `start_watch`,
which resolves the transcript and reads the title (no lock held), then asks for
`state.watch`. The watch loop is holding that mutex for the duration of
`tailer.poll()`, so the command's `lock()` simply blocks — for the length of one
`tailer.poll()`, i.e. one file read of at most 4 MiB plus the parse of its
lines. When the loop releases the mutex at the end of the locked scope, the
command acquires it and writes the new `session_id`, `path`, `tailer`, `title` and
`Watching` state. The loop never writes the runtime back, so **there is no
lost update**: the new watch survives, and the persisted `watched_session_id`
(the new id) agrees with the in-memory watch. The mirror case is the same in the
other direction: an `unwatch_session` that arrives during the read blocks, then
clears the runtime; the loop does not resurrect the watch afterwards, because it
no longer holds a stale copy to put back.

**What `build_view` sees.** The mutex is never empty during a tick, so
`build_view` (which takes the watch mutex in `state.rs`) either sees the old
runtime before the tick or the new runtime after it — never a default
`WatchRuntime` with no id and no title. The bogus "not watching" state that the
old take/put-back window could publish is gone. `build_view` blocks for at most
the length of one poll, which is the same order of delay as before but with a
consistent result.

**R38 (per-poll `reset`).** `reset` is read per poll and never stored: the
`else if !result.reset` branch decides per poll, and nothing in `lib.rs` latches
it. The arming poll (`reset: true`, empty `lines`) is skipped; the next poll
(`reset: false`, one genuinely new line) goes through the `for line in
&result.lines` loop and is processed. The tailer's own `suppress` flag — not
`lib.rs` — is what keeps a multi-poll re-read historical, exactly as before.

**The `missing` path.** A missing transcript still flips the watch state to
`Ended` (the brief mandates it), the tailer is left in place (the runtime is
never rewritten), and no completion is pushed, so the alarm is untouched by that
path.

**The alarm.** `mark_chimed(now)` is still called on a new episode's first
chime, inside the alarm guard and before the chime is played, so the alarm loop
does not double-chime within a second. The chime and the toast are still played
after the alarm is fired, and the state is still published after the loop
(`if changed { emit_view(...) }`).

**Lock ordering.** The watch mutex is released at the end of the block at
`src-tauri/src/lib.rs:211`; the alarm mutex is first taken at
`src-tauri/src/lib.rs:218`. The two are therefore never held at the same time,
and nothing anywhere acquires the watch mutex while holding the alarm mutex, so
there is no alarm→watch or watch→alarm cycle. Checking every lock site in
`lib.rs`: `key`, `settings`, `quota`, `monitor`, `watch` and `alarm` are each
taken in their own scope, one at a time — `start_watch` takes `watch` and then
`settings` in two separate scopes (`src-tauri/src/lib.rs:59-74`); the poll loop
takes `monitor`, then `key`, then `quota`, then `monitor` again, each in its own
statement or scope; `unwatch_session` takes `watch`, then `alarm`, then
`settings`, each in its own scope; `refresh_now` takes `key`, then `monitor`,
then `quota`, each in its own scope or statement. **No two of `AppState`'s six
mutexes are ever held at once.**

**Deadlock check for the newly-async commands.** `watch_session` now blocks a
Tokio worker thread while it waits for the watch mutex. The watch loop never
awaits while holding the watch mutex (the locked scope contains no `.await`),
and Tauri's global runtime is a multi-threaded Tokio runtime
(`tauri-2.13.0/src/async_runtime.rs:244` → `TokioRuntime::new()`), so the watch
loop can always finish its tick and release the lock. No cycle is possible.

### Verification

`cargo build`:

```
   Compiling minimax-usage-widget v0.1.0 (C:\Users\jezre\Documents\proj\mini-widget\.worktrees\minimax-widget\src-tauri)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 38.52s
```

(no warnings, no errors)

`cargo test`:

```
test result: ok. 96 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.42s
```

(the count is unchanged — no test was added or removed)

`cargo clippy --all-targets`:

```
warning: using `chunks_exact` with a constant chunk size
   --> src\alarm.rs:376:21
    |
376 |             samples.chunks_exact(2).any(|pair| pair != [0, 0]),
    = help: consider using `as_chunks` instead: `as_chunks::<2>().0.iter()`
    |
    = note: `#[warn(clippy::chunks_exact_to_as_chunks)]` on by default

warning: `minimax-usage-widget` (lib test) generated 1 warning
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 4.79s
```

Exactly one warning, the pre-existing `src/alarm.rs:376` one. `lib.rs` is
warning-free.

### Files changed

- `src-tauri/src/lib.rs` — the only file changed (90 insertions, 60 deletions).

### Issues and concerns

- **The earlier report's claim about R41 is now superseded.** The previous
  section of this report said R41 requires moving the whole `WatchRuntime` out
  of the mutex. The reviewer's finding states that R41 forbids *cloning* the
  runtime and forbids reading it field by field while holding the lock, but not
  holding the lock and polling through `as_mut()`. This round follows the
  reviewer's ruling: the runtime is never cloned and is never read
  field-by-field under the lock — it is mutated in place under the lock, and
  only the *derived* values (the completions) are copied out.
- **`refresh_now`'s failure path does not emit a state.** The command now
  mirrors the failure onto `last_error`/`last_ok`, but it returns `Err` before
  the `emit_view` at the end of the command, so the frontend only learns about
  the stale indicator at the next poll event. Emitting on the error path would
  change the command's observable behaviour beyond what the finding asked for,
  so it was left alone — flagging it in case the reviewer wants it.
- **`watch_session` and `latest_session_id` now run their blocking I/O on a
  Tokio worker thread.** That is off the UI thread, which was the point, but the
  work still blocks a runtime worker rather than running on a dedicated
  blocking pool. For a directory scan and a 1 MiB read this is acceptable; a
  `spawn_blocking` would be the alternative if the reviewer wants it.
- **The tick interval, the poll interval, the backoff ladder and the alarm
  interval are unchanged**, as are the eight command names and arguments, the
  plugin registration order, the single `"widget-state"` event and the toast
  title.
- **The deferred Minors were not touched**: the watch state never leaving
  `Ended`, the startup rewrite of `config.json`, the stale line references, the
  missing unit tests for the wiring, and the split of `lib.rs` into a `loops`
  module.
