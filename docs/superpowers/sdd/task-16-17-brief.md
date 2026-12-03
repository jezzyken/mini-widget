# Task 16 + 17 — minimize to tray, pop the alert back up, and alarm for background agents

Two features the user asked for:

1. "it should have minimize icon so i can hide that overlay on the screen.
   Also the alert should pop up" — the card gets a visible minimize button that
   hides it to the system tray, and when an alarm fires the card pops back up
   showing the alert.
2. "alarm is all agent if finished" — the alarm must also fire when a
   BACKGROUND AGENT finishes, not only when the main session's own turn ends.

## Where to work

- Repository root (a git worktree): `C:\Users\jezre\Documents\proj\mini-widget\.worktrees\minimax-widget`
- Branch: `feature/minimax-widget`
- Base commit: whatever the tip is when you start — record it before you touch
  anything, and report it.

Never `cd` into the main checkout at `C:\Users\jezre\Documents\proj\mini-widget`.

## Hard rules

Same as before: absolute cargo path `C:/Users/jezre/.cargo/bin/cargo.exe`, no
`vcvars64.bat`, never `npm run tauri dev`, NO new dependency, never dispatch a
subagent, conventional commit messages with no `Co-Authored-By` and no AI
attribution, `git add` explicit paths, pristine test output, and `cargo test` +
`cargo build` + `node --test` + `npm run build` all green before committing.

## ─────────────────────────────────────────────────────────────
# Task 16 — minimize to tray, and pop the alert back up
## ─────────────────────────────────────────────────────────────

### 16.1 A minimize button in the card's header

`index.html` — next to the existing pause button, add a small button that hides
the card. It must be a real `<button>`: the Tauri drag script exempts `BUTTON`
elements inside a `data-tauri-drag-region="deep"` subtree, exactly as it
already exempts the pause button, so it will not start a window drag.

Give it `title="Hide to tray"`, a stable `id`, and a muted glyph matching the
pause button's styling in `src/style.css`. Keep the header on one line — the
card is 300×224 and the layout headroom is ~90 px.

`src/main.ts` — bind its click to the new `hide_widget` command, following the
pattern the other buttons already use in that file.

`src/style.css` — style it to match the pause button.

### 16.2 A `hide_widget` command

`src-tauri/src/lib.rs` — add `hide_widget` alongside the existing commands. It
hides the card's window and does nothing else: it does NOT touch the
monitoring state, the watch, the alarm or the poll loop.

Use a Rust command, not `getCurrentWindow().hide()` from JS: the frontend
capability set has no `core:window:allow-hide`, and the Rust side needs no new
capability. Register it in `generate_handler!` with the others. It changes no
state, so it does not need to emit `"widget-state"` — but return the
`WidgetState` anyway, for consistency.

### 16.3 Closing the window must hide it, not quit the app

`src-tauri/src/lib.rs` — the app currently quits when its only window closes.
There is already a window-event handler in `setup` (it handles
`WindowEvent::Focused(true)` for the acknowledgement, ruling R8). Add
`WindowEvent::CloseRequested` handling to it: `api.prevent_close()`, then hide
the window.

Do NOT use `app.exit()` or `std::process::exit` anywhere.

### 16.4 The card must be visible at launch

`tauri-plugin-window-state` restores the saved window state on startup, and
that includes visibility. If the user hides the card and then quits from the
tray, the next launch would come up with no card at all — which looks like the
app failed to start.

In `setup()`, after the plugin has restored the state, explicitly show the
window. Hiding is a per-session action; the card always appears on launch.

### 16.5 The alert pops the card back up

When the alarm fires, the card must be VISIBLE showing the alarm state — even
if the user hid it. That is the whole point of hiding it: the usage overlay
stays off the screen, and only an actual event brings it back.

In the Rust alarm path (wherever the alarm is fired), if the card's window is
not visible, show it and focus it. Do this ONLY when the alarm transitions to
ringing — not on every repeat chime, and not for a completion that arrives
while an alarm is already ringing (the repeat chime already covers that).

### 16.6 What NOT to change

- The tray's existing items. Its Toggle already shows and hides the card, and
  it already acknowledges the alarm when it shows the window (ruling R8).
- The tray's "Quit" — it must still exit the app completely.
- The card's layout, colours, fonts or the drag region.
- The alarm, the poll loop, the watch loop, or the completion trigger.

## ─────────────────────────────────────────────────────────────
# Task 17 — the alarm also fires for background agents
## ─────────────────────────────────────────────────────────────

### What was measured, and why the obvious approach does not work

I went looking for a "subagent finished" marker in the transcripts before
specifying this, and the obvious answer is wrong:

- Subagent transcripts live at
  `~/.claude/projects/<encoded-cwd>/<session-id>/subagents/agent-<agentId>.jsonl`.
  53 of them exist for the current session.
- **A subagent's transcript does NOT reliably record its completion.** Only
  8 of the 53 contain an `end_turn` entry at all, and roughly 28 of them
  completed successfully. A subagent's file ends at its last `tool_result`; its
  final answer is frequently absent. So tailing the `subagents/` directory and
  looking for `end_turn` would fire for roughly 15 % of agents. DO NOT build
  that.
