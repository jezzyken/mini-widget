# Every ruling made while building the MiniMax usage widget

The work was done with the `superpowers:subagent-driven-development` skill: one task
at a time, each implemented by a fresh subagent, reviewed by another, and fixed in
rounds. This file is the record of the decisions that were made along the way — the
ones that changed the product, the ones that changed the code, and the ones that
changed how the work was run.

Two branches contributed rulings and both reused the numbers `R1`, `R2`, … so they
are listed separately.

---

## The build branch (15 tasks, `feature/minimax-widget` → `master`)

### Product

- **R6** — The alarm's chime is exactly 15 876 samples: each note is 114 ms of tone
  plus 6 ms of silence, three notes at 44 100 Hz, and the gaps come *out of* each
  note rather than being added on top.
- **R7** — `WatchState::NotFound` means "a persisted watch could not be restored at
  startup"; a user-initiated watch that fails returns an error and leaves the watch
  runtime completely untouched.
- **R8** — The window regaining focus, the card being shown from the tray, and the
  tray's own "Stop alarm" all acknowledge a ringing alarm.
- **R9** — `refresh_now` never re-enables monitoring; the indicator stays `PAUSED`.
- **R11** — The installed app is launched from its Start-menu shortcut so Windows
  registers its AppUserModelID — without that the toast is branded "Windows
  PowerShell" instead of the widget.
- **R12** — `monitoring_enabled` defaults to **true** in both the hand-written
  `Default` impl and the serde default. The user asked for it to start by default.
- **R23** — The quota's two windows are plain values, not `Option`s; a window that
  does not apply is dropped when the view is built rather than carried as `None`.
- **R25** — The alarm's existing fire-once behaviour is kept; a second completion
  while the alarm rings adds to the count and does not restart the chime.
- **R27** — `read_title` reads the last `ai-title` record in the first mebibyte of a
  transcript.
- **R28** — The watch row's turn count comes from the alarm, not from a second
  counter kept in parallel.
- **R33** — A reviewer must never run cargo while an implementer is working: the
  implementer's half-written code makes the reviewer's build fail for the wrong
  reason.
- **R40** — The poll controller is seeded from the saved `monitoring_enabled`, so a
  "monitoring off" survives a restart.
- **R43** — The alarm fires after the watch lock is released and re-checks, under
  the alarm lock, that the watch is still armed and still points at the same
  session.
- **R44** — A failed manual refresh must emit the view before returning its error,
  or the card keeps showing a stale indicator until the next poll.
- **R45** — The countdowns are derived on the server from a last-success timestamp
  that is never cleared, so a failed poll cannot make a countdown jump forward.
- **R46** — The acknowledgement is bound to `mousedown` on the card, and the
  consequence — grabbing the card to move it also silences a ringing alarm — is
  accepted, because every alternative is more fragile than the defect.

### Code and correctness

- **R1** — Every path in the plan means the worktree root, never the main checkout.
- **R2** — The scaffold's `.gitignore` is merged, keeping the `.worktrees/` line.
- **R3** — Task 12 creates the watch-row container and never writes to it; Task 13
  owns the whole watch-row state machine.
- **R4** — The tray keeps its own managed state rather than living inside
  `AppState`, so `AppState` keeps its pinned shape.
- **R5** — The tray's "watched" item is informational; copying the session id to
  the clipboard would need a dependency the project does not have.
- **R10** — Task 15's manual checks use the browser's network tab; no logging
  infrastructure is added for them.
- **R13** — Every brief's `cd` path means the worktree root.
- **R14** — Task 10 does not create the tray; Task 14 does.
- **R15** — Every command emits `widget-state` *and* returns the view.
- **R16** — Review diffs are trimmed: the generated lockfiles and the icon binaries
  are excluded, and their facts are checked once by hand.
- **R17** — The scaffold test is a real regression guard: it parses
  `tauri.conf.json` and asserts the window's size, identifier and frameless-ness.
  It does not use `generate_context!()`, which would need `dist/` at compile time.
- **R18** — A task was dispatched while the previous task's re-review was still
  running; the review reads a frozen diff and is read-only, so there was no file
  conflict.
- **R19** — A re-review that hung with no output after fifteen minutes was stopped
  and ruled verified by reading its whole diff.
- **R20** — Every module is declared `pub mod X;`. A private module in a binary
  crate warns about every item it holds, which would break the project's
  warning-free-output rule.
- **R21** — Fix rounds use a fresh implementer: the session has no way to resume a
  finished subagent.
- **R22** — The quota review was split into two passes, because its diff was larger
  than one context.
- **R24** — The `USERPROFILE` fallback was left for manual verification rather than
  patched blind.
