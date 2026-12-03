# Task 16 + 17 report — minimise to tray, pop the alert back up, alarm for background agents

Base commit: `fa31386764a0fe31407fc0c044eb84f2070a5467`
Branch: `feature/minimax-widget` (worktree `C:\Users\jezre\Documents\proj\mini-widget\.worktrees\minimax-widget`)

## What I implemented

### Task 16 — minimise to tray, and pop the alert back up

**16.1 — the hide button** (`index.html`, `src/style.css`, `src/main.ts`)

The header now carries two buttons. The pause button became a real `<button>` with the shared `icon-button` class (it was already a `<button>`, so this was a class change only), and next to it sits a new one:

```html
<button
  id="hide-widget"
  class="icon-button"
  type="button"
  title="Hide to tray"
  aria-label="Hide to tray"
>
  &#8211;
</button>
```

The glyph is a minus sign, muted with `color: #a0a0a8` — quieter than the pause button, because it moves the card away rather than changing what it shows. The pause button's own rules moved from `#monitor-toggle` to `.icon-button` (same 22×22 box, 6px radius, border, background, font), so both buttons look alike and the header stays on one line.

The button lives inside `data-tauri-drag-region="deep"`. Tauri's drag script (`tauri-2.13.0/src/window/scripts/drag.js`) exempts `BUTTON` from the drag, so the button still gets a normal click and the rest of the header still drags.

`src/main.ts` binds the click to the new command, following the pattern of the pause button:

```ts
hideWidgetBtn.addEventListener("click", () => {
  invoke<WidgetState>("hide_widget")
    .then(applyState)
    .catch(() => undefined);
});
```

**16.2 — the `hide_widget` command** (`src-tauri/src/lib.rs`)

```rust
#[tauri::command]
fn hide_widget(app: AppHandle) -> Result<WidgetState, String> {
    hide_window(&app);

    Ok(publish(&app))
}
```

It hides the card window and does nothing else: it does not touch the monitoring, the watch or the alarm, and the poll and watch loops keep running. It is a Rust command, not `getCurrentWindow().hide()` — the frontend has no `core:window:allow-hide` permission, and no capability had to be added. It is registered in `generate_handler!` next to `set_monitoring`.

**16.3 — closing the window hides it instead of quitting** (`src-tauri/src/lib.rs`)

The window-event handler in `setup` was `acknowledge_on_focus`; it is now `watch_window_events`, and it handles two events:

```rust
WindowEvent::CloseRequested { api, .. } => {
    api.prevent_close();
    hide_window(&app);
    publish(&app);
}
```

`api.prevent_close()` stops the close, and the card is hidden instead. `app.exit()` and `std::process::exit` appear nowhere in the diff. The app stays alive in the tray, and the tray is what quits it.

**16.4 — the card always appears on launch** (`src-tauri/src/lib.rs`)

`tauri-plugin-window-state` saves the visibility of the window and restores it. Its `restore_state` never hides a window — it calls `show()` and `set_focus()` when the saved state says the window was visible — but a saved `visible: false` would otherwise leave a card that the user had hidden to the tray as a card that is never shown. `setup()` therefore shows the window explicitly, and again once the plugin has had its say:

```rust
let _ = window.show();
let shown_again = window.clone();
let _ = app.run_on_main_thread(move || {
    let _ = shown_again.show();
    hide_from_taskbar(&shown_again);
});
```

The plugin's restore is queued on the main thread by `Plugin::window_created` (`tauri-2.13.0/src/manager/window.rs:121-132`) and therefore runs *after* `setup()` returns, so the second `show()` is queued after the plugin's work and wins. Hiding is per-session: the card is always there when the app starts.

**16.5 — an alarm pops the card back up** (`src-tauri/src/lib.rs`)

