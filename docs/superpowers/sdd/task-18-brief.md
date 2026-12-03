# Task 18 — the alarm fires for the session's turn ending, not for each agent

**The user changed their mind on one point, and this task implements the change.**

Earlier they asked for the alarm to fire for "all agent if finished". They have
now clarified:

> "i want to add alarm only if the session task end, not every agent task"

So the alarm must ring when **the watched session's own turn ends** — when
Claude Code finishes a turn and hands control back to the user — and must NOT
ring when an individual background agent finishes.

## Why this task exists

Task 16+17 (already implemented, commit(s) in the branch history as they stand)
added a second alarm trigger: a `queue-operation` entry in the parent's
transcript whose content carries a `<task-notification>`, filtered on
`operation == "enqueue"`. That trigger rings the alarm when a BACKGROUND AGENT
finishes.

That trigger must be REMOVED. The alarm must have exactly one trigger: the
watched session's own turn ending.

## What to do

### 1. Remove the agent-completion trigger

`src-tauri/src/session.rs` — delete:

- `pub struct AgentCompletion { pub task_id: String, pub status: String, pub summary: String }`
- `pub fn agent_notification_from_line(line: &str) -> Option<AgentCompletion>`
- every test that exercises `agent_notification_from_line` (there are
  approximately six, including the `AGENT_NOTIFICATION`, `COMMAND_NOTIFICATION`
  and `HAND_BACK` fixtures)
- the module-level doc comment that describes the `<task-notification>` parsing,
  or rewrite it so it no longer claims the module parses agent notifications

`src-tauri/src/lib.rs` — delete the block in the watch loop that calls
`session::agent_notification_from_line(line)` and fires the alarm for it
(it is around line 467 in the version Task 17 produced — read the file, do not
trust the line number).

Make sure NOTHING else in the crate still calls the removed function.

### 2. Keep exactly one trigger

The remaining trigger is the existing one in `src-tauri/src/session.rs`:

```rust
pub fn completion_from_line(line: &str) -> Option<Completion>
```

which fires when the line is an `assistant` entry whose `message.stop_reason` is
`"end_turn"`, whose `message.content` carries a `"text"` block, and whose
`isSidechain` is not `true`.

That IS "the session task ended". It is verified against a real corpus
(591 fires across the user's transcripts) and it must not change. Do NOT alter
its semantics, its tests or its fixtures.

### 3. The alarm's title and excerpt

With the agent trigger gone, the alarm's title and excerpt come only from the
session's own final answer — which is what the user wants to see.

If the implementation gives the alarm a title or excerpt that was populated
from the agent notification (for example an agent's description like
`Implement Task 5: state`), change it so it comes from the session's final
answer text instead. The `AlarmView { title, excerpt, turns }` shape stays
exactly as it is — do NOT add a field and do NOT change `WidgetState`.

### 4. Do not change anything else

- The completion trigger's `isSidechain` rule.
- `Tailer`'s contract, its 8 MiB buffer cap, its per-poll `reset` semantics
  (ruling R38), or the `read_title` behaviour.
- The window, the tray, the card's layout, the colours, or the poll loop.
- Task 16's minimise-to-tray behaviour and the "the alert pops the card back
  up" behaviour — those stay.

### 5. Tests

- The existing `completion_from_line` tests must still pass, unchanged.
- There must be NO test asserting that a `<task-notification>` line produces an
  alarm, and no test asserting that an agent's description becomes the alarm's
  title.
- Add ONE test at the level you can reach most cheaply that pins the new
  behaviour: that an assistant `end_turn` with a text block still produces a
  completion, and that the removed notification path no longer exists. If the
  watch loop is not directly unit-testable (it lives inside a
  `tauri::async_runtime::spawn`), pin it at the `session.rs` level: assert
  that `completion_from_line` fires for an `end_turn` line and that
  `completion_from_line` returns `None` for a `<task-notification>` line.

## Hard rules

Unchanged from the earlier tasks: absolute cargo path
`C:/Users/jezre/.cargo/bin/cargo.exe`, no `vcvars64.bat`, never
`npm run tauri dev`, NO new dependency, never dispatch a subagent, a
conventional commit message with no `Co-Authored-By` and no AI attribution,
`git add` explicit paths, and `cargo test` + `cargo build` + `node --test` +
`npm run build` all green before committing.

Commit message: `fix: ring the alarm only when the session turn ends`

## Acceptance criteria

1. `cargo test`, `cargo build`, `node --test`, `npm run build` all green, with
   the same test counts as before minus the removed tests.
2. A background agent finishing does NOT ring the alarm.
3. The watched session's turn ending DOES ring the alarm — chime and toast.
4. The alarm's title and excerpt describe the session's final answer.

Items 2–4 cannot be fully automated here. Measure what you can and report the
rest honestly as verified or not verified. Do NOT claim a manual check you did
not perform.

## Report

Write the report to
`.superpowers/sdd/2026-12-02-minimax-usage-widget/task-18-report.md` and reply
with only: status, commits, a one-line test summary, what you verified
empirically, your concerns, and the report path.
