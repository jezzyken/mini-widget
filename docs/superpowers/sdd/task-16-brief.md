# Task 16 — minimize to tray

Requested by the user: "add feature to minimize on tray".

## Goal

The card can be dismissed into the system tray. The app keeps running — the poll
loop, the session watcher and the alarm all keep working — and the tray icon
brings the card back.

Closing the window must never kill the app. The only way out is the tray's
"Quit".

## Where to work

- Repository root (a git worktree): `C:\Users\jezre\Documents\proj\mini-widget\.worktrees\minimax-widget`
- Branch: `feature/minimax-widget`
- Base commit: whatever the tip is when this task starts — record it before you
  touch anything.

Never `cd` into the main checkout at `C:\Users\jezre\Documents\proj\mini-widget`.

## Hard rules

Same as the fix wave: absolute cargo path, no `vcvars64.bat`, never
`npm run tauri dev`, NO new dependency, never dispatch a subagent, conventional
commit messages with no `Co-Authored-By` and no AI attribution, `git add`
explicit paths, pristine test output, `cargo test` + `cargo build` +
`node --test` + `npm run build` all green before committing.

## What to change

### 1. A hide button in the card's header

`index.html` — next to the existing pause button, add a small button that
hides the card. It must be a real `<button>` (the Tauri drag script exempts
`BUTTON` elements from a `data-tauri-drag-region="deep"` subtree, exactly as it
already exempts the pause button, so the button will not start a window drag).

Give it `title="Hide to tray"` and a visible, muted glyph — a "—" or a
down-chevron, matching the existing pause button's styling in `src/style.css`.
Give it a stable `id` so the frontend can bind to it, and make sure it is not
inside a form.

`src/main.ts` — bind its click to a new `hide_widget` command. Follow the
pattern the other buttons already use in that file.

`src/style.css` — style it to match the pause button. Keep the header's layout
unchanged apart from the added button; the card is 300×224 and the layout
headroom is ~90 px, so there is room, but do not let the header wrap.

### 2. A `hide_widget` command

`src-tauri/src/lib.rs` — add a `hide_widget` command alongside the existing
eight. It hides the card's window and does nothing else: it does NOT touch the
monitoring state, the watch, the alarm, or the poll loop.

Use a Rust command rather than `getCurrentWindow().hide()` from
`@tauri-apps/api/window`: the frontend capability set does not include
`core:window:allow-hide`, and the Rust side needs no new capability. The
command must be registered in `generate_handler!` with the other eight.

Every command in this crate emits `"widget-state"` and returns the view — but
`hide_widget` changes no state, so it does not need to emit. Return the
`WidgetState` anyway, for consistency with the other commands.

### 3. Closing the window must hide it, not quit the app

`src-tauri/src/lib.rs` — the app currently quits when its only window closes.
Intercept the close request so the window is hidden instead and the app stays
alive in the tray.

There is already a window-event handler in `setup` (it handles
`WindowEvent::Focused(true)` for the acknowledgement, ruling R8). Add
`WindowEvent::CloseRequested` handling to it: call `api.prevent_close()` and
then hide the window.

Do NOT use `app.exit()` or `std::process::exit` anywhere.

### 4. The card must be visible at launch

`tauri-plugin-window-state` restores the window's saved state on startup, and
its state includes the window's visibility. If the user hides the card and then
quits from the tray, the saved state says "hidden" — and the next launch would
come up with no card at all, which looks like the app failed to start.

In `setup()`, after the plugin has restored the state, explicitly show the
window. The card always appears on launch; hiding it is a per-session action.

### 5. The alarm must still work while the card is hidden

Nothing in this task may make the alarm depend on the window being visible. The
poll loop, the watch loop and the alarm loop are independent of window
visibility — the chime and the toast must still fire when the card is hidden.

State that explicitly in the code where it is not obvious, so a later reader
does not "tidy" it.

## What NOT to change

- The tray's existing items and their behaviour. The Toggle item already shows
  and hides the card, and it already acknowledges the alarm when it shows the
  window (ruling R8).
- The tray's "Quit" item — it must still exit the app completely.
- The card's layout, colours, fonts or the drag region.
- The alarm, the poll loop, the watch loop or the completion trigger.

## Acceptance criteria

1. `cargo test`, `cargo build`, `node --test`, `npm run build` all green.
2. The hide button hides the card; the app keeps running (the process stays
   alive, and the poll loop keeps polling).
3. Clicking the tray icon's Toggle brings the card back, focused.
4. The alarm still fires — chime and toast — while the card is hidden.
5. After hiding the card and quitting from the tray, the next launch shows the
   card.
6. The tray's Quit still exits the app.

Items 2–6 cannot be automated in this environment. Measure and report what you
can with the existing Python + ctypes probe in the SDD workspace
(`winscan.py`, `winscan2.py`, `printwin.py`) — `Add-Type` and
`Assembly.LoadFrom` are blocked here, so do not try them — and report the
rest as manually verified or not verified. Do not claim a manual check you did
not perform.

## Report

Write the report to
`.superpowers/sdd/2026-12-02-minimax-usage-widget/task-16-report.md` and reply
with only: status, commits, a one-line test summary, what you verified
empirically, your concerns, and the report path.