In the watch loop the alarm is fired once per episode. `reveal_widget(&app)` is called in the branch that only runs when the alarm *transitions* to ringing (`state.fire_alarm` returns true only then), so a repeat chime does not re-reveal and a completion that arrives while an alarm is already ringing does not either:

```rust
if let Some(excerpt) = new_episode {
    reveal_widget(&app);

    if let Err(error) = alarm::play_chime(&alarm::chime_path()) { ... }
    if let Err(error) = alarm::show_toast("Claude session finished", &excerpt) { ... }
}
```

`reveal_widget` shows the window, unminimises it, focuses it, and keeps it out of the taskbar. It deliberately does *not* acknowledge the alarm — the alarm is still ringing, and the user stops it.

**The pop-up's own focus must not acknowledge the alarm.** Showing the widget focuses it, and focusing the widget acknowledges the alarm — which would clear the very alarm the widget was popped up for. `reveal_widget` therefore stamps the time of the pop-up, and the focus handler treats a focus that arrives within ten seconds of a pop-up as the pop-up's own:

```rust
static ALARM_POPUP_AT: AtomicU64 = AtomicU64::new(0);
const ALARM_POPUP_WINDOW_MS: u64 = 10_000;
```

The stamp is consumed by the focus it belongs to, so a focus the user brings later is their own and acknowledges the alarm as any other focus does.

**A bug found and fixed during verification: the pop-up put the card back in the taskbar.**

Showing a window rewrites its window styles — tao-0.38.0 `src/platform_impl/windows/window_state.rs` `apply_diff()` recomputes `GWL_EXSTYLE` from the window flags on *any* flag change, and `to_window_styles()` always adds `WS_EX_APPWINDOW` for a window with a taskbar. So after any show or hide the card was left with `WS_EX_APPWINDOW` and lost `WS_EX_TOOLWINDOW`, and the card reappeared in the taskbar.

The existing `show_widget()` gets this right by accident: the tray handler runs on the main thread, where `window.show()` is executed inline (`tauri-runtime-wry-2.13.0/src/lib.rs:261-285` runs the user message inline when the caller is already on the main thread), so the style rewrite happens *before* the `hide_from_taskbar()` that follows it.

`reveal_widget` is called from the watch loop, which runs on a tokio worker thread, where `window.show()` is only *queued*. The style rewrite therefore landed *after* `hide_from_taskbar()` and undid it. Measured before the fix: right after a pop-up the card had `WS_EX_APPWINDOW` set and `WS_EX_TOOLWINDOW` clear.

The fix is to do the whole pop-up on the main thread, where the order is deterministic:

```rust
let shown = window.clone();
let _ = window.run_on_main_thread(move || {
    let _ = shown.show();
    let _ = shown.unminimize();
    let _ = shown.set_focus();
    hide_from_taskbar(&shown);
});
```

Measured after the fix: `exstyle=0x00000198` — `WS_EX_TOOLWINDOW` set, `WS_EX_APPWINDOW` clear.

**16.6 — what was left alone.** The tray's items, the tray's Quit, the card's layout, colours, fonts and drag region, the alarm loop, the poll loop, the watch loop and the main-session completion trigger are all untouched.

### Task 17 — the alarm also rings for background agents

**The shape of the notification, measured from the corpus.** The completion of a background agent is *not* in the subagent transcript (only 8 of 53 subagent transcripts contain `end_turn`, and tailing them would need 28 separate tails). It is in the **parent** transcript, as a `queue-operation` entry whose `content` holds a `<task-notification>` element. Each notification appears twice — once as `operation: "enqueue"` and once as `operation: "remove"` with `reason: "absorbed_mid_turn"` — so filtering on `enqueue` gives exactly one trigger and no de-duplication set is needed.

**`src-tauri/src/session.rs`** — next to `completion_from_line`:

```rust
pub struct AgentCompletion {
    pub task_id: String,
    pub status: String,
    pub summary: String,
}

pub fn agent_notification_from_line(line: &str) -> Option<AgentCompletion>
pub fn agent_description(summary: &str) -> Option<&str>
```