- The parent's `Agent` tool_result is only the launch acknowledgement
  ("Async agent launched successfully…") — the Agent tool is asynchronous, so
  that is not the completion either.
- **The completion IS recorded in the parent's transcript, as a
  `queue-operation` entry.** Its `content` field holds the notification text:

  ```
  <task-notification>
  <task-id>af838bf38badac474</task-id>
  <tool-use-id>call_1b9a906b40b8448d862c15dd</tool-use-id>
  <output-file>C:\Users\...\tasks\af838bf38badac474.output</output-file>
  <status>completed</status>
  <summary>Background agent "Implement Task 5: state" finished</summary>
  </task-notification>
  ```

  Measured over the current session: 92 `queue-operation` entries carry a
  notification. Each notification appears TWICE — once as
  `operation: "enqueue"` and once as `operation: "remove"` with
  `reason: "absorbed_mid_turn"` — so **filtering on `operation == "enqueue"`
  gives exactly one trigger per notification and needs no dedupe set.**

  A further 14 notifications were also delivered into the conversation as
  `user` entries with a plain-string content. Do NOT use those as the
  trigger — they are the minority.

### What to build

`src-tauri/src/session.rs` — add a parser next to the existing
`completion_from_line`:

- `pub struct AgentCompletion { pub task_id: String, pub status: String, pub summary: String }`
- `pub fn agent_notification_from_line(line: &str) -> Option<AgentCompletion>`
  - the line must parse as a JSON object with `type == "queue-operation"`;
  - `operation` must be `"enqueue"`;
  - its `content` must be a string containing `<task-notification>` — if
    `content` is not a string, serialize the value and search the text, so a
    shape change degrades to "no trigger" rather than a panic;
  - extract `<task-id>`, `<status>` and `<summary>` from the text (the tags
    are simple `<tag>value</tag>` pairs);
  - return `None` unless the summary marks a BACKGROUND AGENT — the summary
    begins `Background agent "` for an agent and `Background command "` for a
    background shell command. The user asked for agents; a background command
    finishing is not worth an alarm. Matching the `Background agent "` prefix
    is one line to relax later if that changes;
  - the agent's description is the text between the first pair of quotes in
    the summary — that is what the alarm should show (for example
    `Implement Task 5: state`).

`src-tauri/src/lib.rs` — the watch loop must apply this parser to every new
line it reads, alongside the existing `completion_from_line`. A background
agent finishing must ring the alarm exactly like a main-session turn does, and
must increment the same turn counter.

`src-tauri/src/state.rs` — the alarm view must be able to carry the agent's
description as its title and the status/summary as its excerpt. Reuse the
existing `AlarmView { title, excerpt, turns }` — do NOT add a new field and do
NOT change the shape of `WidgetState`.

The card's alarm state is unchanged: it shows the alarm, the session, the
title and the excerpt, and the Stop button works as it does now.

### Tests

- `agent_notification_from_line` returns the right task id, status and summary
  for a real notification line taken from the corpus.
- It returns `None` for a `queue-operation` with `operation == "remove"`.
- It returns `None` for an `enqueue` whose content is not a notification.
- It returns `None` for a `Background command` notification.
- It returns `None` for a malformed line.
- The existing `completion_from_line` tests must still pass unchanged.

### What NOT to change

- The existing main-session trigger (`assistant` + `stop_reason == "end_turn"`
  + a text content block). It is verified against a real corpus and it stays.
- Do NOT watch the `subagents/` directory. Do NOT tail subagent files.
- Do NOT change `Tailer`'s contract, its 8 MiB buffer cap, or its per-poll
  `reset` semantics (ruling R38).
- Do NOT change the completion trigger's `isSidechain` rule — the main
  transcript contains no sidechain entries at all, so it is irrelevant there.

## ─────────────────────────────────────────────────────────────
# Acceptance criteria
## ─────────────────────────────────────────────────────────────

1. `cargo test`, `cargo build`, `node --test`, `npm run build` all green.
2. The minimize button hides the card; the process stays alive and the poll
   loop keeps polling.
3. Clicking the tray's Toggle brings the card back, focused.
4. The alarm fires — chime and toast — for a main-session turn AND for a
   background agent finishing.
5. With the card hidden, a background agent finishing makes the card POP BACK
   UP showing the alarm.
6. After hiding the card and quitting from the tray, the next launch shows the
   card.
7. The tray's Quit still exits the app.

Items 2–7 cannot be fully automated in this environment. Measure and report
what you can with the Python + ctypes probe in the SDD workspace
(`winscan.py`, `winscan2.py`, `printwin.py`) — `Add-Type` and
`Assembly.LoadFrom` are blocked here, so do not try them — and report the rest
honestly as verified or not verified. Do NOT claim a manual check you did not
perform.

## Report

Write the report to
`.superpowers/sdd/2026-12-02-minimax-usage-widget/task-16-17-report.md` and
reply with only: status, commits, a one-line test summary, what you verified
empirically, your concerns, and the report path.
