# SDD ledger — plan: docs/superpowers/plans/2026-12-04-alarm-idle-gate.md

## Todos

- [ ] Task 1: The idle gate — `TurnEnd`, `turn_end_from_line`, `AlarmGate`, the watch-loop wiring, tests

## Rulings

- **R1** — Every path in the plan means the worktree root `C:\Users\jezre\Documents\proj\mini-widget\.worktrees\idle-gate`, branch `feature/idle-gate`, base `c44b119`. The main checkout `C:\Users\jezre\Documents\proj\mini-widget` (branch `master`) must not be touched. Cost if wrong: the change lands on master and the worktree diverges.
- **R2** — The user answered the design question directly: **only subagents block the alarm.** Background shell commands do not. Rationale: Claude Code's `pendingBackgroundAgentCount` is the harness's own authoritative counter for subagents, while its command notifications do not carry a matching tool-use id (measured: 15 of 121 background-bash launches never match a notification; 129 command notifications arrive for commands launched elsewhere), so tracking commands ourselves would risk the alarm never firing. Cost if wrong: the alarm can ring while a long background build is still running — an early ring, never a silent one.
- **R3** — The alarm's trigger is DEFERRED, not dropped. A completion is held by a gate; it is released only by the turn-end record that reports no pending subagent. This keeps the existing `completion_from_line` semantics untouched (Task 18's test must still pass) and puts the new logic in one small, testable place.
- **R4** — `TurnEnd` and `turn_end_from_line` go in `session.rs` (transcript parsing, beside `completion_from_line`); `AlarmGate` goes in `alarm.rs` (alarm policy, beside `AlarmEpisode`). No new module, no circular dependency: `session` must not depend on `alarm`, `alarm` may depend on `session`.

## Pre-flight scan

One task, three files, no pair of tasks to compare. The task's own text agrees with itself: the tests it specifies (7 parser tests, 6 gate tests) match the code it specifies (`turn_end_from_line`, `AlarmGate`), and the files it creates (`session.rs`, `alarm.rs`, `lib.rs`) are the files it later touches. No conflict found; proceed.

## Progress

- Base recorded: `c44b119`.

## Follow-up research — the user's example, verified

The user clarified the rule with the harness's own UI string:

> "for clarification. The alarm should ring if the task is done, no background task or agent waiting to finished"
> "for example if there is \"Waiting for 1 background agent to finish\" it should not alarm or notify since there is still working in the background"