`agent_notification_from_line` requires the line to be a JSON object with `type == "queue-operation"` and `operation == "enqueue"`, and its `content` to contain `<task-notification>`. It then extracts `<task-id>`, `<status>` and `<summary>` as simple `<tag>value</tag>` pairs (the first match of each). If the content is not a string the value is serialised and searched as text, so a future shape change degrades into "no trigger" instead of a panic.

**A documented deviation from the brief: the summary prefix.** The brief says the summary "begins `Background agent \"`". Measured against the real corpus, that is not what Claude Code writes for a *finished* agent: a finished agent reads

```
Agent "Builder check on design doc" finished
```

and `Background agent "…"` appears only in the notification of an agent that was **stopped** (`Background agent "Review Task 1 (spec + quality)" didn't finish before the previous session ended`). A literal match on the brief's prefix would therefore never fire for a finished agent, and acceptance criterion 4 (the alarm fires for a background agent finishing) would fail.

The implementation matches **both** prefixes and still excludes background shell commands:

```rust
const AGENT_SUMMARY_PREFIXES: [&str; 2] = ["Agent \"", "Background agent \""];
```

`Background command "…" completed (exit code 0)` — 43 such entries in the corpus — matches neither, so a background shell command does not ring the alarm.

**`src-tauri/src/lib.rs`** — the watch loop applies the parser to every new line alongside `completion_from_line`, and pushes the agent onto the *same* `completions` vector, so it rings the same alarm and increments the same turn counter:

```rust
if let Some(agent) = session::agent_notification_from_line(line) {
    let title = session::agent_description(&agent.summary).map(str::to_owned);
    let excerpt = session::excerpt_of(&format!("{} ({})", agent.summary, agent.status));
    completions.push((title, excerpt));
    changed = true;
}
```

**`src-tauri/src/state.rs`** — unchanged. `AlarmView { turns, title, excerpt }` already carries what was needed: the agent's description becomes the alarm's **title** (which the card shows as the name of the session that is ringing) and the summary with the status becomes the **excerpt**. `WidgetState` did not change shape. The card's alarm state is unchanged: it shows the alarm, the session, the title and the excerpt, and the Stop button works.

**What was left alone.** The main-session trigger, the `subagents/` directory (never watched), `Tailer`'s contract, its 8 MiB buffer cap and its per-poll `reset` semantics, and the completion trigger's `isSidechain` rule.

## What I tested

### TDD evidence

**RED — the agent parser did not exist.** The implementation block was removed from `src-tauri/src/session.rs` and the tests were run:

```
$ cargo test --lib session::
error[E0425]: cannot find function `agent_notification_from_line` in this scope
error[E0425]: cannot find function `agent_description` in this scope
error: could not compile `minimax-usage-widget` (lib test) due to 11 previous errors
```

The failure was expected: the tests call the parser that had not been written yet.

**RED — the parser never fired.** With the parser stubbed so that it always returned `None`:

```
$ cargo test --lib session::tests::an_agent
running 1 test
test session::tests::an_agent_notification_is_a_completion ... FAILED

---- session::tests::an_agent_notification_is_a_completion stdout ----
thread 'session::tests::an_agent_notification_is_a_completion' panicked at src\session.rs:798:14:
the notification of a finished agent should complete

test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 148 filtered out
```

The failure was expected: a parser that never fires cannot complete a notification.

**GREEN — the parser restored:**

```
$ cargo test --lib session::
test result: ok. 52 passed; 0 failed; 0 ignored; 0 measured; 97 filtered out; finished in 0.69s
```

**RED — the card had no hide button.** The `<button id="hide-widget">` was removed from `index.html`:

