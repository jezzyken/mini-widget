# Alarm Idle Gate — Implementation Plan

> **For agentic workers: REQUIRED SUB-SKILL:** Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task.

**Goal:** The alarm must ring only when the watched session is genuinely idle — a turn has finished *and* no background subagent is still running.

**Architecture:** The transcript already carries the signal. Claude Code writes a `system` / `turn_duration` record immediately after each finished turn, and that record carries `pendingBackgroundAgentCount` — the number of background subagents still running. The field is **absent** (never `0`) when nothing is pending. So the fix is a gate: hold the completion when the turn ends, and release it only when the matching turn-end record says no subagent is outstanding.

**Tech Stack:** Rust 2024 (Tauri v2 backend), vanilla TypeScript (no frontend change needed).

**Spec:** `docs/superpowers/specs/2026-12-02-minimax-usage-widget-design.md` §2 (goals), §6 (the alarm), §8 (error handling). Research record: `docs/superpowers/sdd/probe_pairing.py`, `probe_pending.py`, `probe_background.py`, `probe_background2.py`, `probe_cmdids.py`, `probe_sequence.py`.

---

## Global Constraints

These bind every task below and are copied verbatim into the task brief.

- **The alarm rings only when the session is idle.** A turn ending is not enough: if a background subagent is still running, the completion is HELD and the alarm stays silent. It is released when a later turn-end record reports no pending subagents.
- **The harness's own counter is the authority for subagents.** `pendingBackgroundAgentCount` is absent when nothing is pending; treat absent as zero. Never re-implement the count from the transcript.
- **Background shell commands do NOT block the alarm.** The user decided this explicitly. Claude Code's `pendingBackgroundAgentCount` does not count them, and its command notifications do not carry a matching tool-use id (15 of 121 launches never match; 129 notifications arrive for commands launched elsewhere), so tracking them would risk the alarm never firing. Do not add command tracking.
- **`completion_from_line`'s semantics must not change.** It still fires only for an `assistant` entry with `message.stop_reason == "end_turn"`, a `"text"` content block, and `isSidechain != true`. Task 18's test `only_the_end_of_the_session_turn_completes` must still pass.
- **No new dependency**, of either ecosystem. No `Cargo.toml` or `package.json` change.
- **The alarm's repeat-until-acknowledged behaviour, the 30 s chime repeat, the toast, the pop-up-the-card behaviour and the whole `AlarmView { title, excerpt, turns }` shape stay exactly as they are.**
- **Rust tests**: `C:\Users\jezre\.cargo\bin\cargo.exe test` must be green (141 tests before this change). Frontend tests: `node --test` must stay green (32 tests). No frontend change is expected.
- **Commit messages** are conventional, with no `Co-Authored-By` trailer and no AI attribution.
- **The worktree root is `C:\Users\jezre\Documents\proj\mini-widget\.worktrees\idle-gate`**, branch `feature/idle-gate`. Every path in this plan is relative to that root.

---

## Review Focus

The five failure modes most likely to bite a user. Each must get a test in the task that owns it.

1. **The alarm never fires.** If the gate holds a completion and the release condition is subtly wrong, the user sits in front of a silent widget and assumes the feature is broken. Every release path needs a test, including the "the turn-end record arrives with the field absent" case.
2. **The alarm fires while a subagent is still running.** This is the bug being fixed. A test must hold a completion, then see a turn-end record reporting pending subagents, and assert that nothing is released.
3. **The gate leaks across turns.** A completion held from turn 1 must not be released by turn 2's turn-end record if turn 1's own record reported pending subagents. Each turn's completion and each turn's record must be paired.
4. **The count is mis-parsed.** The field is absent, not `0`, in the idle case, and it is a number when present. A non-numeric value must not be read as "idle".
5. **The deferred excerpt is wrong.** The alarm must show the held session answer, not an empty string or a stale one, and the count of completed turns must not change.

---

## Task structure

| # | Task | Files | Produces |
|---|------|-------|----------|
| 1 | The idle gate | `src-tauri/src/session.rs`, `src-tauri/src/alarm.rs`, `src-tauri/src/lib.rs` | `TurnEnd`, `turn_end_from_line`, `AlarmGate`, the watch loop wiring, tests |

One task. It is one behavioural change with one test cycle.

---

### Task 1: The idle gate

**Files:**
- Modify `src-tauri/src/session.rs` — add the turn-end parser.
- Modify `src-tauri/src/alarm.rs` — add the gate.
- Modify `src-tauri/src/lib.rs` — wire the watch loop to the gate instead of ringing directly.
- Modify `src-tauri/src/lib.rs`'s module list — nothing new to declare (`session` and `alarm` already exist).

**Step 1: Write the failing tests.**

In `src-tauri/src/session.rs`, add:

```rust
/// What Claude Code recorded when a turn ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TurnEnd {
    /// The turn ended and no background subagent was still running.
    Idle,
    /// The turn ended with this many background subagents still running.
    SubagentsPending(u32),
}
```

and a parser `pub fn turn_end_from_line(line: &str) -> Option<TurnEnd>` that:
- returns `None` unless the line parses as a JSON object with `"type": "system"` and `"subtype": "turn_duration"`;
- returns `TurnEnd::Idle` when `pendingBackgroundAgentCount` is absent (the harness omits it entirely when nothing is pending) or is the number `0`;
- returns `TurnEnd::SubagentsPending(n)` when it is a positive number;
- returns `TurnEnd::SubagentsPending(1)` when the field is present but is not a number — a malformed count must never be read as "idle".

Tests, each with a real-shaped fixture line:
- `turn_end_reports_the_pending_subagent_count`
- `an_absent_count_means_the_session_is_idle`
- `a_zero_count_means_the_session_is_idle`
- `a_malformed_count_is_not_idle`
- `an_assistant_line_is_not_a_turn_end`
- `a_system_line_that_is_not_a_turn_duration_is_not_a_turn_end`
- `a_malformed_line_is_not_a_turn_end`

In `src-tauri/src/alarm.rs`, add a small pure state machine:

```rust
/// Holds a finished turn's answer until the session is known to be idle.
#[derive(Debug, Default)]
pub struct AlarmGate {
    held: Option<String>,
}
```

with:
- `pub fn hold(&mut self, excerpt: String)` — remember the answer, replacing any earlier held one;
- `pub fn release(&mut self, end: TurnEnd) -> Option<String>` — if `end` is `TurnEnd::Idle` and something is held, take it and return it; otherwise keep holding and return `None`;
- `pub fn held(&self) -> Option<&str>` — for tests.

Tests:
- `an_idle_turn_end_releases_the_held_answer`
- `a_turn_end_with_pending_subagents_keeps_holding`
- `a_second_turn_end_with_pending_subagents_still_holds`
- `nothing_is_released_when_nothing_was_held`
- `a_new_answer_replaces_the_held_one`
- `the_gate_is_empty_after_a_release`

**Step 2: Run the tests to see them fail.**

```
C:\Users\jezre\.cargo\bin\cargo.exe test
```
Expect compile errors for the missing items — that is the RED state. Record the output.

**Step 3: Implement the parser in `src-tauri/src/session.rs`.**

Parse with `serde_json::Value`. The field lives at the top level of the record, next to `"type"` and `"subtype"`. Keep the existing module documentation accurate — it currently describes what a completion is; add a paragraph describing the turn-end record and the fact that the count is absent when nothing is pending.

**Step 4: Implement the gate in `src-tauri/src/alarm.rs`.**

`alarm.rs` must be able to name `TurnEnd`, so import it from `session`. Do not create a circular dependency: `session` must not depend on `alarm`.

**Step 5: Wire the watch loop in `src-tauri/src/lib.rs`.**

Today the watch loop turns a completion straight into an alarm. Change it so that:
- a completion is **held** by the gate, not rung;
- a turn-end record calls `gate.release(...)`, and only a `Some(excerpt)` is rung.

Keep the existing alarm path byte-for-byte: the same excerpt, the same title, the same `AlarmEpisode`/`fire` call, the same chime, the same toast, the same pop-up-the-card behaviour, the same repeat-until-acknowledged semantics.

**Step 6: Run the whole suite.**

```
C:\Users\jezre\.cargo\bin\cargo.exe test
```
Expect 141 + the new tests, all green, and no new warnings beyond the two tolerated "unused dependency" manifest warnings.

Also run `node --test` and confirm 32 tests still pass (no frontend change is expected, but the suite must stay green).

**Step 7: Commit.**

```
git add src-tauri/src/session.rs src-tauri/src/alarm.rs src-tauri/src/lib.rs
git commit -m "feat: hold the alarm until the session has no subagents running"
```

---

## Notes for the executor

- The `pendingBackgroundAgentCount` field lives at the **top level** of the `system` record, not nested. A real record looks like:
  `{"type":"system","subtype":"turn_duration","durationMs":12345,"messageCount":7,"pendingBackgroundAgentCount":2}`
  and the idle case is the same record with the field **absent**.
- The turn-end record arrives on the line **immediately after** the assistant's `end_turn` line — measured: 618 of 697 turn-end records in the corpus are directly preceded by an `end_turn` with a text block, and a turn-end record is never followed by more assistant work.
- The gate lives in the watch loop's per-line handling, so it must be **per watched session**, not global. It does not need to be shared with the alarm module's `AlarmEpisode`.
- The watch loop already ignores a poll's `lines` when the tailer's `reset` flag is true (ruling R38). Do not change that.
- Do not touch `Tailer`, the poll loop, the tray, the frontend, or `tauri.conf.json`.