**The string itself is NOT in the transcripts.** A corpus-wide grep for "Waiting for 1 background agent to finish" matches only this very conversation (the user's message and my own reasoning about it). It is a Claude Code UI-only string, so it cannot be the widget's trigger. It is, however, the harness rendering its own counter — which is exactly the `pendingBackgroundAgentCount` field in the transcript's `system` / `turn_duration` record. So the implementation already matches the user's example: a record saying `pendingBackgroundAgentCount: 1` is the transcript form of "Waiting for 1 background agent to finish", and the gate holds the alarm there.

**New measurements over the 144 main transcripts (103 sessions carry turn-end records):**

- 140 turn-ends reported `pendingBackgroundAgentCount > 0`.
- **129 of those 140 (92%) are eventually followed by a turn-end with the field ABSENT** — the idle release point. Only 11 never are, and 6 of those are sessions whose transcript simply stops while an agent was outstanding (the user closed or abandoned the session); the rest are live sessions whose last record still reports pending.
- Cross-tabulating the harness's counter against an independently computed outstanding-agent count (Agent tool_use launches minus agent-completion notifications seen so far) confirms the harness's field is the authority: `pending absent` → our count 0 in 536 records; `pending 1` → our count 1 in 52, 2 in 28; `pending 2` → 2 in 6, 3 in 19; `pending 3` → 3 in 2, 4 in 6; `pending 4` → 4 in 3. Our own tally drifts because 15 of 121 background-bash launches never match a notification and 129 command notifications carry no matching id — which is exactly why the harness's counter is used and not a self-computed one.
- The realistic "walked away" path is covered: when a background agent finishes, the harness delivers the result to the session and the assistant produces another turn, whose turn-end record reports the field absent → the gate releases. If the assistant starts ANOTHER agent in that turn, the field reports > 0 again and the gate keeps holding, chaining correctly until the session is genuinely idle.
- The gate holds the LATEST completion's excerpt (a newer completion replaces an older held one), so the alarm eventually reports the session's final answer rather than an earlier "I will wait for…" message.

**Conclusion: the plan as written already satisfies the user's example. No design change.**

## Rulings added

- **R5** — The harness's UI string "Waiting for N background agent(s) to finish" is a rendering of `pendingBackgroundAgentCount`, not a separate transcript artifact. The widget keys on the transcript field, which is the same thing. Cost if wrong: none identified — the two readings agree.
- **R6** — The release condition is "a turn-end record whose `pendingBackgroundAgentCount` is absent or zero". 92% of pending turn-ends reach one; the residual 8% are sessions whose transcript ends while an agent was outstanding, where alarming would be wrong anyway. No timeout fallback is added, because a timeout would ring during a genuinely long-running agent — the exact thing the user asked to avoid. Cost if wrong: in an abandoned session the alarm stays silent.

## Progress

- Task 1 implementer running.

## Rulings added

- **R7** — The implementer gets a pre-quoted CODE DIGEST, not the source tree. The Rust sources are ~5 428 lines; the first implementer read them and died with "Prompt is too long" (upstream MiniMax context). The digest quotes `session.rs:55-134`, `state.rs`'s `WatchRuntime` and `lib.rs:400-518` verbatim, lists the ONLY line ranges that may be read, and names the files that must not be read. Cost if wrong: a second context death and another lost cycle.
- **R8** — The gate lives in `WatchRuntime` (`state.rs`), not as a local in the watch loop, so a completion held for session A can never be released by session B's turn-end record. `state.rs` already imports `crate::alarm::AlarmEpisode`, so `state.rs -> alarm.rs` is an existing dependency and `alarm.rs -> session.rs` is new; neither introduces a cycle (`alarm.rs` imports nothing from the crate today). This adds `state.rs` to the task's file set — the plan listed three files.
- **R9** — The turn-end record and the completion arrive on consecutive lines of the same poll (the assistant's `end_turn` line, then the `system`/`turn_duration` line), so one pass over `result.lines` meets both. A completion is HELD by `watch.gate.hold(...)`; a turn-end calls `watch.gate.release(end)`, and a `Some(excerpt)` is pushed onto the existing `completions` vector so the firing path — `state.fire_alarm`, the pop-up, the chime, the toast — stays byte-for-byte unchanged.

### Task 1 — implemented (c44b119..ac25212)

Commit `ac25212 feat: hold the alarm until the session has no subagents running`
(4 files, +256/-2: session.rs, alarm.rs, state.rs, lib.rs). cargo test 154 passed
(141 baseline + 13 new), node --test 32 passed. TDD RED: `error[E0425]: cannot
find function turn_end_from_line` plus unresolved TurnEnd/AlarmGate imports, 25
errors, exit 101; GREEN: 154 passed.

- session.rs: `TurnEnd { Idle, SubagentsPending(u32) }` and
  `turn_end_from_line` — absent field or 0 -> Idle, positive -> SubagentsPending(n),
  present-but-not-a-number -> SubagentsPending(1), never idle.
- alarm.rs: `AlarmGate { held: Option<String> }` with `hold` / `release` / `held`.
- state.rs: `WatchRuntime.gate` — one gate per watched session, so a held
  completion can never be released by another session's record (R8).
- lib.rs: the watch loop holds a completion and pushes to `completions` only when
  a turn-end releases it. The firing path (fire_alarm, new_episode, reveal_widget,
  chime, toast, publish, and the reset/rotated/unreadable/missing branches) is
  byte-for-byte unchanged (R9).
- Implementer's concerns, recorded for the reviewer: (1) `start_watch` clears the
  gate unconditionally, so re-watching the SAME session discards a pending
  answer — judged correct, because the new tailer arms at the end of the
  transcript so neither the held completion nor its release record would ever be
  read again; keeping it would let a FUTURE turn-end release a stale answer.
  (2) no end-to-end test drives the whole watch loop with a fixture transcript.
  (3) the corpus numbers were not re-derived and the widget was not run against a
  live transcript.
- Review diff: `review-c44b119..ac25212.diff` (13 130 bytes, commit list + full
  commit messages + stat summary + the full diff).

### Task 1 — reviewed

Reviewer dispatched with the task-reviewer template, the binding global
constraints, the five Review Focus failure modes, and the R7 context-budget
instruction.

### The spec and the plan (R10)

The design spec and the plan are updated in the same branch as the code.
- `docs/superpowers/specs/2026-12-02-minimax-usage-widget-design.md`: the §2 goal
  now says the alarm rings when the session goes IDLE; a new anti-goal says the
  alarm must not fire while the session is still working; a new §6 subsection
  "The idle gate" documents the turn-end record, the ABSENT-not-zero counter, the
  three-way table, the harness-is-the-authority rule, the 92% release
  measurement, the no-timeout-fallback decision, the per-session gate, and the
  background-command carve-out; §6's alarm lead-in now says "when a held
  completion is released"; §10 gains a manual verification step for the gate.
- `docs/superpowers/plans/2026-12-04-alarm-idle-gate.md` committed.
- Commit `c73aa93 docs: record the deferred alarm and the idle gate` (empty body).

### Task 1 — implemented, and the reviewer's context problem

- Commit `ac25212 feat: hold the alarm until the session has no subagents running` (4 files,
  +256/-2). cargo test 154 passed / 0 failed (141 baseline + 13 new), node --test 32 passed.
  RED: `error[E0425]: cannot find function turn_end_from_line` + unresolved TurnEnd/AlarmGate
  imports, 25 errors, exit 101. GREEN: 154 passed. Empty commit body.
- The implementer's three concerns, for the reviewer: (1) `start_watch` clears the gate
  unconditionally, so re-watching the SAME session discards a pending answer — judged correct,
  because the new tailer arms at EOF so neither the held completion nor its release record would
  ever be read again, and keeping it would let a FUTURE turn-end release a stale answer;
  (2) no end-to-end test drives the whole watch loop with a fixture transcript; (3) the corpus
  numbers were not re-derived and the widget was not run against a live transcript.
- **The FIRST reviewer died with "Prompt is too long"** — it had gone off to read the research
  probe scripts. The diff is only 13 130 bytes, so the prompt itself was not the problem; the
  reviewer's wandering was.
- **Ruling R11 — the reviewer gets a LEAN PROMPT FILE, not a long inline prompt, and it is told
  in the first line that its context budget is tight.** `review-prompt.md` (6 058 bytes) now holds
  the binding constraints, the five failure modes, the named risks, the context-budget rules and
  the output format. Its first section, "Context budget — READ THIS FIRST", states that the
  previous reviewer died by reading the probes, names the ONLY two source ranges that may be
  opened (`session.rs` 1-140, `lib.rs` 400-520) and only if a hunk is cut off mid-function, and
  explicitly forbids reading `docs/superpowers/sdd/probe_*.py`, anything under `~/.claude/`, the
  plan, the code digest, the ledger, the other Rust modules and the frontend. The dispatched
  prompt is ~150 words and points at that file.
- **Ruling R12 — the named risks handed to the reviewer.** (a) Can the gate release a completion
  held in an EARLIER turn from a turn-end record belonging to a LATER turn? What is the intended
  pairing and does the code implement it? (b) Can a turn-end record that does not follow a real
  assistant answer — for example one following a synthetic message — release a stale excerpt?
  (c) `start_watch` clears the gate unconditionally; is that right, and does it interact badly
  with anything?
- Reviewer re-dispatched (ab8aaed9254aed89a, sonnet) with the lean prompt.

### Task 1 review — the verdict, the probes, and the three rulings

- Reviewer ab8aaed9254aed89a (sonnet, 69 266 tokens, 372 s): "Needs fixes". No Critical. Two
  Important: (I1) the gate has no turn identity, so a turn-1 answer can be released by turn 2's
  record; (I2) two completions collapse into one hold and one release, so `AlarmView.turns` counts
  releases instead of completed turns. Plus a third Important (no test for those two sequences)
  and four Minors: no sidechain guard on `turn_end_from_line`; `start_watch` clears the gate
  unconditionally; a float count becomes 1; no test at the wiring level. Two WARN items the
  reviewer could not verify from the diff: whether `pendingBackgroundAgentCount` is top-level,
  and whether sidechain turns produce turn-end records.
- **Both WARN items are now answered by measurement.** Two probes were written and run over all 358
  real transcripts (631 completions, 667 turn-end records): `probe_gate.py` and `probe_pair.py`.
  - `pendingBackgroundAgentCount` is TOP-LEVEL: 137 records carry it (values 1, 2, 3, 4, 9), 530
    omit it, and ZERO records carry it nested anywhere. The gate is not a no-op.
  - The counter is NEVER 0 — present with a positive count, or absent.
  - ZERO sidechain `turn_duration` records exist across all 358 files.
  - EVERY completion is immediately followed by a turn-end record (613 directly, 18 with other
    entries between, 3 followed by another completion).
  - 74 turn-end records are not immediately preceded by a completion: predecessors were an
    assistant entry with no text block (52), an attachment (18), a queue-operation (1), a user
    message (3).
  - Simulating the shipped gate over the whole corpus: 489 releases, of which **2** were released
    by a record that was not the held completion's own record (0.4%), and in BOTH the releasing
    record reported the counter ABSENT — the harness said the session was idle.
- **Ruling R13 — the reviewer's I1 is WITHDRAWN; per-turn pairing is NOT implemented.** The
  reviewer's brief states the binding constraint "the harness's counter is the authority ...
  Never re-implement the count". Under that rule an idle turn-end record from ANY turn means no
  background subagent is running, so releasing on it is correct, and pairing the record to the
  completion would be re-implementing the harness's idleness decision — which the same brief
  forbids. The brief's failure mode 3 therefore contradicts the brief's own binding constraint;
  the spec is the binding authority and the brief is its argument, so failure mode 3 is withdrawn.
  The measured impact of the behaviour the reviewer wanted removed is 2 releases in 489, both at a
  record that reported the counter absent. The behaviour is kept and PINNED BY A TEST as intended.
- **Ruling R14 — the reviewer's I2 is REAL and is being fixed.** `AlarmEpisode::turns` is "the
  count of turns that have finished in this episode" (spec, the alarm section). The gate collapses
  several completions into one hold and one release, so the card UNDERCOUNTS: 631 completions
  produce only 489 releases. `AlarmGate` becomes a counter plus the latest excerpt
  (`turns: u32`, `latest: Option<String>`); `release` returns `Option<(String, u32)>`;
  `AlarmEpisode::fire` takes the count and sets or adds it; `state::fire_alarm` threads it
  through. The count is then exact again (two deferred turns release with a count of 2, matching
  the pre-gate behaviour) and there is no drift across an acknowledgement, because the gate's
  counter is drained at every release. The spec and the plan are updated in the same branch so the
  count's meaning is explicit: the episode begins when the first turn is HELD, not when the alarm
  first rings.
- **Ruling R15 — the two gate Minors are handled as follows.** The `isSidechain` guard on
  `turn_end_from_line` IS added (one line, insurance against a shape change). `start_watch`'s
  unconditional gate clear is KEPT, with the consequence documented in the code and pinned by a
  test: re-watching the same session discards a held answer and the alarm will not ring for that
  turn, because the tailer re-arms at the end of the transcript so that turn's record can never
  be read again.
- Eleven tests are specified, eight at the `AlarmGate` level and three at the `AlarmEpisode`
  level, including the two that pin the ruled behaviour and the two that pin the count.
- Fix brief written to `fix-brief.md` in this workspace.

### Fix round 1 — implemented

- Commit `c42a9a9 fix: count the turns the idle gate defers` (6 files, +607/-52). cargo test 166 passed /
  0 failed / ZERO warnings, node --test 32 passed, cargo build --release exit 0 with no warnings.
- `alarm.rs`: `AlarmEpisode::fire(title, excerpt, turns: u32)` (:303) — a ringing episode ADDS the count
  without restarting the 30 s chime grid, a new episode starts with it, `turns.max(1)` guards a
  zero-count card. `AlarmGate` (:370) is now `turns: u32` + `latest: Option<String>`; `hold` (:383)
  counts the turn as it is held; `release` (:396) returns `Option<(String, u32)>`, taking the latest
  answer AND the drained count together on `Idle` and keeping both on `SubagentsPending`; new
  `turns()` accessor (:414).
- `session.rs`: `turn_end_from_line` (:141) rejects sidechain records (Minor 4) and reads the count
  with `as_f64()` and rounding, so `2.0` is the number 2 rather than the malformed fallback 1;
  `0` is still Idle, unreadable/negative counts still become `SubagentsPending(1)`. The number was
  KEPT in `TurnEnd::SubagentsPending(u32)`, so no `SubagentsPending(_)` pattern changed.
- `state.rs`: `AppState::fire_alarm` (:434) takes `turns: u32` and passes it to `alarm.fire`; the
  lock order, chime and toast are untouched.
- `lib.rs`: `arm_watch` (:270) extracted out of `start_watch` (:287); its doc comment documents the
  Minor 5 consequence in code. `spawn_watch_loop` (:418) collects `Vec<(Option<String>, String, u32)>`
  and threads the count into `fire_alarm`.
- Both docs updated in the same commit: the spec gained "The gate also counts the turns it holds"
  and "Re-watching a session discards a held answer", and the plan's Review Focus failure mode 3
  was rewritten to match Ruling 1 (it previously demanded the pairing that was withdrawn).
- TDD evidence: RED 157 passed / 7 failed -> GREEN 164 passed; a second RED/GREEN cycle for the
  session changes (51 passed / 2 failed -> pass). Logs `red-output.txt` and `green-output.txt`.
- Scoped re-review dispatched against `review-fix1-ac25212..c42a9a9.diff` (47 874 bytes) with the
  lean prompt file `re-review-prompt.md` (R11), which states the context budget, the binding
  constraints, the three rulings, and what to judge.

### Task 1 fix round 1 — re-review verdict, and the polish wave

- Scoped re-review (a738d30c57ec9b631, sonnet, 15 990 tokens): **Approved**. No Critical, no
  Important, eight Minor. The reviewer traced the count through every path and confirmed it is
  incremented exactly once per finished turn at hold time, that a `SubagentsPending` record
  touches neither the answer nor the counter, that `Idle` takes the answer and the drained count
  together in one branch, that the counter is drained at the RELEASE (not at the fire) so the gate
  and the episode can never disagree, that a fresh episode takes the count and a ringing episode
  adds to it without restarting the 30 s chime grid, that the count is zeroed in exactly two
  places (the gate drain and `acknowledge`), and that the parser's malformed path still fails safe
  — a count that cannot be read is never read as idle. It also confirmed `arm_watch` is
  behaviour-preserving, that the spec and plan agree with the code, that all sixteen named
  gate/episode tests and all nine named parser tests exist, and that the reported 166 tests
  reconcile from the diff alone (154 baseline + 12 new `#[test]` functions).
- The reviewer AGREED with Ruling 1: no pairing field exists in `AlarmGate`, the gate holds one
  answer and one counter and releases on any `Idle` record, and the absence of pairing is not
  reported as a defect.
- **Ruling R16 — five of the eight Minors are closed in a polish wave; three are left.**
  - CLOSED: the gate's two-field invariant made structural rather than conventional (item 1);
    a state-level test driving a count of 3 through `fire_alarm` into `AlarmView.turns` — the
    pass-through was entirely untested, so a regression passing a constant instead of the real
    count at any of the three hops would have been invisible (item 2, the most important of the
    five); a test plus a spec sentence pinning the chosen behaviour for a turn that finished and
    was deferred BEFORE the user acknowledged the alarm — it is counted in the next episode,
    because the user's whole reason for the feature is that they must not have to check the
    console, and dismissing one alarm must not swallow a turn that finished afterwards (item 3);
    the re-watch test to assert the count is reset as well as the answer (item 4); and the
    sidechain guard to fail SAFE on a non-boolean `isSidechain`, while still treating an ABSENT
    field as the session's own turn end, because real turn-end records do not carry the field
    (item 5).
  - LEFT ALONE (wording or redundancy, touching them adds risk without value): the redundant
    `turns.max(1)` guard in `AlarmEpisode::fire`; the doc wording that mixes "since the episode
    started" with "since the last release"; and the name of
    `an_idle_record_from_any_turn_releases_the_held_answer`, which the reviewer notes cannot fail
    for the "any turn" reason it names — the ruled behaviour is pinned STRUCTURALLY, since the
    gate has no pairing field at all.
- Polish brief written to `polish-brief.md`.

### Polish wave landed, branch merged

- Polish wave commit `79786bf fix: make the gate's invariant structural and fail safe on a
  sidechain flag` (5 files, +262/-20). cargo test 175 passed / 0 failed (166 + 9 new),
  cargo build --release with no compiler warnings, node --test 32 passed. Diff reviewed by the
  controller line by line (14 525 bytes) — the implementer's claims all check out:
  - `alarm.rs`: `AlarmGate` now holds ONE value (`held: Option<Held>` where `Held { excerpt,
    turns }`), so the answer and the count are structurally inseparable; `hold` increments and
    replaces the excerpt together; `release` takes the whole `Held` and hands over both or
    neither; `held()` and `turns()` read through it. The old `self.turns.max(1)` is gone,
    correctly — the count is now >= 1 by construction.
  - `session.rs`: a new `fn is_sidechain(value) -> bool` — present-and-not-`Bool(false)` is a
    sidechain, absent is not. Applied to BOTH the completion path and the turn-end path. Six new
    tests cover absent / false / true / non-boolean on both paths.
  - `state.rs`: `the_view_reports_the_number_of_turns_that_finished` drives `fire_alarm` with 3
    and asserts `view.alarm.turns == 3`; `a_deferred_turn_is_counted_in_the_next_episode` pins
    the hold -> acknowledge -> release -> next-episode behaviour.
  - `lib.rs`: `a_re_watch_discards_a_held_answer` now also asserts the count is 1 before and 0
    after the re-watch.
  - the spec gained one paragraph: "Dismissing the alarm clears the episode, not the gate."
- The implementer's concern (a) — the fail-safe guard was applied to the COMPLETION path as well
  as the turn-end path — is ACCEPTED (Ruling R17). The identical fail-open expression stood in
  both places, real transcripts never carry a non-boolean `isSidechain` (all 49 145 assistant
  entries carry a real boolean), and the change only makes a malformed record fail closed
  instead of open, which is the direction the user asked for ("no false alarm"). Concern (b) —
  `null` is treated as a sidechain — is also ACCEPTED: the field is absent from real records, and
  a present-but-unreadable value must not be read as "the session's own turn end".
- **Merged into `master` as `2fc1e80 merge: release the alarm only when the session has no
  subagents running`** (`--no-ff`; the merge was clean — master had two docs commits the branch
  did not, and the branch three the master did not, touching different files). Master is now
  `2fc1e80`; `feature/idle-gate` is `79786bf`.
- The installer is being rebuilt from master (`npm run tauri build -- --verbose`, log at
  `build-installer.log`) — this is also the NSIS "Access is denied" diagnosis, since the verbose
  output names the failing step.