```
$ cargo test --lib hide_button
running 2 tests
test tests::the_hide_button_calls_the_hide_command ... ok
test tests::the_card_carries_a_hide_button ... FAILED

---- tests::the_card_carries_a_hide_button stdout ----
thread 'tests::the_card_carries_a_hide_button' panicked at src\lib.rs:980:9:
the card should have a hide button

test result: FAILED. 1 passed; 1 failed; 0 ignored; 0 measured; 147 filtered out
```

The failure was expected: the button the test looks for was not on the card.

**RED — the pop-up focus was not recognised.** `is_alarm_popup_at` was stubbed to always return `false`:

```
$ cargo test --lib pop_up
running 3 tests
test tests::a_focus_that_arrives_late_is_not_the_pop_ups ... ok
test tests::there_is_no_pop_up_without_a_pop_up ... ok
test tests::the_focus_of_a_pop_up_is_the_pop_ups_own ... FAILED

---- tests::the_focus_of_a_pop_up_is_the_pop_ups_own stdout ----
thread 'tests::the_focus_of_a_pop_up_is_the_pop_ups_own' panicked at src\lib.rs:1011:9:
assertion failed: is_alarm_popup_at(1_000, 1_000)

test result: FAILED. 2 passed; 1 failed; 0 ignored; 0 measured; 146 filtered out
```

The failure was expected: a guard that never recognises a pop-up cannot recognise its own focus.

**GREEN — everything restored:**

```
$ cargo test --lib pop_up
running 3 tests
test tests::a_focus_that_arrives_late_is_not_the_pop_ups ... ok
test tests::the_focus_of_a_pop_up_is_the_pop_ups_own ... ok
test tests::there_is_no_pop_up_without_a_pop_up ... ok

test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 146 filtered out
```

### The full suite

```
$ cargo test
test result: ok. 149 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.63s
     Running unittests src\main.rs ...
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
   Doc-tests minimax_usage_widget_lib
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out

$ node --test
ℹ tests 32
ℹ pass 32
ℹ fail 0
ℹ cancelled 0
ℹ skipped 0
ℹ todo 0

$ npm run build
> tsc && vite build
✓ 11 modules transformed.
dist/index.html                 2.58 kB │ gzip: 0.84 kB
dist/assets/index-_zrbFvDA.css  3.95 kB │ gzip: 1.21 kB
dist/assets/index-BVc_R1Qw.js   7.96 kB │ gzip: 2.98 kB
✓ built in 238ms

$ cargo build
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 1.80s
```