- **R26** — A failed poll clears the last-success timestamp. **Reversed by R51.**
- **R29** — The tailer task was re-dispatched fresh rather than resumed.
- **R30** — The plan's test-count clause was superseded by the per-task counts.
- **R31** — The toast's AppUserModelID is the app's identifier, set explicitly.
- **R32** — R6's original wording was wrong about where the gaps come from.
- **R34** — The reviewer flagged as Important the one thing that would have made
  the widget silently wrong: it was not parked.
- **R35** — Task 10 was split into 10a (the view types) and 10b (the wiring), so
  neither had to know about the other's internals.
- **R36** — Implementers are serialised, because every task adds a line to
  `lib.rs`.
- **R37** — Two implementers may run at once when their file sets and build tools
  are disjoint — **extended**: they must also not share the git index, because
  `git commit` commits the whole index.
- **R38** — The tailer's `reset` flag is per-poll and not sticky: the arming poll
  reports `reset` with an empty line list, and the next poll's lines are new.
- **R39** — The frontend's test file uses two per-line `// @ts-ignore` comments
  rather than a file-level `@ts-nocheck`, so type checking stays live in the test
  bodies.
- **R41** — `WatchRuntime` is neither `Clone` nor `Debug`. **Superseded by R42.**
- **R42** — The tailer's take/put-back was a real lost-update race: a concurrent
  watch could be dropped and a concurrent unwatch resurrected.
- **R49** — A reviewer's diff file is checked for existence and the right base SHA
  before the reviewer is dispatched; three reviewers died on a path that did not
  exist and fell back to an untrimmed `git diff`.
- **R50** — The whole-branch review runs as one reviewer over the whole diff plus a
  condensed brief; splitting it would destroy the cross-module view that makes it
  worth doing.
- **R51** — Two earlier deferrals are reversed on the reviewer's evidence: a failed
  poll must not make the countdown jump, and a transient read error must not
  disarm the alarm.
- **R52** — The fix wave is one implementer, not one fixer per finding.

### Runtime (measured on the installed build, not assumed)

- **D1** — The window was at the bottom-right with about a third of it off-screen.
  It is now placed at the top right of the primary monitor with a 24 pixel inset.
- **D2** — `skipTaskbar` had not taken effect, so the widget had a taskbar button.
- **D3** — `transparent` had not taken effect either, so the card's rounded corners
  were black rather than see-through. The window is now created explicitly in Rust.

---

## The alarm-idle-gate branch (`feature/idle-gate` → `master`)

### Product

- **R2** — Only **subagents** block the alarm; background shell commands do not.
  Claude Code's `pendingBackgroundAgentCount` is the harness's own counter for
  subagents, while its command notifications carry no matching tool-use id — 15 of
  121 background-bash launches never match a notification, and 129 command
  notifications arrive for commands launched elsewhere — so tracking commands
  ourselves would risk the alarm never firing at all.
- **R3** — The trigger is **deferred**, not dropped: a completion is held by a gate
  and released only by the turn-end record that reports no pending subagent. The
  existing completion semantics stay untouched.
- **R5** — The harness's string "Waiting for N background agent(s) to finish" is a
  rendering of `pendingBackgroundAgentCount`, not a separate transcript artefact.
- **R6** — The release condition is a turn-end record whose count is absent or
  zero. No timeout fallback is added, because a timeout would ring during a
  genuinely long-running agent — exactly what was asked to avoid. The cost: in a
  session that is abandoned with an agent outstanding, the alarm stays silent.
- **R13** — The reviewer's first Important finding — that the gate must pair a
  completion with a *specific* turn-end record — was **withdrawn**. Any idle record
  releases the held answer, which is what the design intends, and no pairing field
  exists in the gate at all.
- **R14** — The reviewer's second Important finding was **real**: the episode's turn
  count and the gate's count were separate, so a deferred turn could be counted
  twice or not at all. Both are now one value.
- **R15** — The `isSidechain` guard now fails **closed** on a value it cannot read,
  in both the completion path and the turn-end path; a field that is absent still
  counts as the session's own turn end, because real turn-end records do not carry
  it.
- **R16** — Five of the re-review's eight minor findings were closed; three were
  left as wording or redundancy.
- **R17** — The fail-safe guard was applied to the completion path as well as the
  turn-end path, because the identical fail-open expression stood in both places
  and real transcripts never carry a non-boolean `isSidechain`.
- **R1**, **R4**, **R7**, **R8**, **R9**, **R11**, **R12** — Worktree discipline;
  module placement (`session.rs` for parsing, `alarm.rs` for policy, no cycle); a
  pre-quoted code digest for the implementer because the source tree was larger
  than the context; the gate living in `WatchRuntime` so one session's held answer
  can never be released by another's record; the completion and the turn-end record
  arriving on consecutive lines of the same poll; a lean prompt file for the
  reviewer after two reviewers died on context; and the three named risks handed
  to the reviewer.