`cargo clippy --all-targets` reports only the pre-existing warnings (`state.rs` `Default` impl, `alarm.rs` `chunks_exact`, the old `session.rs` test helpers, the scaffold's constant assertion). No warning points at the new code — checked by grepping the clippy output for every new symbol.

### New tests

`src-tauri/src/session.rs` (9 new tests, using lines taken verbatim from the corpus):

| test | what it pins down |
|---|---|
| `an_agent_notification_is_a_completion` | the right task id, status and summary for a real agent notification |
| `the_removed_notification_is_not_a_completion` | `operation: "remove"` does not fire — so a notification that is queued twice fires once |
| `a_queue_operation_without_a_notification_is_not_a_completion` | a hand-back message is not a notification |
| `a_background_command_is_not_a_completion` | a background shell command is not an agent |
| `a_stopped_agent_is_a_completion` | the `Background agent "…"` prefix is recognised, with its status |
| `a_malformed_line_is_not_an_agent_completion` | a line that is not JSON does not fire |
| `an_assistant_line_is_not_an_agent_notification` | the main-session trigger does not fire the agent parser |
| `a_content_that_is_not_a_string_is_not_an_agent_notification` | a changed shape degrades to "no trigger", not a panic |
| `the_description_is_the_quoted_text` | the description is the text between the first pair of quotes |

`src-tauri/src/lib.rs` (5 new tests):

| test | what it pins down |
|---|---|
| `the_card_carries_a_hide_button` | the card has the button, with its title |
| `the_hide_button_calls_the_hide_command` | the button and the command are joined (they are on either side of a boundary the compiler cannot see) |
| `the_focus_of_a_pop_up_is_the_pop_ups_own` | a focus that arrives with a pop-up is the pop-up's |
| `a_focus_that_arrives_late_is_not_the_pop_ups` | a focus the user brings later is their own |
| `there_is_no_pop_up_without_a_pop_up` | no pop-up, no pop-up focus |

The existing `completion_from_line` tests are unchanged and still pass.

### The runtime, measured

The release build (`cargo build --release --features tauri/custom-protocol` — the feature matters, without it the binary loads `http://localhost:1420` and the window is blank) was driven with Python + ctypes probes, because `Add-Type` and `Assembly.LoadFrom` are blocked in this shell and `uiautomation`/`pywinauto` are not installed. The probes live in the git-ignored SDD workspace (`winctl.py`, `probe_window.py`, and small helpers that post `WM_COMMAND` to the tray window and click the card with a DPI-aware mouse).

The test used a **fake** transcript (a UUID-named file in a scratch project directory) and a temporary `config.json` pointing at it. The real session transcript was never appended to. Both were restored afterwards.

| # | acceptance criterion | result |
|---|---|---|
| 1 | cargo test, cargo build, node --test, npm run build all green | **verified** — see above |
| 2 | the minimise button hides the card, the process stays alive, the poll loop keeps polling | **verified** — the click on the button made `IsWindowVisible` false with the process still in `tasklist`; and a `netstat` sample caught the poll's TCP connection to `api.minimax.io` (an Akamai edge address) at exactly 05:16:54, 300 s after the app started at 05:11:53, while the card was hidden |
| 3 | the tray's Toggle brings the card back, focused | **verified** — the tray's toggle item (id 1000) took the card from hidden to visible and foreground; the tray's label also changed from "Hide widget" to "Show widget" after the new hide button was used |
| 4 | the alarm fires for a main-session turn **and** for a background agent finishing | **verified** — an `assistant`/`stop_reason: "end_turn"`/text-block line produced "🔔 ALARM — 1 turns finished" with the excerpt "The build finished and the tests pass."; a `queue-operation`/`operation: "enqueue"` line carrying a `<task-notification>` with `<status>completed</status>` and `<summary>Agent "Builder check on design doc" finished</summary>` produced "🔔 ALARM — 1 turns finished", the session line "Builder check on design doc" and the excerpt `Agent "Builder check on design doc" finished (completed)` |
| 5 | with the card hidden, a background agent finishing pops the card back up showing the alarm | **verified** — with the card hidden, the agent notification popped the card up within ~5 s, visible and in the foreground, still showing the alarm (the pop-up's own focus did not acknowledge it) |
| 6 | after hiding and quitting from the tray, the next launch shows the card | **verified** — the plugin wrote `.window-state.json` with `"visible": false`; the next launch showed the card anyway (visible and foreground), because `setup()` shows it and the queued show runs after the plugin's queued restore |
| 7 | the tray's Quit still exits the app | **verified** — the tray's quit item (id 1007) took the process away; `tasklist` reported no process afterwards |

**The taskbar regression, measured.** The card's extended window style was read with `GetWindowLongW(hwnd, GWL_EXSTYLE)` throughout:

- at launch: `0x00000198` — `WS_EX_TOOLWINDOW` set, `WS_EX_APPWINDOW` clear
- after a hide: `0x00040118` — tao has rewritten the style, but the window is hidden and shows no taskbar button
- after a tray-toggle show: `0x00000198` — the tool window style is back
- after a **pop-up** (before the fix): `0x00040118` — the card had regained a taskbar button
- after a pop-up (after the fix): `0x00000198` — the card stays out of the taskbar

The card was captured with `PrintWindow` and inspected: the header shows the title, the indicator and both buttons on one line, and the alarm state shows the alarm, the session line (the agent's description), the title and the excerpt.

**What is *not* claimed.** The chime and the Windows toast were not listened to — the environment has no way to hear or see them, so the claim is that the code path that plays them is unchanged and still runs (`alarm::play_chime` and `alarm::show_toast` are called on exactly the same branch as before, now with the pop-up in front of them), not that a sound was heard. The card was not dragged by the user; the drag region was left exactly as it was.

## The files changed

| file | what changed |
|---|---|
| `index.html` | the header gained the hide button; the pause button moved to the shared `icon-button` class |
| `src/style.css` | the pause button's rules became `.icon-button`; the hide button is muted |
| `src/main.ts` | the hide button calls the `hide_widget` command |
| `src-tauri/src/session.rs` | `AgentCompletion`, `agent_notification_from_line`, `agent_description`, the private `tag_value`, and 9 tests |
| `src-tauri/src/lib.rs` | `hide_widget`, `hide_window`, `reveal_widget`, the pop-up stamp and its guard, `watch_window_events` (focus + close), the watch loop's agent branch, the pop-up on a new alarm episode, the explicit show in `setup()`, and 5 tests |

No new dependency: no new crate and no new npm package. `src-tauri/capabilities/default.json` is unchanged — an app command needs no permission.

## Self-review

- **Completeness.** Every clause of 16.1–16.6 and of Task 17 is implemented. The brief's list of things *not* to change — the tray's items, the tray's Quit, the card's layout, colours, fonts and drag region, the alarm/poll/watch loops, the main-session trigger, `subagents/`, `Tailer`'s contract and its buffer cap, the `isSidechain` rule — is untouched.
- **The taskbar bug.** Found only because the window style was measured rather than assumed. It was invisible to the unit tests (it is a Windows window-style race) and it would have shipped as a card that reappears in the taskbar on every alarm. It is fixed and re-measured.
- **The prefix deviation.** The brief's `Background agent "` prefix does not match what Claude Code writes for a finished agent. Matching it literally would have made Task 17 dead code. Both prefixes are matched, `Background command "` is excluded, and the deviation is recorded here and in the code's own comment.
- **`is_alarm_popup` is a pure function plus a thin wrapper.** The time arithmetic is unit-tested without touching a clock, and the wrapper is the only part that touches the atomic.
- **Naming.** `hide_window`, `reveal_widget`, `watch_window_events`, `agent_notification_from_line`, `agent_description` all say what they do. `reveal_widget` deliberately does not acknowledge the alarm, and its comment says so.
- **Scope.** Nothing was split out into new modules and nothing was added that the brief did not ask for. The two new frontend-guarding Rust tests read `index.html` and `src/main.ts` from `CARGO_MANIFEST_DIR/..`, which follows the pattern of the existing scaffold test in the same file.
- **Discipline.** The environment was restored: the fake transcript is deleted, `config.json` is back to its original contents, `.window-state.json` (written by the plugin on exit) is removed, and the installed app is running again.

## Concerns

1. **The prefix deviation from the brief** (described above). It is a deliberate choice, made against the letter of the brief because the letter would not work. It is worth the controller's attention.
2. **The ten-second pop-up window.** A focus that arrives within ten seconds of a pop-up is treated as the pop-up's own and does not acknowledge the alarm. In exchange, the pop-up's own focus does not clear the alarm it is showing. If the user clicks the card, the click acknowledges the alarm anyway (`src/main.ts` acknowledges on `mousedown`), so the alarm is never stuck — but the ten seconds is a judgement call, not a measured requirement.
3. **The card's taskbar style between a hide and a show.** tao rewrites the window styles on every visibility change, so a *hidden* card carries `WS_EX_APPWINDOW` in its style. It shows no taskbar button while it is hidden, and every path that shows it re-applies the tool window style — measured at `0x00000198` for all three show paths (tray toggle, launch, alarm pop-up). The style is nevertheless corrected only on show, not on hide.
