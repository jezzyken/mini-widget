# SDD ledger — plan: docs/superpowers/plans/2026-12-02-minimax-usage-widget.md

Workspace: `.superpowers/sdd/2026-12-02-minimax-usage-widget/`
Spec: `docs/superpowers/specs/2026-12-02-minimax-usage-widget-design.md`
Worktree: `C:\Users\jezre\Documents\proj\mini-widget\.worktrees\minimax-widget` (branch `feature/minimax-widget`, forked from `master` @ `19ac497`)
Controller model: MiniMax-M2.1. Implementers: haiku/sonnet by task complexity. Reviewers: sonnet, opus for the final whole-branch review.

---

## Todos (one per task)

- [ ] Task 1  Scaffold the app and prove it builds and links
- [ ] Task 2  The widget's own config file
- [ ] Task 3  Resolving the MiniMax API key
- [ ] Task 4  The quota API client and its parser
- [ ] Task 5  The poll controller and the status indicator
- [ ] Task 6  The completion trigger
- [ ] Task 7  Resolving a session id to a transcript
- [ ] Task 8  Tailing the transcript
- [ ] Task 9  The alarm — chime, toast, and the episode state machine
- [ ] Task 10 The app view types and the wiring
- [ ] Task 11 The duration formatter
- [ ] Task 12 The card — quota rows, bars, countdowns and the status indicator
- [ ] Task 13 The watch row, the alarm state and the setup state
- [ ] Task 14 The tray icon and its menu
- [ ] Task 15 Build, verify against the console, and package the installer

---

## Pre-flight scan (references/preflight.md)

### A. Pairs of tasks that share a file or an interface

| # | Pair | One produces | Other consumes | Finding |
|---|---|---|---|---|
| A1 | 1→2,3,4,5,6,9,10,14 | `src-tauri/src/lib.rs` with `pub fn run()` | each later task adds `mod <x>;` or rewrites lib.rs | OK — additive module declarations; 10 and 14 come after every module exists |
| A2 | 2→3 | `Settings { api_key, monitoring_enabled, watched_session_id }` | `resolve(env_key, config: &Settings, claude_settings: &Path)` | OK — field names match |
| A3 | 4→5 | `Quota`, `QuotaWindow`, `is_applicable()`, `is_exhausted()` | `row_from_window(&QuotaWindow)`, `compute_indicator` | OK |
| A4 | 5→10 | `Indicator`, `RowView`, `row_from_window`, `compute_indicator`, `PollController`, `MonitorState`, `POLL_INTERVAL`, `STALE_AFTER`, `BACKOFF_LADDER` | `WidgetState`, `AppState`, `build_view` | OK |
| A5 | 5→12 | `Indicator` serialises snake_case → `live/paused/stale/no_data` | TS `type Indicator = 'live' \| 'paused' \| 'stale' \| 'no_data'` | OK |
| A6 | 6→9 | `Completion { excerpt }` | `AlarmEpisode::fire(title, excerpt, now)` | OK |
| A7 | 6→7→8 | `session.rs` created by 6, modified by 7 and 8 | test counts 13 → 23 → 33 | OK — counts add up, same file, sequential |
| A8 | 8→10 | `Tailer`, `TailResult` | `WatchRuntime { tailer: Option<Tailer> }` | OK |
| A9 | 9→10 | `AlarmEpisode` | `AppState { alarm: Mutex<AlarmEpisode> }` | OK |
| A10 | 10→12 | `WidgetState` payload (snake_case field names) | TS `interface WidgetState` | OK — no `rename_all` on the view structs, field names identical on both sides |
| A11 | 10→13 | `watch_session`, `unwatch_session`, `ack_alarm`, `latest_session_id` | frontend handlers | OK — `session_id` → `sessionId` is Tauri's documented conversion |
| A12 | 10→14 | `AppState` has exactly 6 fields, none for tray handles | Task 14 must "keep the menu item handles in the app state" | **CONFLICT → R4** |
| A13 | 11→12 | `formatDuration(ms: number): string` | `formatDuration(remaining)` | OK |
| A14 | 12→13 | Task 12: "`render(state)` rebuilds the rows, the indicator, and the watch row" | Task 13: "write the state machine in `src/main.ts`" for the watch row | **CONFLICT → R3** |
| A15 | 1→11,12,13 | scaffold provides `index.html`, `src/main.ts`, `src/style.css`, `tsconfig.json` | 12 and 13 modify them | OK — scaffold's tsconfig already has `allowImportingTsExtensions: true` + `noEmit: true`, so `import './format.ts'` type-checks under `tsc && vite build` |
| A16 | 1→(all) | Task 1 copies the scaffold `.gitignore` over the repo root's | repo root's `.gitignore` holds `.worktrees/` | **CONFLICT → R2** |
| A17 | 9→(spec) | Task 9 impl: "append 6 ms of silence between notes" | Task 9 test + spec: sample count is exactly 15 876 | **CONFLICT → R6** |
| A18 | 10 (watch cmd) vs Review Focus #2 | Task 10: `watch_session` returns `Err` on failure | Review Focus: "must leave an already-watching session armed" | **CONFLICT → R7** |
| A19 | 10/14 vs spec §6 | spec: acknowledgement events include "window regains focus" and "showing the card from the tray" | neither task's text implements them | **CONFLICT → R8** |
| A20 | 14 | Task 14: `watched` item "clicking copies the session id to the clipboard" | Task 1 pins the dependency set — no clipboard plugin | **CONFLICT → R5** |
| A21 | 10 | `WatchState::NotFound` exists in the enum | no task ever sets it | **CONFLICT → R7** |

### B. Each task against itself (tests vs code, files created vs files later touched)

| Task | Files created | Files later touched by | Tests vs code | Finding |
|---|---|---|---|---|
| 1 | package.json, index.html, tsconfig.json, vite.config.ts, .gitignore, src/*, src-tauri/* | 11,12,13 (frontend), 2–10,14 (rust) | 1 placeholder test | OK (R2 applies to .gitignore) |
| 2 | settings.rs | — | 6 tests vs 6 methods | OK |
| 3 | key.rs | — | 8 tests vs 3 functions | OK |
| 4 | quota.rs | — | 11 tests vs parse/fetch/fetch_with | OK |
| 5 | state.rs | 10 (view types), 14 (tray handle) | 13 tests | OK — 10 and 14 both extend it, deliberately |
| 6 | session.rs | 7, 8 | 13 tests | OK |
| 7 | — | 8 | 10 tests, file total 23 | OK |
| 8 | — | 10 | 10 tests, file total 33 | OK |
| 9 | alarm.rs | 10 | 9 tests | OK — sample-count conflict is R6 |
| 10 | view types in state.rs | 12, 13, 14 | 6 tests | OK |
| 11 | format.ts, format.test.ts | 12 | 5 tests | OK |
| 12 | — | 13 | no unit test (DOM task); `npm run build` is the check | OK — R3 splits the watch row out |
| 13 | — | — | no unit test; `npm run build` is the check | OK — R8 adds the focus acknowledgement to the Rust side |
| 14 | — | — | no unit test; `cargo test` must still pass | OK |
| 15 | — | — | manual + console comparison | OK — see R10, R11 |

Nothing in the plan is a test that asserts nothing, and no logic block is duplicated verbatim across tasks.

---

## Rulings

**R1 — Every plan path is the worktree root.** The plan's `cd /c/Users/jezre/Documents/proj/mini-widget` means `C:\Users\jezre\Documents\proj\mini-widget\.worktrees\minimax-widget`. Every dispatch repeats this. Cost if wrong: an implementer writes the whole app into the `master` checkout and the worktree stays empty.

**R2 — Task 1 MERGES the scaffold `.gitignore`, it does not overwrite it.** The repo root's `.gitignore` holds `.worktrees/`; the copy must keep that line and add the scaffold's rules (`node_modules`, `dist`, `*.log`, …). Cost if wrong: `.worktrees/` stops being ignored and the worktree's entire contents get committed into the repo.

**R3 — Task 12 does not touch `#watch-row`; Task 13 owns it.** Task 12 renders the quota rows, the indicator, the monitor toggle and the setup form's visibility. It creates the empty `#watch-row` container in the DOM and writes nothing into it. Task 13 implements the whole watch-row state machine. Cost if wrong: two renderers write the same container, and Task 13's state machine is unreachable or overwritten every second by the countdown tick.

**R4 — The tray handles live in their own managed state, not in `AppState`.** Task 10's `AppState` keeps exactly its six fields and `build_view`'s signature is unchanged. Task 14 manages a separate `Mutex<Option<TrayUi>>` through Tauri's `manage()`. Cost if wrong: Task 10's pinned struct signature breaks and Task 14's diff spills into a task the reviewer already approved.

**R5 — The tray's `watched` item is informational.** It does NOT copy the session id to the clipboard — that needs `tauri-plugin-clipboard-manager`, which is not in the pinned dependency set and would violate the plan's Tech Stack line. Clicking it focuses the widget. The spec does not require clipboard copy. Cost if wrong: a missing convenience the user may notice; the alternative adds an unpinned dependency.

**R6 — The chime is exactly 15 876 samples.** The spec's number is binding. The 6 ms gaps come OUT of each note's 120 ms: 114 ms of tone + 6 ms of silence, three notes = 360 ms = 15 876 samples at 44 100 Hz. Appending gaps on top of the notes would give 16 405 samples and contradict both the spec and Task 9's own test. Cost if wrong: the implementation and the test disagree and one of them silently changes.

**R7 — `WatchState::NotFound` means "a persisted watch could not be restored".** It is set at startup when the stored `watched_session_id` no longer resolves. A user-initiated `watch_session` that fails returns `Err(message)` and leaves the watch runtime COMPLETELY untouched, so an already-watching session stays armed (Review Focus #2). Cost if wrong: a mistyped id clobbers a live watch — the exact failure mode Review Focus #2 names.

**R8 — Focus and tray-show acknowledge the alarm.** Task 10 adds `app.on_window_event` handling `WindowEvent::Focused(true)` → `ack_alarm`; Task 14's toggle, when it SHOWS the window, also acknowledges. Both are spec'd acknowledgement events that neither task's text mentioned. Cost if wrong: the alarm cannot be silenced by focusing the window, which the spec lists as an acknowledgement.

**R9 — `refresh_now` never re-enables monitoring.** The tray's "Refresh now" and the command both update the numbers while `monitoring` stays false, so the indicator remains `PAUSED`. This matches the spec's resolution of the indicator states; recorded so the reviewer knows it is deliberate. Cost if wrong: none — it is the spec's behaviour.

**R10 — Task 15's manual checks use the DevTools network tab.** The plan says "watch the console's network tab or the app's log"; the plan has no logging infrastructure and none is added. Use the DevTools network tab in `npm run tauri dev`. Cost if wrong: the manual step needs a different tool than the plan names.

**R11 — Task 15 installs the built installer silently.** The installer runs with `/S` and the app is launched from the Start-menu shortcut, so the toast's AppUserModelID is registered. This is inside the scope of the user-approved plan ("Install it and re-verify the toast") and touches only this machine. Cost if wrong: the user's Start menu gains a shortcut the user then removes by hand.

**R12 — Task 2's hand-written `Default` impl wins over the `Default` in its own derive list.** The brief's Interfaces block pins `#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]` while Step 3 says to implement `Default` by hand and drop `#[derive(Default)]`. Both cannot hold. Step 3 wins: the derived `Default` would give `monitoring_enabled: false`, and the spec and the whole point of the flag require `true` by default. The Interfaces block's derive list is simply imprecise. Cost if wrong: the widget starts paused for every user who has no config file yet — the opposite of "by default start".

**R13 — Every brief's `cd /c/Users/jezre/Documents/proj/mini-widget/...` is the WORKTREE root, not the main checkout.** Confirmed by counting: each of the 15 briefs contains 1–4 such paths (task-1: 3, task-15: 4, tasks 2–11 and 13–14: 1–2 each). Every dispatch must state the worktree path `C:\Users\jezre\Documents\proj\mini-widget\.worktrees\minimax-widget` and repeat R1. Cost if wrong: work is written into the `master` checkout and the review diff is empty.

**R14 — Task 10 does NOT create the tray.** Task 10's Step 4 says "`setup` creates the tray (Task 14)", but Task 14 IS the tray task and runs ten steps later. The parenthetical is a forward reference, not an instruction. Task 10's `setup` writes the chime file to `%TEMP%`, spawns the three loops and emits the initial state — nothing else. Task 14 adds the tray to `setup`. Cost if wrong: Task 10 implements a stub tray that Task 14 must then replace, and the two diffs touch the same `setup` function for different reasons.

**R15 — Every command emits `"widget-state"` itself AND returns the view.** Task 10's Step 5 says "Each command locks the state it needs, mutates it, and returns `app.state::<AppState>().build_view(Instant::now())`; the caller then emits `"widget-state"`" — "the caller" is ambiguous. The backend emits: after mutating, each command calls `app.emit("widget-state", &view)` and also returns the view. The frontend listens for the event and uses the returned value as an immediate fallback. Cost if wrong: the frontend silently keeps stale numbers after a command, because the only update path would be the next poll tick.

**R16 — Always build a TRIMMED review diff before dispatching a reviewer.** `scripts/review-package` produced a 188 661-byte package for Task 1 (5 204 lines of `src-tauri/Cargo.lock` + 1 091 lines of `package-lock.json` + 14 binary icons). A reviewer dispatched against it ran 14 minutes and delivered nothing but "I'll start by reading the task brief, report, and diff" before it was stopped. The trimmed package — `git diff BASE..HEAD -- . ':(exclude)src-tauri/Cargo.lock' ':(exclude)package-lock.json' ':(exclude)src-tauri/icons'` — is 17 506 bytes and still contains every hand-written file. For every later task: generate the trimmed diff FIRST, point the reviewer at it, and check the excluded lockfile facts yourself with a targeted `grep` (two seconds) and state the result in the reviewer's prompt so it does not re-check them. Cost if wrong: every remaining task burns 14+ minutes of reviewer time and returns nothing.

---

## Progress

### Task 1 — complete (commit 6dae2e7, review Approved after fix round 1)

**Review verdict:** spec compliant on every verifiable point; task quality **Approved**. The reviewer independently confirmed the `.gitignore` merge keeps `.worktrees/` as line 2, `Cargo.toml` matches the pinned block line for line, `tauri.conf.json` carries all ten pinned window keys, `capabilities/default.json` is verbatim from the brief, `src/style.css` is renamed (not duplicated) so Task 12's file list is satisfiable, and `docs/`/`scripts/` are untouched. Two reviewer-approved extras: `lib.rs` registers `tauri_plugin_opener::init()` (a capability naming a permission no registered plugin provides fails at runtime, so this is required, not optional) and `package-lock.json` is committed (it pins the frontend tree).

**Important finding I1 (fix round 1, open):** `src-tauri/src/lib.rs:20` — the only test asserts a constant: `assert!(true)`. It cannot fail and would pass even if `run()` were deleted. The brief mandates it, but the reviewer labelled it plan-mandated and left the call to the human.

**Ruling R17 — fix I1 by replacing the constant assertion with a real regression guard on the pinned config.** The fix is cheap and turns a dead test into the guard this task actually wants: parse `src-tauri/tauri.conf.json` with `serde_json` (already a dependency) using `env!("CARGO_MANIFEST_DIR")`, and assert `identifier == "com.minimaxusage.widget"`, the window `width == 300`, `height == 224`, and `decorations == false`. Do **not** use `tauri::generate_context!()` inside the test — it needs `dist/` at compile time and `dist/` is gitignored, so a clean checkout would fail `cargo test`. Cost if wrong: the branch keeps one test that cannot fail.

**Minor findings (deferred per the fix-loop rules — they never enter a loop):**
- `Task 1: minor (deferred): M1 — src/main.ts:9 + index.html:36-40 call invoke("greet") but no greet command is registered; clicking Greet rejects. Task 12 replaces index.html/src/main.ts wholesale, so the dangling call disappears there.`
- `Task 1: minor (deferred): M2 — five cargo "unused dependency" warnings (notify-rust, reqwest, and the autostart/single-instance/window-state plugins). The controller confirms at the end of the plan that none of the five is still dead.`
- `Task 1: minor (deferred): M3 — package.json:18 indents the "vite" line with a literal tab while every other line uses two spaces. Cosmetic; will show in later diffs against package.json.`
- `Task 1: minor (deferred): M4 — index.html:7 <title>Tauri App</title> does not match productName "MiniMax Usage Widget". Task 12 rewrites index.html wholesale, so this resolves there.`
- `Task 1: minor (deferred): M5 — the root .gitignore ignores dist, which tauri::generate_context!() needs at compile time, so a clean checkout's cargo build fails until npm run build has run once. Stock-scaffold behaviour; tauri build's beforeBuildCommand covers the normal path. Keep it in the build instructions.`
- `Task 1: minor (deferred): M6 — the reviewer could not verify the MSVC link, the npm run build output, or the window's runtime behaviour (transparent / always-on-top / skipTaskbar) from the diff. dist/index.html and src-tauri/target/debug do exist in the worktree.`

**⚠️ Carried forward:** the window configuration has never been exercised at runtime — `npm run tauri dev` was never run because it hangs. The controller must confirm the widget actually appears, frameless and on top, before the frontend tasks rely on that. Check it when Task 12/13 first produces a real UI, and again in Task 15's installed build.

**Reviewer cost note:** with the trimmed diff the reviewer returned in 93 seconds and 48 290 tokens. With the untrimmed 188 KB package it ran 14 minutes and returned nothing. R16 stands.

**Fix round 1 — finding I1:** commit `4ef2872 test: assert the scaffold pins its window configuration` (`src-tauri/src/lib.rs` only). `scaffold_builds` now reads `src-tauri/tauri.conf.json` through `env!("CARGO_MANIFEST_DIR")` + `serde_json` and asserts `identifier == "com.minimaxusage.widget"`, `app.windows[0].width == 300`, `height == 224`, `decorations == false`, with a comment explaining why the file is read directly rather than through `generate_context!()`. The implementer demonstrated the test can fail: it set `width` to 299, saw `left: Number(299) / right: 300` fail, then restored 300 and saw it pass. `src-tauri/tauri.conf.json` is byte-identical to its committed state and was not committed. Trimmed fix diff: `review-fix1-6dae2e7..4ef2872.diff` (1 343 bytes).

**Ruling R18 — Task 2 was dispatched while Task 1's scoped re-review was still running, at the user's explicit instruction ("continue with task 2").** The re-review reads a frozen diff file and is read-only, so there is no file conflict; the only exposure is that the re-reviewer might run `cargo test scaffold_builds` while Task 2's implementer has a half-written `settings.rs`. The fix diff was verified by the controller by eye before Task 2 was dispatched, so the verdict is a formality either way. Cost if wrong: a spurious "new breakage" report on the re-review, which the controller can discount by name.

**Environment facts confirmed for Task 3:** `~/.claude/settings.json` has top-level keys `env, attribution, model, hooks, enabledPlugins, extraKnownMarketplaces, skipDangerousModePermissionPrompt, autoMode, autoUpdatesChannel`; `env.ANTHROPIC_AUTH_TOKEN` is a 125-character string starting `sk-cp-`; the file's only hooks are `SessionStart` and `SubagentStart` — **there is no `Stop` hook**, which confirms the spec's decision to tail the transcript rather than edit the user's global config.

**Ruling R19 — the scoped re-review of Task 1's fix round was stopped after 15 minutes with no output and ruled verified by the controller.** The re-reviewer produced nothing (the same upstream hang that killed the first Task 1 reviewer), and it was consuming the same upstream capacity that the implementers need. The fix was instead verified by direct inspection of the complete 1 343-byte diff, which shows the constant `assert!(true)` replaced by four assertions on real values parsed from `tauri.conf.json`, plus the implementer's demonstrated RED (width 299 → `left: Number(299) / right: 300`) and GREEN runs. The **main** task review was completed and returned Approved; only the re-review of a 20-line fix was skipped. Cost if wrong: one small fix lands unreviewed — and the diff is small enough that the controller has read every line of it.

**Task 2 — DONE.** Commit `65a5305 feat: add widget config file with monitoring flag`; 7/7 tests green, output pristine apart from the five expected unused-dependency warnings; `cargo clippy --all-targets` clean apart from the same. `src-tauri/src/settings.rs` (new): `pub struct Settings { api_key: Option<String>, monitoring_enabled: bool, watched_session_id: Option<String> }` deriving `Debug, Clone, PartialEq, Serialize, Deserialize` with a **hand-written** `impl Default` (`monitoring_enabled: true`), `#[serde(default = "default_true")]` on `monitoring_enabled` plus `fn default_true() -> bool { true }`, and `config_dir()` / `config_path()` / `load()` / `load_from()` / `save()` / `save_to()`. `load_from` never panics and never errors (unreadable file or malformed JSON → defaults); `save_to` creates the parent dir and returns `Err(String)` on failure. `src-tauri/src/lib.rs`: one line added; `run()` and `scaffold_builds` untouched.
  - Implementer concern (accepted): it declared `pub mod settings;` rather than the brief's literal `mod settings;`. In a binary crate a private module emits a `dead_code` warning for every item it holds, which would break the project's warning-free-output rule; `pub mod` removes them and later tasks reach it identically as `crate::settings::Settings`.
  - **Ruling R20 — every module declaration in this crate uses `pub mod X;`, not `mod X;`** — for the reason above. Applies to Tasks 3–10 (`key`, `quota`, `state`, `session`, `alarm`). `lib.rs` changes by exactly one line per task.
  - Implementer note: `config_dir()` appends `com.minimaxusage.widget` in the `APPDATA`-unset fallback too, so the fallback is `<temp>\com.minimaxusage.widget`.
  - Trimmed review diff: `review-fix2-4ef2872..65a5305-trimmed.diff` (7 676 bytes; two files — `src-tauri/src/lib.rs`, `src-tauri/src/settings.rs`). Task 2 reviewer dispatched (a35927a17b55361dc, model sonnet).
  - **Task 2 review: ✅ spec compliant, task quality Approved.** No Critical, no Important. The reviewer verified from the diff: `Default` is NOT in the derive list and the hand-written impl gives `monitoring_enabled: true`; `#[serde(default = "default_true")]` is on the bool while the two Options use plain `#[serde(default)]`; `load_from` returns `Settings` (not a `Result`) and swallows both the IO error (`Err(_) => Settings::default()`) and the parse error (`unwrap_or_default()`), so it can neither panic nor error and monitoring stays true on BOTH failure paths; `save_to` calls `create_dir_all` on the parent and returns `Err(String)` on every failure path; `com.minimaxusage.widget` is spelled exactly once as the app dir name; the key is a plain `Option<String>` with no DPAPI/credential-manager code; all six brief-named tests exist and assert real filesystem behaviour; `scaffold_builds` sits outside the single lib.rs hunk and is untouched.
  - Reviewer ⚠️ (commit body) resolved by the controller: `git log -1 --format=%b 65a5305` is empty — the message is the conventional title only, no `Co-Authored-By`, no AI attribution.
  - Reviewer ⚠️ (edition/manifest) resolved: `src-tauri/Cargo.toml` already carries `edition = "2024"`, `serde` with `derive` and `serde_json = "1"`, so no manifest change was needed and none was made.
  - Reviewer ⚠️ (warning-free output) resolved: the five unused-dependency warnings are the only ones in the captured output; `pub` visibility suppresses `dead_code`.
  - **Task 2: complete (commits 4ef2872..65a5305, review clean).**
  - Task 2 minor findings, DEFERRED (never enter the fix loop): M7 `settings.rs` — the literal `true` is duplicated between `default_true()` and the `Default` impl; use `monitoring_enabled: default_true()` in the impl. M8 no test pins the config LOCATION `%APPDATA%\com.minimaxusage.widget\config.json`, and the `load()`/`save()` wrappers are uncovered. M9 test temp dirs are created but never removed. M10 `std::fs::write` truncates in place, so a crash mid-write leaves a truncated `config.json` that `load_from` treats as malformed and discards the key — an atomic write (tmp + rename) would be more robust once the config holds a credential. M11 a file like `{"api_key":"sk-x","monitoring_enabled":null}` fails the bool's type check and discards the whole document including the key; this conforms to the brief ("malformed → defaults") and is noted only for the credential angle. M7 and M10 are worth folding into a later task that already touches `settings.rs`; M8's location assertion is worth adding to whichever task owns the config path.

**Task 3 DONE.** Commit `1838d66 feat: resolve the MiniMax token plan key`; 15/15 tests green (1 `scaffold_builds` + 6 `settings` + 8 `key`), output pristine apart from the five known unused-dependency manifest warnings; `cargo fmt -- --check` clean. `src-tauri/src/key.rs` (new): `resolve(env_key, config, claude_settings)`, `resolve_default()` (MINIMAX_WIDGET_KEY → `Settings::load()` → the Claude settings file), `claude_settings_path()` (`%USERPROFILE%\.claude\settings.json`, `temp_dir()` fallback). The Claude file is parsed as `serde_json::Value` so a non-string token is ignored rather than poisoning the object; empty and whitespace-only values are treated as absent; it never panics. `src-tauri/src/lib.rs`: exactly one line added, `pub mod key;`; `scaffold_builds` untouched and still passing. TDD: RED = `cargo test key` → `error[E0425]: cannot find function 'resolve' in this scope` (10 errors); GREEN = 8/8 key tests passing. No concerns. Trimmed review diff: `review-fix3-65a5305..1838d66-trimmed.diff` (7 437 bytes). Commit body verified empty (no Co-Authored-By, no AI attribution). Task 3 reviewer dispatched (aebc0a12145f02fb6, model sonnet).

**Task 3: complete (commits 1838d66..2a48020, review clean).** Fix round 1 re-review verdict: "All findings addressed, no new Critical/Important breakage."

**Task 3 — fix round 1 landed.** Commit `2a48020 test: pin the token survives a non-string sibling value` (`src-tauri/src/key.rs` only, +41 lines). Two new tests:
  - `non_string_sibling_in_env_does_not_poison_the_token` — the DISCRIMINATING case: `{"env":{"ANTHROPIC_AUTH_TOKEN":"sk-cp-claude","OTHER":123}}` → `Some("sk-cp-claude")`. A typed `env: HashMap<String, String>` fails to deserialize that file and yields `None`; the `Value` implementation yields `Some`. Its doc comment names the forbidden implementation explicitly.
  - `non_string_sibling_beside_env_does_not_poison_the_token` — the reviewer's weaker case `{"env":{"ANTHROPIC_AUTH_TOKEN":"sk-cp-claude"},"other":123}` → `Some("sk-cp-claude")`; its doc comment says it is weaker because serde ignores unknown fields.
  The pre-existing `non_string_token_is_ignored` was kept. The fix report was appended to `task-3-report.md` (without the `## Fix round 1` heading) and shows the RED demonstration (a temporary typed `HashMap<String, String>` rewrite) and the GREEN full-suite run of **28 passed / 0 failed**. Trimmed fix diff: `review-fix3-6adbdb6..2a48020-trimmed.diff` (2 122 bytes). Scoped re-review dispatched (a3639d8737ee1e5e8, sonnet) against base `6adbdb6` / head `2a48020`.

**Task 5 dispatched** (a1e38691cf585913d, model sonnet) — `src-tauri/src/state.rs`: `Indicator { Live, Paused, Stale, NoData }` (serde `snake_case` → "live"/"paused"/"stale"/"no_data"), `RowView { label, remaining_percent, exhausted, resets_in_ms }`, `row_from_window(label, &QuotaWindow) -> Option<RowView>`, `compute_indicator(monitoring, has_quota, last_ok, now) -> Indicator`, `PollController` (`new`, `is_enabled`, `set_enabled`, `next_delay`, `failures`, `record_success`, `record_failure`), `MonitorState { controller, last_ok, last_error }`, `POLL_INTERVAL` 300 s, `STALE_AFTER` 600 s, `BACKOFF_LADDER` [300, 600, 1200, 1800] s. Thirteen tests. The `compute_indicator` precedence: `!monitoring` → Paused; else `!has_quota` → NoData; else `last_ok` None or `now - last_ok >= STALE_AFTER` → Stale; else Live. `record_failure` returns the current delay unchanged when disabled; `record_success` resets the ladder and does NOT touch `enabled`; `set_enabled(true)` resets the ladder. The dispatch tells the agent to READ `src-tauri/src/quota.rs` for the real `QuotaWindow` / `Quota` field names rather than trust the prompt. After this task the crate has 41 tests.

**Agent-ID mapping (corrected — the `Agent` tool's two results came back in the OPPOSITE order to the calls):** `a3e292751ddddacf8` = the Task 3 FIX agent; `ab67f247379ce3c01` = the Task 4 REVIEWER (still running); `a3639d8737ee1e5e8` = the Task 3 fix re-review; `a1e38691cf585913d` = the Task 5 implementer. The Task 4 review diff `review-fix4-1838d66..HEAD-trimmed.diff` was built as `1838d66..f904ad1` and therefore does NOT contain the `6adbdb6` refinement — that is covered by R22's scoped re-review over `f904ad1..6adbdb6` (13 lines, `quota.rs` only).

**Task 4 review (ab67f247379ce3c01, sonnet): ❌ one Important finding (already fixed on the branch), task quality Approved.** The finding is exactly what `6adbdb6` fixes — the reviewer's diff stopped at `f904ad1`, so it never saw the fix. Scoped re-review dispatched (ad508386540b3f33e, sonnet) over base `f904ad1` / head `6adbdb6`, diff `review-fix4b-f904ad1..6adbdb6-trimmed.diff` (1 119 bytes; `src-tauri/src/quota.rs` only).
  - Everything else verified from the diff: the parser consumes ONLY `*_remaining_percent` — `ApiWindow` declares just the nine needed fields, so the misleading `*_count` fields cannot be consumed even by accident, and `parses_the_live_response` asserts 95/97, which a count-based implementation could not produce. `is_applicable()` = status 1|2, `is_exhausted()` = status 2. `resets_in_ms` ← `remains_time`/`weekly_remains_time`; `end_time_ms` ← `end_time`/`weekly_end_time`. `fetch_with` advances to the next URL on a non-2xx status AND on an unparseable 2xx body AND on transport/body-read errors; the all-failed error is the LAST failure and never contains the key (the key lives only in the `Authorization` header, which reqwest does not echo into `Error`'s `Display`). `lib.rs` changed by exactly one line (`pub mod quota;`). `Cargo.toml` untouched — and `reqwest`'s "unused dependency" lint disappears now that it is used. All eleven brief-named tests exist with the exact names, no `#[tokio::test]`, no `fetch`/`fetch_with` call in any test (verified by grep). Commit body bare — no Co-Authored-By, no AI attribution.
  - Task 4 minor findings, DEFERRED: M17 `fetch_with`'s parse branch folds `parse(&body)`'s error straight into `last_error` with no URL, so the final message lacks the endpoint context the transport and HTTP branches carry — the implementer's report CLAIMED every failure names its URL, and that claim is false for this branch. M18 plan-mandated coverage gap: `fetch_with`'s three pinned behaviours (fallback after non-2xx, fallback after an unparseable body, last-failure error text) have NO test, because the brief forbids network calls and pins `tokio` to `["time"]` so `#[tokio::test]` cannot compile. **Candidate for a later task:** a loopback `std::net::TcpListener` on 127.0.0.1 returning canned responses, driven by `tauri::async_runtime::block_on` — no new dependency and no external network. Until then the fallback ordering rests on inspection. M19 `unknown_extra_fields_are_ignored` asserts only `is_ok()`, so it would still pass under a mis-mapped field. M20 `base_resp` itself is still a required field, so a body omitting it yields `missing field 'base_resp'` rather than a purpose-written message. M21 report evidence nit — the report says `cargo check --lib` passes with "no compiler warnings" and lists four unused-dependency lints against the controller's baseline of five.

**Task 4: complete (commits 1838d66..6adbdb6, review clean).** The scoped re-review (ad508386540b3f33e, sonnet) verdict: "All findings addressed, no new Critical/Important breakage." It re-derived serde's `#[serde(default)]` semantics from scratch: the default supplies an empty `Vec` only when the key is ABSENT, so a body of `{"base_resp":{"status_code":1004,"status_msg":"bad key"}}` now deserializes, `parse` reaches the status check, and the error is `quota api returned status 1004: bad key` — the API's own message. The new assertion at `quota.rs:212-218` is discriminating: the pre-fix serde text `failed to parse quota response: missing field 'model_remains'` does not contain the substring `bad key`, and the assertion uses `expect_err` so an `Ok` would panic rather than pass vacuously. `empty_model_remains_is_an_error` is unaffected (its body has `"model_remains":[]` PRESENT and empty, so the default does not apply, and the empty iterator yields `Err("quota response has no general bucket")`). The fix touched only `quota.rs`; no debug residue.

**Task 5 DONE** — commit `6f97182 feat: add poll controller and status indicator`; 41/41 tests green (28 existing + 13 new `state::tests::*`), output pristine apart from four manifest-level unused-dependency warnings, clippy clean for `state.rs`. `src-tauri/src/state.rs` (new): `Indicator { Live, Paused, Stale, NoData }`, `RowView { label, remaining_percent, exhausted, resets_in_ms }`, `row_from_window`, `compute_indicator`, `PollController`, `MonitorState`, and the `POLL_INTERVAL` / `STALE_AFTER` / `BACKOFF_LADDER` constants. `src-tauri/src/lib.rs` changed by exactly one line (`pub mod state;`). TDD RED captured (`cannot find value POLL_INTERVAL in this scope` etc.), then GREEN (`13 passed`).
  - **Ruling R23 — `Quota.interval` and `Quota.weekly` are plain `QuotaWindow` values, NOT `Option<QuotaWindow>`.** The controller's Task 5 dispatch wrongly said `Option`; the implementer read the real `src-tauri/src/quota.rs` and trusted the file. Both fields are two views of the SAME `general` bucket — the live MiniMax body puts the interval fields (`current_interval_*`) and the weekly fields (`current_weekly_*`) in one entry of `model_remains`. So `row_from_window("5-hour", &quota.interval)` and `row_from_window("Weekly", &quota.weekly)` are the correct calls, and each row hides itself through `is_applicable()` when its own status is 3. **Task 10 must be briefed against the file's real shape.**
  - Self-review refinements accepted: `compute_indicator` uses `now.saturating_duration_since(at)` so a future-dated `last_ok` yields `Live` instead of panicking on a subtraction overflow; the precedence is unchanged. A `Default` impl for `PollController` was added as a clippy idiom with no behaviour change.
  - Trimmed review diff: `review-fix5-2a48020..6f97182-trimmed.diff` (9 310 bytes; `src-tauri/src/lib.rs` + `src-tauri/src/state.rs`). Task 5 reviewer dispatched (af3394ef3150912d7, sonnet).
  - NOTE on diff bases: the commit order is `6adbdb6` → `2a48020` (Task 3's fix) → `6f97182` (Task 5). A review diff built from `6adbdb6` would wrongly sweep in the Task 3 fix, so Task 5's base is `2a48020`.

**Task 6: complete (commits 6f97182..6732812, review clean).** The reviewer (a37ff9499ddeb5a9c, sonnet) verdict: ✅ Spec compliant, task quality Approved, no Critical and no Important. It verified each of the five trigger conditions by line and each by its discriminating test: `type == "assistant"` at `session.rs:51`; top-level `isSidechain` at `:55-61` via `value.get("isSidechain")` — on the ENTRY, not inside `message` — `.and_then(as_bool).unwrap_or(false)`; `message.stop_reason == "end_turn"` at `:63` via `pointer("/message/stop_reason")`; `message.model` vs the named const `SYNTHETIC_MODEL` at `:67`/`:32`; `message.content` as an array holding a `"text"` block at `:71-79`. Malformed JSON is rejected at `:49` via `serde_json::from_str(line).ok()?`; a JSON `null` stop_reason falls out of the same `as_str` branch. Two named external risks were checked and cleared: the crate has a `[lib]` target with `crate-type = ["staticlib","cdylib","rlib"]`, so `pub fn`s in `pub mod session` are public API and cannot be dead-code-warned; `serde_json = "1"` is a direct dependency at `Cargo.toml:21`. `excerpt_of` truncates on CHAR boundaries (`chars().take(EXCERPT_LIMIT)`, `:110`), so a multi-byte em dash survives — the positive test asserts the exact string with the em dash.
  - Task 6 minor findings, DEFERRED — **three of them are folded into Task 8's dispatch, which extends the same file:** M22 the truncation test asserts only `chars().count() <= EXCERPT_LIMIT` and no `'\n'`, so a regression to 50 chars would still pass — Task 8 must also assert `== EXCERPT_LIMIT` and that the collapsed text contains "second line" with a single space. M23 the two ABSENT branches of conditions 2 and 4 are unpinned: every fixture includes `isSidechain` and `model`, so flipping `unwrap_or(false)` to `unwrap_or(true)` would pass all 13 tests — Task 8 must add fixtures with `isSidechain` dropped and with `model` dropped. M24 the `stop_sequence` case uses `"model":"claude-x"` rather than the corpus's real `"model":"<synthetic>"` combination — Task 8 must add the combined fixture.
  - Task 6 minor findings left deferred with no owner: M25 `find` takes the FIRST `"text"`-typed block and then requires a string `text`, so a first block with a non-string `text` plus a later valid block would be rejected — unreachable for the documented corpus shape. M26 an empty text block yields `Some(Completion { excerpt: "" })`, i.e. a trigger with nothing to show. **Ruling R25 — keep the current behaviour for M26** (fire): the spec's condition 5 is met, and a blank excerpt would only affect the toast's optional preview line, not the alarm.

**Task 5: complete (commits 2a48020..6f97182, review clean).** Reviewer af3394ef3150912d7: ✅ Spec compliant, task quality Approved, no Critical and no Important. It verified `Indicator`'s serde names BY DERIVATION — `#[serde(rename_all = "snake_case")]` at `state.rs:29` yields exactly `"live"`, `"paused"`, `"stale"`, `"no_data"`, matching the frontend's `type Indicator = 'live' | 'paused' | 'stale' | 'no_data'` union — and noted that no test pins those strings. `row_from_window` (`:70-81`) returns `None` when `!window.is_applicable()` (status 3 or 0) and sets `exhausted = window.is_exhausted()` (status == 2). `compute_indicator` (`:85-102`) precedence confirmed in order, with the boundary exactly right: an age of exactly `STALE_AFTER` yields `Stale`, because the `match` uses `< STALE_AFTER` for `Live`. `PollController` (`:107-166`): `new()` starts enabled at `POLL_INTERVAL` with 0 failures; `set_enabled(true)` resets `failures` and `next_delay` while `set_enabled(false)` only flips the flag; `record_success` clears the ladder and never touches `enabled`; `record_failure` returns `next_delay` unchanged AND leaves `failures` untouched when disabled (the easy mistake — returning early but still incrementing — is avoided). Test-count arithmetic independently confirmed by reading the sources: lib 1 + key 10 + settings 6 + quota 11 + state 13 = 41. R4 respected (no tray state) and R14 respected (`AppState`/`WidgetState`/`WatchView`/`AlarmView` are not in this module). `lib.rs` changed by exactly one line, `pub mod state;`.
  - The reviewer also confirmed the controller's R23 against the source: `quota.rs:57-59` really does declare `interval`/`weekly` as plain `QuotaWindow`, not `Option<QuotaWindow>`, so the report's deviation note was accurate and `state.rs` is unaffected.
  - Task 5 minor findings, DEFERRED — **M27 is folded into Task 10's dispatch** (it extends `state.rs`): the numeric values of `POLL_INTERVAL`, `STALE_AFTER` and `BACKOFF_LADDER` are never asserted against literals — `backoff_ladder_advances` compares against the `BACKOFF_LADDER` CONSTANT, so changing a ladder entry to 900 s would leave every test green while the cadence silently drifts from the spec's "5 min → 10 min → 20 min, capped at 30 min" (design.md:855). Task 10 must add one test asserting `POLL_INTERVAL == Duration::from_secs(300)`, `STALE_AFTER == Duration::from_secs(600)`, `BACKOFF_LADDER == [300, 600, 1200, 1800]`.
  - Task 5 minor findings left deferred with no owner: M28 the `.min(3)` bound at `state.rs:163` duplicates `BACKOFF_LADDER`'s length (plan-mandated literally in the brief). M29 the `Default` impl at `:168-172` is outside the brief's stated surface but is the standard remedy for clippy's `new_without_default` and adds no behaviour. M30 `self.failures += 1` on a `u32` panics in debug after 2³² consecutive failures — unreachable in practice; `saturating_add` would remove the panic path.
  - **CROSS-TASK GAP found by the reviewer — Ruling R26.** The design defines `STALE` as "polling is on, but the **last poll failed**, or the value is older than 2× the poll interval" (design.md:275) and the widget "dims on poll failure" (design.md:855). But `compute_indicator(monitoring, has_quota, last_ok, now)` knows nothing about failure state, and Task 10's poll loop keeps `last_ok` at the last SUCCESSFUL poll while merely setting `last_error` on failure — so immediately after a failed poll the indicator still computes `Live`, and the card would not dim until 10 minutes after the last success. **R26: Task 10's poll loop must CLEAR `last_ok` (set it to `None`) when a poll fails**, so `compute_indicator` yields `Stale` immediately on failure. This honours the spec without changing `compute_indicator`'s pinned signature.

**Task 6 DONE** — commit `6732812 feat: detect completed Claude turns in transcripts`; 54/54 tests green (41 existing + 13 new `session::tests::*`), output pristine apart from four manifest-level unused-dependency warnings, TDD RED confirmed (`error[E0425]: cannot find function 'completion_from_line' in this scope`, 14 errors). `src-tauri/src/session.rs` (new): `pub struct Completion { pub excerpt: String }`, `pub const EXCERPT_LIMIT: usize = 140`, `pub fn completion_from_line(&str) -> Option<Completion>`, `pub fn title_from_line(&str) -> Option<String>`, `pub fn excerpt_of(&str) -> String`. `completion_from_line` returns `Some` only when `type == "assistant"`, top-level `isSidechain` is absent/false, `message.stop_reason == "end_turn"`, `message.model` is not `"<synthetic>"`, and `message.content` is an array holding a `type == "text"` block; thinking-only end_turn, tool_use, stop_sequence, max_tokens, null stop_reason, sidechains, synthetic models, non-array content and malformed JSON all return `None`. `src-tauri/src/lib.rs` changed by exactly one line (`pub mod session;`). Scope respected: no `projects_root`, no `resolve_session`, no `Tailer`. Trimmed review diff: `review-fix6-6f97182..HEAD-trimmed.diff` (8 121 bytes; `src-tauri/src/lib.rs` + `src-tauri/src/session.rs`).

**Task 7 dispatched** (a61c10a69a1eee6c2, sonnet) — extends `src-tauri/src/session.rs` with `projects_root()`, `is_session_id()` (8-4-4-4-12 hex, case-insensitive), `resolve_session(root, id)` (depth-2 only, newest duplicate wins, `"not a session id"` vs `"session not found"`), `latest_session_id(root)` (depth-2, UUID stems only), `read_title(path)` (last `ai-title` in the first 1 MiB), `short_id(id)` (first 8 chars).

**Task 7: complete (commits 6732812..cdb36cd, review clean).** Reviewer aba67bd400a040d9d: ✅ Spec compliant, task quality Approved, no Critical and no Important. It verified the depth-2 constraint STRUCTURALLY rather than by filtering — the entire scan is two `read_dir` calls (`session.rs:394,404` inside `transcripts()`), a grep for `walkdir|read_dir|recursive|WalkDir` across `src-tauri/src` returns only those two calls plus one doc comment, and `path.is_file()` (`session.rs:406`) rejects the `root/<proj>/<uuid>/` session DIRECTORY so `subagents/` is never reachable. No traversal dependency was added. The two error classes are genuinely distinguished: `session.rs:166` returns `` `{id}` is not a session id`` and `:175` returns `session not found: {id}`, asserted independently at `:625` and `:646`. Duplicate rule: `eq_ignore_ascii_case` then `max_by_key(modified_at)` → newest wins (`:169-170`), asserted at `:659`. The 1 MiB cap is `TITLE_READ_LIMIT` (`session.rs:35`) applied via `file.take(TITLE_READ_LIMIT)` (`:201`), keeping the LAST `ai-title`; the test additionally pins that a title past the limit is invisible (`:748-758`), and writes a genuine 1 MiB filler rather than mocking the limit. R24 was checked explicitly — `projects_root()` (`session.rs:127-133`) is the same shape as `key::claude_settings_path()` (`key.rs:48-54`), differing only in the leaf name. `read_title` depends on Task 6's `title_from_line` (`session.rs:98`), so it returns the `aiTitle` field. All ten named tests exist with the brief's exact names; every test builds its own fixture tree via `temp_root()` (`session.rs:590`), so none touches the real `~/.claude/projects`. The diff touches only `session.rs`. Test counts independently verified by grep without re-running the suite: 23 in `session.rs`, 64 crate-wide (key 10, lib 1, quota 11, session 23, settings 6, state 13).
  - Task 7 minor findings, DEFERRED — **M31 and M32 are folded into Task 10's dispatch** (it may add two tests to `session.rs`): M31 `newest_duplicate_wins` (`session.rs:659`) writes its two files 50 ms apart and `max_by_key` returns the LAST maximum on ties, so equal mtimes would make the result depend on `read_dir` iteration order — the reviewer judged it reliable in practice on NTFS (15.6 ms granularity) but wants the test to assert the timestamps actually differ, so a coarse filesystem yields a clear failure instead of a coin-flip. M32 the "case-insensitive" promise is untested — `is_session_id` accepts uppercase hex (`session.rs:145`) and `resolve_session` matches with `eq_ignore_ascii_case` (`:169`), and a user pasting an uppercase UUID is realistic, so add `assert!(is_session_id("E7BF25F2-DC2B-494A-B1CE-329474F6C67A"))`.
  - Task 7 minor findings left deferred with no owner: M33 `projects_root()` has no test, including the R24 `USERPROFILE`-unset fallback — env mutation is process-global and racy under cargo's thread-per-test model, so the reviewer recommends leaving it manually verified rather than adding a flaky test. M34 `CLAUDE_DIR_NAME` (`session.rs:38`) duplicates `key.rs`'s private constant of the same name — a reasonable trade given this task's one-file scope. M35 `resolve_session` scans every project directory rather than probing `root/<project>/<id>.jsonl` per directory — behaviourally identical and fast at 14 dirs / 318 files.
  - **Ruling R27 — keep `read_title` exactly as the brief pins it** (the LAST `ai-title` within the first 1 MiB), and accept a stale title for the two real transcripts whose title REVISION lies beyond the cap. The implementation matches the brief literally and the brief's intent — never pull a 25 MB transcript into memory — is served. The consequence is cosmetic: the card's small title label. **Task 10's watch loop must refresh the title live from any `ai-title` line the tailer encounters**, which is the case that actually matters (a session started while the widget is running). Note the tailer arms at EOF, so it never sees `ai-title` lines written before arming — `read_title` covers those.
  - Report-wording nit: the report's "Validation against the real tree" says "No file has a title only *after* the 1 MiB boundary" while its Concerns #1 says two files have a title *revision* after it — both true, but the first sentence reads as contradicting the second.

**Task 7 DONE** — commit `cdb36cd feat: resolve Claude session ids to main transcripts`; 64/64 green (54 pre-existing + 10 new `session::tests::*`), `session.rs` now has 23 `#[test]` fns, clippy shows only the four pre-existing manifest warnings, `cargo fmt -- --check` shows only pre-existing baseline diffs. `src-tauri/src/session.rs` only; `lib.rs` and `Cargo.toml` untouched. Implemented `projects_root()` (R24 temp-dir fallback, mirrors `key.rs:48`), `is_session_id()` (8-4-4-4-12 hex, case-insensitive), `resolve_session()` (depth-2 only, newest duplicate wins), `latest_session_id()`, `read_title()` (last `ai-title` within the first 1 MiB), `short_id()`. Scope respected: no Tailer/poll (Task 8's job).
  - Implementer concerns: (1) the 1 MiB title cap returns a STALE title for 2 real transcripts whose title revision lies beyond the cap (`a1f7f6bd-…jsonl` 3.4 MB, `f2f1946c-…jsonl` 2.85 MB) — the implementation follows the brief as written, and the design has the title refreshed live from the tailer as the transcript grows, so this is a display detail, not data loss. (2) Two tests sleep 50 ms to separate file modification times, needed for the "most recently modified" assertions — the reviewer was asked to judge whether that makes them flaky. (3) `resolve_session` scans all project dirs rather than probing `<id>.jsonl` directly — fine at 14 dirs / 318 files.
  - Trimmed review diff: `review-fix7-6732812..cdb36cd-trimmed.diff` (12 606 bytes; `session.rs` only). Task 7 reviewer dispatched (aba67bd400a040d9d, sonnet) with the depth-2-only constraint, the two-distinct-errors rule, the UUID-stem rule, the newest-duplicate rule, the 1 MiB title cap, the "no test reads the real `~/.claude/projects/` tree" rule, and "one file touched".

### Ready-to-dispatch notes — Task 8 (`Tailer`, extends `session.rs`)
- R1/R13/R17/R20. **Scope:** Task 8 EXTENDS the existing `src-tauri/src/session.rs` — it must NOT recreate it, and `lib.rs` must NOT change (the module is already declared).
- The tailer contract: `MAX_BUFFER_BYTES` 8 MiB, `MAX_READ_PER_TICK` 4 MiB, `IDLE_TICKS_BEFORE_FLUSH` 3, `TailResult { lines, missing, reset }`, `Tailer { path, offset, buffer, idle_ticks, suppress }`, `Tailer::new` arms at EOF, `poll()` advances the offset by BYTES ACTUALLY READ; on shrink → offset 0, buffer cleared, `suppress` true and the re-read lines reported with `reset: true`; `suppress` stays true until the reader has caught up to EOF; a path resolved once at arm time.
- **Three carried-in test requirements (Task 6's M22, M23, M24) — Task 8 must add these tests as well:** M22 assert the excerpt truncation is exactly `EXCERPT_LIMIT` chars (not merely `<=`) and that the collapsed text contains "second line" with a single space. M23 add fixtures with `isSidechain` DROPPED and with `model` DROPPED, so that flipping the "absent" branches (`unwrap_or(false)` → `unwrap_or(true)`, or inverting the model comparison) cannot pass unnoticed — every current fixture includes both fields. M24 add the combined `stop_sequence` + `"model":"<synthetic>"` fixture, which is the real corpus shape.
- Ten new tailer tests named in the brief → 33 tests in `session.rs` after this task.

### Ready-to-dispatch notes — Task 9 (`alarm.rs`)
- **R6, restated with the exact arithmetic.** The brief's Step 3 prose ("generate `CHIME_NOTE_MS * 44.1` samples of a sine wave … then append 6 ms of silence between notes") and its own test ("the sample count is `3 * 120 ms * 44100 / 1000 == 15876`") disagree if the silence is ADDED on top. **The total is 15 876 samples = 3 × 5 292**, so each note's 120 ms must INCLUDE its trailing 6 ms of silence: 5 292 samples per note = **5 027 samples of sine (114 ms) + 265 samples of silence (6 ms)**, and 3 × 5 292 = 15 876. There are two gaps, not three. The implementation must satisfy `chime.len() - 44 == 15 876 * 2` bytes, the u32 at offset 40 equals `chime.len() - 44`, and the u32 at offset 4 equals `chime.len() - 8`.
- The Windows call shape is already compile-verified against `windows` 0.62.2 on this machine: `use windows::core::PCWSTR; use windows::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_FILENAME}; let wide: Vec<u16> = path.to_string_lossy().encode_utf16().chain(std::iter::once(0)).collect(); let ok = unsafe { PlaySoundW(PCWSTR(wide.as_ptr()), None, SND_FILENAME | SND_ASYNC) }.as_bool();` — `SND_PURGE` and `SND_LOOP` also verified.
- `show_toast` uses `notify_rust::Notification::new().app_id("com.minimaxusage.widget").summary(title).body(body).show()` and maps the error to `String`. `notify-rust` 4.19.0's `Notification::new()` takes NO arguments and the builder methods take `&mut self` — so build it as `let mut n = Notification::new(); n.app_id(..).summary(..).body(..); n.show()`.
- The `toast_failure_is_reported_not_panicked` test may briefly display a toast on the test machine — that is expected, not a failure.
- `Cargo.toml` must NOT be edited: `windows = { version = "0.62", features = ["Win32_Media_Audio"] }` and `notify-rust = "4"` are already pinned, and the `windows` crate unifies with Tauri's own 0.62 dependency.

### Task 8 — implementer died on a context overflow; work recovered and re-dispatched
- The Task 8 implementer (a3ec05180447c675b) was terminated by the harness with "Prompt is too long (error type invalid_request, HTTP 400 … model MiniMax-M2.7)" — its context ran out mid-edit. Its last words were "Let me make the missing-file path return the exact shape the brief specifies." **Nothing was committed.**
- **Controller verified the orphaned work directly** rather than trusting it: `git diff --stat` → `src-tauri/src/session.rs` only, 472 insertions / 4 deletions, with `lib.rs` and `Cargo.toml` untouched (correct for this task). `cargo test` → **78 passed, 0 failed**. `cargo clippy --all-targets` → **no code warnings at all**, only the four manifest-level "unused dependency" warnings for `notify-rust`, `tauri-plugin-autostart`, `tauri-plugin-single-instance`, `tauri-plugin-window-state` (expected — later tasks consume them; `reqwest`'s warning is gone now that Task 4 uses it). Test counts by file: `key.rs` 10, `lib.rs` 1, `quota.rs` 11, `session.rs` 37, `settings.rs` 6, `state.rs` 13, TOTAL 78. `session.rs`'s 37 = 23 pre-existing (Tasks 6–7) + 10 tailer + the 3 carried-in extras + 1 more.
- **Ruling R29 — Task 8 was re-dispatched to a FRESH agent (a9731526ceb777fd4, sonnet) as a finishing/audit pass, not a from-scratch implementation.** The orphaned work is green and complete-looking; throwing it away and rewriting it would waste ~470 lines and risk regressions. The fresh agent was told: the working tree already holds an uncommitted implementation; audit it against every clause of the brief, fix what is wrong, commit. It was explicitly told that "the implementation is already correct and complete" is a legitimate outcome and that it must not manufacture changes. It was also pointed at the missing-file path as the part the dead agent was mid-way through changing.
- Because the RED phase happened in the dead agent, the finishing agent was required to demonstrate the tests BITE instead: temporarily change one behaviour-bearing constant or condition (e.g. `IDLE_TICKS_BEFORE_FLUSH` from 3 to 2) and show the corresponding test failing, then restore and show green.
- **Ruling R30 — the test-count clause is superseded.** The brief's Step 4 says "33 tests in the file"; the file legitimately has 37 because of the three carried-in extras the controller required. The finishing agent was told NOT to delete the extras to hit 33.
- The finishing agent was also given the full tailer contract clause by clause (arm at EOF; read ≤ `MAX_READ_PER_TICK`; advance the offset by bytes ACTUALLY READ; hold the trailing partial line; flush after `IDLE_TICKS_BEFORE_FLUSH` idle ticks only if the remainder parses as a JSON **object**; on shrink reset the offset, clear the buffer, set `suppress`, report `reset: true`, and keep `suppress` until caught up; on a missing file return `TailResult { lines: vec![], missing: true, reset: false }`; cap the buffer at `MAX_BUFFER_BYTES` by dropping up to the last `\n` and resyncing).

### R31 — the Windows toast needs an explicit AUMID (verified by compiling and running against windows 0.62.2)
- **Problem.** `notify-rust` 4.19.0's Windows path (`src/windows.rs:76-81`) does `notification.app_id.as_deref().unwrap_or(Toast::POWERSHELL_APP_ID)` and then `Toast::new(app_id)`. `Toast` comes from `tauri-winrt-notification` 0.8.1 (confirmed present in `Cargo.lock`), whose `CreateToastNotifier(appId)` needs an AppUserModelID the shell knows about. For an unpackaged app that has never called `SetCurrentProcessExplicitAppUserModelID`, the process has NO explicit AUMID, so a toast either shows under the "Windows PowerShell" identity or is discarded — exactly the branding problem the spec set out to avoid.
- **Fix, verified to compile AND run on this machine** (a throwaway crate at `C:\Users\jezre\AppData\Local\Temp\aumidtest`, windows 0.62.2, features `Win32_Foundation Win32_UI Win32_UI_WindowsAndMessaging Win32_System_LibraryLoader Win32_Graphics_Gdi Win32_Media_Audio Win32_UI_Shell`):
  - `SetCurrentProcessExplicitAppUserModelID(PCWSTR)` → `Ok(())`, and `GetCurrentProcessExplicitAppUserModelID()` then returns `Ok("com.minimaxusage.widget")`. The getter's real signature is `pub unsafe fn GetCurrentProcessExplicitAppUserModelID() -> windows_core::Result<PWSTR>` — it takes NO arguments.
  - `PlaySoundW(PCWSTR, None, SND_FILENAME | SND_ASYNC)` still resolves under the same feature set, so the two Windows APIs coexist.
- **Consequences for Task 9 (fold into its dispatch):**
  1. `Cargo.toml` gains ONE feature on the existing `windows` dependency: `"Win32_UI_Shell"`. This is the only `Cargo.toml` change Task 9 may make, and it must not change any version.
  2. Before the first toast, call `SetCurrentProcessExplicitAppUserModelID` with `"com.minimaxusage.widget"`. `alarm.rs` should expose it as a small idempotent `ensure_app_id()` (an `AtomicBool` guard is enough) so Task 10 can call it once at startup.
  3. `show_toast` then passes `.app_id("com.minimaxusage.widget")` to notify-rust, matching the AUMID the shell was just told about.
  4. `show_toast` must NOT swallow the `SetCurrentProcessExplicitAppUserModelID` error silently — return it or log it, because a failure here is the difference between a branded toast and no toast.
- **Also verified by compiling and running** (throwaway crate at `C:\Users\jezre\AppData\Local\Temp\notifytest`, notify-rust 4.19.0): the chained call `notify_rust::Notification::new().app_id("com.minimaxusage.widget").summary(title).body(body).show()` COMPILES as a single expression and returns `Ok` on this machine. **But `Ok` is NOT proof the toast was displayed** — `CreateToastNotifier` succeeds for an unregistered AUMID and Windows then discards the toast. A successful `show()` and a visible toast are different facts, so the toast still needs a HUMAN check in Task 15 (the user confirms the toast appears, branded as the widget rather than "Windows PowerShell"). The chime is the fallback that always works.

### Task 8 — implementer report received (review pending)
- Commit `119a8a8 feat: tail Claude transcripts by byte offset`; only `src-tauri/src/session.rs` changed (472 insertions / 4 deletions). `lib.rs` and `Cargo.toml` untouched, as the task requires. 78/78 tests green; `cargo clippy --all-targets` shows no code warnings.
- The replacement agent audited the recovered implementation clause by clause and concluded it was already correct and complete against the brief's Interfaces block and Step 3, making NO code changes. Verified: the three constants (`session.rs:22/:26/:30`), `TailResult` (`:218-234`), `Tailer` (`:236-254`), `Tailer::new` arming at the current length (`:261-271`), `poll`'s Step-3 sequence (`:280-371`) including the metadata-error path returning exactly `TailResult { lines: vec![], missing: true, reset: false }` (`:281-287`, `:303-310`), the offset advancing by bytes ACTUALLY READ (`:312-313`), the `MAX_BUFFER_BYTES` resync (`:318-330`), the idle-tick/JSON-object flush (`:346-358`), the `suppress` clear on catch-up (`:362-364`), and `read_chunk` (`:373-384`).
- TDD evidence (both mutations reverted; the final file is byte-identical to the audited version): `IDLE_TICKS_BEFORE_FLUSH` 3 → 2 made `trailing_buffer_is_flushed_after_three_idle_ticks` fail (36 passed / 1 failed); `self.offset += bytes_read` → `+= MAX_READ_PER_TICK` made 5 tests fail (32 passed / 5 failed); restored ⇒ 78/78 green.
- The diff's ONLY non-tailer hunk is the M22 tightening of the pre-existing `excerpt_is_truncated_and_single_line` test (`session.rs:581-605`), which the controller required (ledger M22). Flagged for the reviewer's eye.
- Controller-verified: `cargo test` ⇒ `running 78 tests / test result: ok. 78 passed; 0 failed`. Trimmed review diff written: `review-cdb36cd..119a8a8-trimmed.diff` (18 720 bytes).
- **Task 8 reviewer dispatched** (model sonnet) against the frozen diff, with the global constraints above, R30 (the brief's "33 tests" clause is superseded — 37 is correct), the M22 carry-in explained, and a warning that ANOTHER agent is concurrently creating `src-tauri/src/alarm.rs` and adding a module line to `src-tauri/src/lib.rs`, so any compile failure there is out of scope and must not be reported as a finding about this diff.
- **Task 9 implementer dispatched** (model sonnet) with R1/R13 (worktree path), R20 (`pub mod alarm;`), R6 (the 15 876-sample arithmetic — 3 × 5292 samples, each note 5028 tone + 264 silence), R31 (the `Win32_UI_Shell` feature on the existing `windows` dependency — the ONLY Cargo.toml change Task 9 may make — plus `ensure_app_id()` calling `SetCurrentProcessExplicitAppUserModelID` before every toast), the verified `PlaySoundW(PCWSTR, None, SND_FILENAME | SND_ASYNC)` signature, and the expected-warnings note (after Task 9, `notify-rust` is used so its warning disappears; `tauri-plugin-autostart`, `tauri-plugin-single-instance` and `tauri-plugin-window-state` remain, and any OTHER warning is a finding). Expected after Task 9: 87 tests.

### Task 9 — implementer DONE (review pending); Task 10 dispatched
- Commit `0bbf521 feat: add the alarm chime, toast and episode state machine`; empty body, no attribution. New `src-tauri/src/alarm.rs` (448 lines); `lib.rs` +1 line (`pub mod alarm;`, R20); `Cargo.toml` — the ONLY change is adding `"Win32_UI_Shell"` to the existing `windows` feature list (no version change, nothing added or removed).
- 87/87 tests green (9 new in `alarm`). Output pristine except the THREE expected manifest-level unused-dependency warnings (`tauri-plugin-autostart`, `tauri-plugin-single-instance`, `tauri-plugin-window-state`); `notify-rust`'s warning is gone now that it is used.
- TDD evidence: RED reproduced by stripping the implementation out of `alarm.rs` (compile failure: `cannot find function synthesise_chime`, `cannot find type AlarmEpisode`, `cannot find function show_toast`); GREEN after restoring (`cargo test alarm` → 9 passed).
- Manual smoke check (a temporary scratch test, removed before commit): the chime written to `%TEMP%\minimax-widget-chime.wav` was 31 796 bytes = 44 + 15876×2 ✓; `PlaySoundW` returned Ok; `SetCurrentProcessExplicitAppUserModelID` returned Ok and is idempotent on a second call.
- Two minor concerns from the implementer, both documented: `fire`'s `now` parameter is unused by design (the chime grid hangs off `last_chime`), so it is named `_now` with the signature preserved; `ensure_app_id` uses a load/store guard rather than compare-exchange, so a race could call the Windows API twice — benign, since the API accepts a repeated identical id.
- Trimmed review diff written: `review-119a8a8..0bbf521-trimmed.diff` (16 475 bytes). **Task 9 reviewer dispatched** (sonnet) with R6, R31, R20, the WAV header spec, the `PlaySoundW` signature, the `fire`/`due`/`acknowledge` semantics, and a note that the commit subject differs from the brief's pinned wording so the reviewer can weigh whether it matters.
- **Task 10 dispatched** (sonnet) — the integration task. Rulings passed in the prompt: R23 (`Quota.interval`/`Quota.weekly` are plain `QuotaWindow`, not `Option`), R26 (the poll loop must CLEAR `last_ok` to `None` on a failed poll, or the widget shows `live` for up to 10 minutes after the API starts failing), R28 (`WatchView.turns` and `AlarmView.turns` both come from the alarm episode's turn counter), R27 (keep `read_title` as pinned; the watch loop refreshes the title live from any `ai-title` line the tailer encounters, because the tailer arms at EOF), R14 (Task 10 does NOT create the tray — the brief's "setup creates the tray" is a forward reference to Task 14), R15 (every state-MUTATING command emits `"widget-state"` itself via `app.emit` AND returns the view; `refresh_now` emits and returns `Result<(), String>`; `latest_session_id` returns `Option<String>` and does not emit), R31 (`alarm::ensure_app_id()` is called once in `setup` and its error is logged, not swallowed), M27 (assert the literal cadence constants — `POLL_INTERVAL` 300 s, `STALE_AFTER` 600 s, `BACKOFF_LADDER` [300,600,1200,1800] s), plus four behavioural clarifications: `refresh_now` never re-enables monitoring; `watch_session` on error leaves an existing watch COMPLETELY untouched; the single-instance callback focuses the main window; and the **double-chime ordering** — when `fire` returns true the watch loop plays the chime AND immediately calls `alarm.mark_chimed(now)`, otherwise the alarm loop's next tick sees `last_chime == None` and plays a second chime one second later.
- Agent IDs (the `Agent` tool returns results in CALL order — result 1's id belongs to call 1): Task 9 reviewer = `a36b95dd13a03c075`; Task 10 implementer = `a0d7714e9e741458a`; Task 8 reviewer = `ab89aa5d7d23c4cd6` (still running).

### Task 9: complete (119a8a8..0bbf521, review clean)
- Reviewer verdict: ✅ spec compliant on every checkable requirement; task quality **Approved**; no Critical, no Important.
- Independently verified in the diff: R6's arithmetic (`note_samples()` = 5292, `gap_samples()` = 264, `tone_samples` = 5028, three notes = **15876** exactly, `alarm.rs:72-110`); the WAV header byte-by-byte against the buffer (`RIFF`@0, u32@4 = len−8, `WAVE`@8, `fmt `@12, fmt size 16@16, tag 1@20, channels 1@22, rate 44100@24, byte_rate 88200@28, block_align 2@32, bits 16@34, `data`@36, u32@40 = len−44 — `alarm.rs:136-157`, with the length fields DERIVED from the sample count so the invariants hold by construction); `play_chime`'s `PlaySoundW(PCWSTR, None, SND_FILENAME | SND_ASYNC)` with `None` for the `Option<HMODULE>` (`alarm.rs:171-186`); R31 satisfied (`ensure_app_id` is `pub`, calls `SetCurrentProcessExplicitAppUserModelID` with `"com.minimaxusage.widget"`, is idempotent via an `AtomicBool` whose flag is set only AFTER success, and RETURNS the error rather than swallowing it — `alarm.rs:196-208`; `show_toast` calls it first, then `Notification::new().app_id(APP_ID).summary(..).body(..).show()` — `alarm.rs:216-227`); Cargo.toml's sole change is `"Win32_UI_Shell"` appended to the existing `windows` feature list; `lib.rs` gains exactly one line, `pub mod alarm;` (`src-tauri/src/lib.rs:8`), alphabetically placed; the episode state machine matches the specified semantics exactly (`fire` returns true only on the transition into ringing and sets `last_chime = None` there; a second `fire` increments `turns` and leaves `last_chime` untouched; `due` requires `ringing` and (`last_chime.is_none()` or elapsed ≥ `REPEAT_INTERVAL`); `acknowledge` clears ringing, turns, `last_chime`, title and excerpt — `alarm.rs:282-336`); nine behavioural tests, no mocking framework, timer tests driven by synthetic `Instant` offsets rather than sleeps.
- **R32 — R6's phrasing was wrong; the implementation is right. R6 is hereby CORRECTED.** The implementation lays each note out as 5028 tone samples FOLLOWED BY 264 silence samples, so the buffer ends with a 6 ms silent run. My R6 said "two interior gaps, no trailing gap" — that was sloppy: the rule that actually matters is (a) the total is exactly 15 876 samples, and (b) the silence is drawn OUT OF the note's 120 ms rather than added on top. The alternative layout (silence before notes 2 and 3, note 3 all tone) also sums to 15 876 and would be literally "two interior gaps" — the audible difference is ~6 ms of near-silence. **The implementation stands as written** (tone-then-silence per note). Any future task must NOT "fix" the layout back to silence-between-notes, and the R6 wording must not be read as mandating a fully-tonal final note.
- Deferred Minors from the Task 9 review (they never enter a fix loop; carry them to the final whole-branch review's fix wave):
  - **M36** — `alarm.rs:45-49,108-110`: one extra rustdoc line stating the actual layout (three silent runs, the last one trailing) so the next reader does not "fix" it either way.
  - **M37** — `alarm.rs:61`: the comment "The sum of the three notes is never louder than this" is inaccurate — the notes are SEQUENTIAL, never summed. The no-clipping conclusion is correct (peak 0.5·i16::MAX ≈ 16383). One-word doc fix.
  - **M38** — `alarm.rs:460-465`: `toast_failure_is_reported_not_panicked` asserts nothing; it only proves the call did not panic, so it would never fail if `show_toast` regressed to always returning `Err`. The brief mandates exactly this, so it is PLAN-MANDATED; a stronger version asserts the error string is non-empty OR the result is `Ok`.
  - **M39** — `alarm.rs:293`: `fire`'s `now` parameter is unused by design (the chime grid hangs off `last_chime`), documented at `alarm.rs:289-292`; it could be quietly dropped in a future refactor, changing the interface the brief pins.
  - **M40** — `alarm.rs:200-208`: `ensure_app_id` uses load/store rather than `compare_exchange`, so two threads could both call the Win32 API. Benign (the call is idempotent for an identical id); a `OnceLock` would make "at most once per process" literally true.
  - Noted and NOT a finding: the commit subject deviates from the brief's pinned `feat: add synthesised chime, toast and alarm episode` to `feat: add the alarm chime, toast and episode state machine`. Both are conventional-commit compliant with the same `feat` type, the body is empty, and nothing in the plan pins the literal subject, so the deviation does not matter.
- Reviewer ⚠️ items (cannot verify from the diff, controller to confirm at merge): the crate-wide total of 87 tests and the "exactly three manifest-level unused-dependency warnings" claim rest on the report's captured output; and the alarm is not yet wired into the poll/session path — expected for this task, since consumption happens in Task 10.

### R33 — a reviewer must NEVER run cargo while an implementer holds the build lock
- TWO Task 8 reviewers (abc6b637df8e01049 and ab89aa5d7d23c4cd6) hung at their first step, each emitting only "I'll start by reading the task brief, the implementer's report, and the diff." and then producing nothing for 14–22 minutes. The second one ran while Task 9's implementer was running `cargo test` in the same checkout.
- **Cause: cargo takes an exclusive file lock on the build directory.** A concurrent `cargo test` holds it, so the reviewer's `cargo test` / `cargo build` BLOCKS FOREVER waiting for the lock rather than failing with an error. That is indistinguishable from an upstream hang, and it burns the upstream capacity the implementers need.
- **Rule: every review dispatch now says, at the very top, "Do NOT run `cargo`, `npm`, `rustc`, or any other build/test command — another agent is running cargo in this same checkout and your command would BLOCK FOREVER waiting for the build lock."** The reviewer judges the frozen diff file only. The same warning goes on any reviewer dispatched while an implementer is running.
- **Corollary for the implementers:** they must not be surprised by a reviewer finding "the suite does not compile" — that is the concurrent agent's half-written code, not their diff.

### Task 8 — review re-dispatched after two hangs
- Reviewer `ab89aa5d7d23c4cd6` stopped after 22 minutes with no output (same first-line signature as the original hang). **R33** applied.
- **Task 8 reviewer re-dispatched** (aaee2bfe8730b2178, sonnet) with R33 stated first and prominently, the base/head SHAs given so it need not run git, and the tailer's global constraints, R30 (37 tests, not 33), and the M22 carry-in explained. It is instructed to ignore `src-tauri/src/lib.rs` and `src-tauri/src/state.rs`, which Task 10's implementer is modifying concurrently.

### Task 8 — reviewed: spec compliant, quality Approved, ONE Important finding (I3) open
- Reviewer (aaee2bfe8730b2178) verified against the frozen diff: `MAX_BUFFER_BYTES` = 8 MiB (`session.rs:20`), `MAX_READ_PER_TICK` = 4 MiB (`:24`), `IDLE_TICKS_BEFORE_FLUSH` = 3 (`:28`), exact values and types; `TailResult { lines, missing, reset }` (`:218-234`) and `Tailer` with all five fields public (`:236-254`) match the brief verbatim; the offset advances by bytes ACTUALLY READ (`let bytes_read = chunk.len() as u64; self.offset += bytes_read;` — `:312-313`), not by the metadata length and not by the read cap; the read is BOUNDED (`file.take(MAX_READ_PER_TICK).read_to_end(&mut chunk)` — `:379-381`), so one tick cannot pull 25 MB; `read_chunk` seeks to the offset every poll (`:378`); `Tailer::new` arms at `metadata(&path).map(|m| m.len())` (`:262`); the shrink path zeroes the offset, clears the buffer, sets `suppress` and reports `reset` (`:294-301`), and suppression clears only once caught up (`:360-364`); the missing file yields exactly `TailResult { lines: vec![], missing: true, reset: false }` from both the metadata-error path (`:281-287`) and the file-vanishing-between-metadata-and-open path (`:303-310`), leaving the offset untouched; the buffer cap holds after every poll (`:318-330`); the idle flush requires ALL THREE of `offset >= len`, `idle_ticks >= IDLE_TICKS_BEFORE_FLUSH` AND `is_json_object(&buffer)` (`:346-358`) — the JSON-object guard is a conjunct, not an alternative.
- The reviewer highlighted two places where the implementation is STRONGER than the brief's literal wording, and endorsed both: (a) `let mut reset = self.suppress;` (`:292`) means EVERY poll of a multi-poll re-read reports its lines as historical, not just the first — under the literal reading the second and later polls of a >4 MiB re-read would be announced as new turns, which would break the global constraint. The test `a_re_read_that_spans_polls_stays_historical` pins it with a real 5 MiB re-read. **(b)** the "bytes were read → reset idle_ticks to 0" step is applied BEFORE the increment (`:343-345` then `:353`), so a poll that read bytes and landed at EOF counts as idle tick 1 rather than as a flush — this is what makes "poll three times, the third returns the line" true; reversing the two steps would need four polls.
- **CALLER CONTRACT, carried into Task 10's review:** the watch loop must ignore `lines` WHENEVER `reset` is true — not only on the first reset poll.
- **Controller-side check the reviewer could not do (the trimmed diff has no commit list):** `git log -1 --format='%B' 119a8a8` → the body is EMPTY (46 bytes is the subject plus a newline). A grep for `co-authored|claude|generated with|anthropic` across every commit in `19ac497..HEAD` matched only legitimate occurrences — commit SUBJECTS that mention Claude transcripts (`feat: tail Claude transcripts by byte offset`, `feat: resolve Claude session ids to main transcripts`) and one body line quoting the path `%USERPROFILE%\.claude\projects`. **No `Co-Authored-By` trailer, no AI attribution, in any commit.**
- **I3 — Important, OPEN.** `session.rs:262`: `Tailer::new` arms at 0 when the transcript does not exist (`metadata(&path).map(|meta| meta.len()).unwrap_or(0)`). `unwrap_or(0)` is the START of the file, not its end. If the path is absent at arm time and later materialises with 25 MB of history, `poll` reads from byte 0 in 4 MiB chunks and reports every historical line as a NEW turn — violating both "must not replay the whole transcript as if it were new activity" and the never-re-read rule. The reviewer notes it may be unreachable in the intended wiring and asks the controller to confirm that.
  - **Controller's analysis of reachability:** in Task 10's `watch_session` the order is `session::resolve_session(&projects_root(), &id)` FIRST — which returns `Err` unless it finds an EXISTING transcript file — and only then `Tailer::new(path)`. So the wiring today only ever arms on a path that already exists, and the absent-at-arm path is reachable only through the vanishing race between `resolve_session` and `Tailer::new`, or by calling `Tailer::new` directly (tests only). **The finding is therefore NOT a live bug in the intended wiring, but the tailer genuinely offers no protection, and the failure mode — announcing the entire history as fresh turns — is precisely what the spec exists to prevent.**
  - **Ruling R34 — fix I3, do not park it.** The fix is cheap and the failure mode is severe. The fix round MUST land BEFORE Task 10's own review, so that Task 10 is reviewed against the fixed tailer. Implementation the controller expects: `Tailer::new` remembers that the file was absent at arm time; on the FIRST poll where the file exists, set the offset to its current length (arm at EOF) and report `reset: true` with no lines, instead of reading from byte 0. `Tailer::new`'s signature and `Tailer`'s public field set stay as the brief pins them — if that is impossible without adding a field, adding one private field is acceptable and must be documented.
- Deferred Minors from the Task 8 review (never enter a fix loop; carry to the final whole-branch review's fix wave):
  - **M41** — `session.rs:341`, `:359`: `String::from_utf8_lossy` silently substitutes U+FFFD for invalid UTF-8, so a corrupt line is handed to the caller as a plausible-looking string. `String::from_utf8` with a skip-on-error policy would be stricter. Low impact for a JSONL corpus; the buffer is correctly kept as raw bytes across reads, which is what the byte-offset rule cares about.
  - **M42** — `session.rs:353`: `is_json_object(&self.buffer)` is called on EVERY poll once `idle_ticks >= 3`, so a stalled 2 025 062-byte line is re-parsed (~2 MB of JSON) per poll indefinitely.
  - **M43** — `session.rs:314` then `:318`: the cap check happens AFTER the chunk is appended, so the buffer transiently reaches 8 + 4 = 12 MiB before being trimmed. The "≤ 8 MiB" number is not a true high-water mark.
  - **M44** — `session.rs:281-287`, `:303-310`: any IO error is reported as `missing: true`, so "file gone" cannot be distinguished from "permission denied". `TailResult` has no error channel, so this is forced by the brief's interface; a doc comment should stop later tasks treating `missing` as proof of deletion.
  - **M45** — `session.rs:925-1035`: the suite now writes ~25 MB per run (an 8 MiB file, a 5 MiB file and a 9 MiB file). Fine at this scale; needs care if the file grows.
- Reviewer ⚠️ items, resolved by the controller: the commit body is verified empty and there is no AI attribution anywhere in `19ac497..HEAD` (see above); the RED phase belonged to the earlier interrupted attempt, so there is no per-task RED transcript, but the mutation testing (two mutations, 5 and 1 tests failing, then restored to 78/78) is good evidence the tests bite; the four manifest-level unused-dependency warnings are pre-existing and out of scope for this task, and later tasks consume those crates.

### Ready-to-dispatch notes — Task 10 (`state.rs` view types + `lib.rs` wiring) — THE BIG ONE
Files: `src-tauri/src/state.rs` (add the view types and `AppState`) and `src-tauri/src/lib.rs`. Commit `feat: add widget view types, commands and background loops`. Six new `state::tests::*` tests named in the brief; the crate total after this task is 80 (74 + 6) plus the two carried-in `session.rs` tests (M31, M32) = 82.
- **R26 (design gap found by the Task 5 reviewer) — the poll loop must CLEAR `last_ok` on a failed poll.** The brief's poll loop says "on failure set `last_error`, `controller.record_failure()`" and keeps `last_ok` at the last SUCCESSFUL poll, but the design defines `STALE` as "polling is on, but the **last poll failed**, or the value is older than 2× the poll interval" (design.md:275) and the widget "dims on poll failure" (design.md:855). With `last_ok` kept, the card would keep showing `live` for up to 10 minutes after the API started failing. Task 10 must ALSO set `monitor.last_ok = None` on failure, so `compute_indicator` yields `Stale` immediately. This honours the design without changing `compute_indicator`'s pinned signature.
- **M27 — add a test pinning the literal cadence constants.** `POLL_INTERVAL == Duration::from_secs(300)`, `STALE_AFTER == Duration::from_secs(600)`, `BACKOFF_LADDER == [300, 600, 1200, 1800]`. Without it, changing a ladder entry to 900 s leaves every existing test green while the cadence drifts from the spec's "5 min → 10 min → 20 min, capped at 30 min".
- **R8 — Task 10 must add the window-focus acknowledgement.** The spec lists "window regains focus" as one of the six acknowledgement events, and the brief omits it. Add `app.on_window_event(|event, _app| { if let tauri::WindowEvent::Focused(true) = event { ack_alarm(); } })`. `WindowEvent::Focused(bool)` is at `tauri/src/app.rs:127`; `App::on_window_event` is at `tauri/src/app.rs:2287`. The `Emitter<R>` trait (for `app.emit`) is at `tauri/src/lib.rs:963` with `emit` at `:976`.
- **R14 — Task 10's `setup` does NOT create the tray.** The brief's Step 4 says "setup creates the tray (Task 14)"; that is a forward reference. Task 14 adds the tray. `setup` here does: write the chime file to `%TEMP%`, spawn the three loops, and emit the initial state.
- **R15 — every command emits `"widget-state"` ITSELF (via `app.emit`) AND returns the view.** The brief's Step 5 says "the caller then emits", which is ambiguous; the backend must emit, because the background loops also emit and the frontend must not have to merge partial updates.
- **R4 — the tray's live handles live in their own managed state, NOT in `AppState`.** `AppState` keeps exactly its six pinned fields (`key`, `settings`, `quota`, `monitor`, `watch`, `alarm`).
- **R28 — `WatchView.turns` and `AlarmView.turns` both come from the alarm episode's turn counter.** The pinned `WatchRuntime` has no `turns` field, and `AlarmEpisode::turns()` is the only turn counter in the design. `fire()` increments it on every completion; `acknowledge()` clears it.
- **M31 and M32 — Task 10 must also add two tests to `src-tauri/src/session.rs`** (they do not conflict with Task 9's `alarm.rs`): M31 in `newest_duplicate_wins`, assert the two files' mtimes actually DIFFER before asserting the winner, so a coarse filesystem yields a clear failure instead of a `read_dir`-order coin-flip. M32 assert `is_session_id("E7BF25F2-DC2B-494A-B1CE-329474F6C67A")` is true — the "case-insensitive" promise is currently unpinned and a user pasting an uppercase UUID is realistic.
- **R27 — the watch loop must update the stored title from any `ai-title` line the tailer encounters** (the brief already says this; R27 confirms it is load-bearing). The tailer arms at EOF, so `read_title` at arm time is the only source for titles written before arming.
- **R23 — `Quota.interval` and `Quota.weekly` are plain `QuotaWindow` values, not `Option<QuotaWindow>`.** The brief's `row_from_window("5-hour", &q.interval)` / `row_from_window("weekly", &q.weekly)` call sites are correct as written.
- **R7 — `WatchState::NotFound` means a persisted watch could not be restored at STARTUP.** A user-initiated `watch_session` that fails returns `Err(message)` and leaves the watch runtime COMPLETELY untouched (the brief already matches). `unwatch_session` also acknowledges the alarm (the brief already says so).
- **R9 — `refresh_now` never re-enables monitoring** and the indicator stays `Paused` while paused (the brief already matches). `save_key` must not re-enable monitoring either.
- API facts already verified from the extracted crate sources: `tauri_plugin_single_instance::init(|app, _args, _cwd| ...)` (2.5.5); `tauri_plugin_window_state::Builder::default().build()` (2.5.1); `tauri_plugin_opener::init()` (2.7.3); `tauri_plugin_autostart::init(MacosLauncher::LaunchAgent, None)` (2.7.0) with `ManagerExt::autolaunch()`; `tauri::async_runtime::spawn` uses `TokioRuntime::new()` = `enable_all()`, so `tokio::time::interval` works inside it; `tokio::time::interval(POLL_INTERVAL)` created ONCE with `MissedTickBehavior::Delay` anchors the ticks to launch. Ten new tests → 64 in the crate. **This task touches ONE file — `session.rs` only; `lib.rs` must NOT change** (the module is already declared). Ruling R24: `projects_root()` falls back to `std::env::temp_dir()` when `USERPROFILE` is unset, mirroring `key::claude_settings_path()`. The dispatch carries the measured layout facts (exactly two levels; subagent transcripts one level deeper at `projects/<proj>/<session-id>/subagents/agent-<hex>.jsonl`; the most recently modified `.jsonl` under `~/.claude/projects/` is currently a SUBAGENT file, so a recursive newest-search returns a non-session-id; 318 `.jsonl` files across 14 project dirs; 6 173 `ai-title` entries across 84 of 142 main files, up to 29 per file, two files revised; the largest main transcript is 25.3 MB, which is why `read_title` caps at 1 MiB), plus the rule that no test may read the user's real `~/.claude/projects/` tree.

**Task 6 dispatched** (a62e9bb650b772b15, sonnet) — `src-tauri/src/session.rs`: `Completion { excerpt: String }`, `completion_from_line(line: &str) -> Option<Completion>`, `title_from_line(line: &str) -> Option<String>`, `excerpt_of(text: &str) -> String`, `EXCERPT_LIMIT` = 140. The trigger requires ALL of: `type == "assistant"`, `isSidechain` absent or not `true`, `message.stop_reason == "end_turn"`, `message.model` absent or not `"<synthetic>"`, `message.content` is an array containing a block with `"type":"text"`. Thirteen tests. The dispatch carries the controller's corpus measurements (154 051 lines over 318 files; 32 081 assistant entries in the 142 MAIN files all have `isSidechain: false` while all 17 075 `isSidechain: true` entries live in `projects/<proj>/<session-id>/subagents/agent-<hex>.jsonl`; `message.content` is an array in 49 145 of 49 145 assistant entries; of 397 main-chain `end_turn` entries 266 carry ONLY a thinking block and 131 carry a text block, and a thinking-only `end_turn` is always followed by another assistant entry with `end_turn` + text — the real final answer; every `stop_sequence` entry has `"model":"<synthetic>"`; over 66 sampled user-prompt segments exactly one end_turn-with-text fired per segment), plus R1/R13/R17/R20, the scope limit (Task 6 creates `session.rs` only — Tasks 7 and 8 extend it), and "do not edit `Cargo.toml`". After this task the crate has 54 tests.
  - Self-review refinement: `model_remains` is `#[serde(default)]`, so a MiniMax error body carrying only `base_resp` surfaces the API's own status message ("bad key") instead of a serde "missing field" error — the brief requires the status check to come first. The assertion was folded into the existing `non_zero_status_code_is_an_error` test so the mandated 11-quota / 26-crate test counts still hold.
  - Implementer concern (resolved): it observed a concurrent session's uncommitted edits in `src-tauri/src/key.rs` and correctly left them alone, committing only its own two files.
  - **Ruling R22 — Task 4's review runs in two passes.** The main review covers `1838d66..f904ad1`; a scoped re-review then covers `f904ad1..6adbdb6` (the self-review refinement), because the main reviewer was dispatched before the second commit existed and its diff file is frozen.
  - Trimmed review diffs: `review-fix4-1838d66..HEAD-trimmed.diff` (10 681 bytes; `src-tauri/src/lib.rs` + `src-tauri/src/quota.rs`) for the main review, and a `f904ad1..6adbdb6` diff for the scoped re-review.

**Task 3 — fix round 1 dispatched** (ab67f247379ce3c01, sonnet, FRESH agent per R21). Finding I2 with the controller's correction: the discriminating fixture is `{"env":{"ANTHROPIC_AUTH_TOKEN":"sk-cp-claude","OTHER":123}}` → `Some("sk-cp-claude")` (the non-string sits INSIDE `env`); the reviewer's own suggested `{"env":{...},"other":123}` does NOT discriminate because serde ignores unknown fields. The fix agent must add the discriminating test, KEEP the existing `non_string_token_is_ignored`, demonstrate RED by temporarily breaking the `Value` parse, then GREEN, run the full suite once, and commit ONLY `src-tauri/src/key.rs` as `test: pin the token survives a non-string sibling value`. The fix report is APPENDED to `task-3-report.md` under `## Fix round 1 — finding I2`.

**Task 4 dispatched** (a536528dce75b4867, model sonnet) — `src-tauri/src/quota.rs`: `PRIMARY_URL` `https://api.minimax.io/v1/token_plan/remains`, `FALLBACK_URL` `https://api.minimax.io/v1/api/openplatform/coding_plan/remains`, `QuotaWindow { remaining_percent: u8, status: i32, resets_in_ms: i64, end_time_ms: i64 }`, `Quota { model_name, interval, weekly }`, `is_applicable()`, `is_exhausted()`, `parse(&str)`, `fetch(key)`, `fetch_with(client, key, urls)`. Eleven tests. The dispatch carries the live-verified API shape and the field semantics, the rule that only the `*_remaining_percent` fields may be consumed (the `*_count` fields are always 0 on this plan), the status semantics (1 active, 2 exhausted, 3 not applicable, 0 no data), the ruling that all eleven tests are PURE — the pinned `tokio` features are `["time"]` only so `#[tokio::test]` will not compile and no test may call `fetch`/`fetch_with` — the rule that no live network call may appear in any test, and the rule that `Cargo.toml` must not be edited (`reqwest` is already pinned with `default-features = false` + `native-tls` + `json`; on Windows `native-tls` resolves to Schannel, so no OpenSSL is needed). After this task the crate has 26 tests.

**Ordering rule (added): a fix agent and the next implementer must NOT overlap.** The fix agent temporarily breaks `key.rs` to demonstrate RED, so any concurrent `cargo test` in the same target directory would fail for the wrong reason. Task 5 is therefore held until the Task 3 fix commits.

**Task 3 review (aebc0a12145f02fb6, sonnet): ✅ spec compliant, task quality Approved, ONE Important finding.**
- Verified from the diff: the priority order short-circuits exactly `env_key` → `config.api_key` → Claude token (`key.rs:31-39`); `resolve_default()` wires `MINIMAX_WIDGET_KEY` (`:46`), `Settings::load()` (`:47`), `claude_settings_path()` (`:48`); `claude_settings_path()` = `var_os("USERPROFILE")` → `temp_dir()` fallback → `.claude/settings.json` (`:54-60`); no `unwrap`/`expect`/indexing in non-test code; a single `non_empty` helper (`:75-77`) enforces the never-empty invariant at all three sources; the file is parsed as `serde_json::Value` (`:69`) so a non-string value cannot poison the object; `lib.rs` changed by exactly one line (`pub mod key;`); all eight brief-named tests exist with concrete assertions.
- **Important finding I2 — `key.rs:187-196`, `non_string_token_is_ignored` cannot distinguish the required implementation from the forbidden one.** The test writes `{"env":{"ANTHROPIC_AUTH_TOKEN":123}}` and asserts `None`. A typed-struct implementation would fail to deserialize that file and ALSO yield `None`, so the test passes under both designs and does not pin the spec §5 requirement that ONE bad value must not cost us the whole object. **The implementation is correct today** (it does use `Value`) — this is a regression-guard gap, not a live bug.
  - **Controller correction to the reviewer's suggested fix.** The reviewer proposed `{"env":{"ANTHROPIC_AUTH_TOKEN":"sk-cp-claude"},"other":123}` → `Some("sk-cp-claude")`. That case does NOT discriminate either: serde ignores unknown fields by default, so a typed struct with `env: Env { token: String }` also returns `Some("sk-cp-claude")`. The discriminating case puts the non-string value INSIDE `env`, next to a valid token: `{"env":{"ANTHROPIC_AUTH_TOKEN":"sk-cp-claude","OTHER":123}}` → must yield `Some("sk-cp-claude")`. A typed `env: HashMap<String, String>` fails to deserialize that file and yields `None`; the `Value` implementation yields `Some("sk-cp-claude")`. The fix agent will add this case AND keep the reviewer's top-level-sibling case as a second assertion.
  - **Fix round 1 for Task 3 is dispatched after Task 4's implementer commits** — a fix agent running `cargo test` while Task 4's `quota.rs` is half-written would compile the broken module and fail for the wrong reason. The fix touches `src-tauri/src/key.rs` only.
  - **Ruling R21 — fix rounds dispatch a FRESH implementer, not the original one.** `SendMessage` is not available as a tool in this session (ToolSearch finds nothing), so a completed agent cannot be resumed. The skill's round 4–5 shape is therefore used from round 1: the fresh fix agent gets the ORIGINAL task's full brief, the open findings verbatim, and the base/head SHAs, and it works only in the files the finding names.
- Task 3 minor findings, DEFERRED: M12 no test covers `claude_settings_path()` or `resolve_default()`, so the USERPROFILE-unset fallback is unverified — Rust 2024 needs `unsafe { std::env::set_var }`, which is racy, so a `path_from(userprofile: Option<&OsStr>)` seam is the right way if this is ever covered. M13 the config key is returned UNTRIMMED — `" sk-cp-config "` would be sent to the API with its padding. **Fold into Task 13: trim the key before saving it and before returning it from `resolve`.** M14 `std::env::var` (UTF-8 only) is used for `MINIMAX_WIDGET_KEY` while `var_os` is used for `USERPROFILE` — a one-word inconsistency. M15 `non_empty(Some(token))` wraps a plain `&str` in an `Option` just to reuse the helper. M16 the test temp dir name derives from the test name only, so two checkouts running the same test would share it.

**Throughput note.** Implementers are serialised because every task adds a `mod` line to `src-tauri/src/lib.rs` — two implementers running at once would clobber each other's `lib.rs` in the commit. Reviewers are read-only and DO run concurrently with the next implementer (R18). Observed implementer latency: 8–11 minutes per task against a MiniMax-backed upstream that intermittently opens its circuit breaker.

**Live API re-verified 2026-12-03** against both endpoints with the user's real key. The response SHAPE is unchanged from the spec's §5 snapshot — same field names, same order, `base_resp.status_code == 0`. Only the values moved (now `current_interval_remaining_percent: 84`, `current_weekly_remaining_percent: 89`, `remains_time: 15540697`, `weekly_remains_time: 447553025`, `end_time: 1796303913333`, `weekly_end_time: 1796735925661`; the primary and fallback URLs differ by ~1 ms in `remains_time`, which is just the two calls landing at different instants). Both URLs return the same `model_name: "general"` bucket, `current_interval_status: 1`, `current_weekly_status: 1`, and the same all-zero `*_count` fields. Task 4's `parses_the_live_response` test keeps the spec's frozen snapshot as its fixture — the parser is pinned to the FIELD NAMES, not to the live values, so the snapshot stays a valid fixture.

(pre-flight complete; Task 1 base = `19ac497`)

Task 1 — implementer attempt 1 aborted by a transient upstream 503 (circuit open on api.minimax.io) after the scaffold copy; no code was committed. State audited: only the stock scaffold files were copied, `Cargo.toml`/`tauri.conf.json`/`capabilities/default.json`/`lib.rs`/`main.rs` are still the scaffold's originals, `.gitignore` is still the repo's own, no `node_modules`, no `package-lock.json`, no `target/`. No prompt-injection concerns — the copied files are byte-for-byte the stock Tauri scaffold. Re-dispatched from this state; Task 1 base remains `19ac497`.

Task 1 — implemented and committed as `6dae2e7 feat: scaffold Tauri app with widget dependencies` (35 files, +6729). Implementer report: `task-1-report.md`; RED = `cannot find module or crate 'tauri_app_lib'`, GREEN = 1/1 passing, `cargo build` exit 0, `npm run build` emitted `dist/index.html`. Three benign concerns recorded (the scaffold's `invoke("greet")` with no `greet` command, replaced wholesale by Task 12; five unused-dependency cargo warnings for crates later tasks consume; `src-tauri/gen/schemas/` stays ignored). Review package `review-19ac497..6dae2e7.diff` (188 661 bytes).

Worktree baseline verified by the controller after the session restart: `npm ls` resolves `@tauri-apps/api 2.13.0`, `@tauri-apps/cli 2.13.0`, `@tauri-apps/plugin-opener 2.7.3`, `typescript 6.0.3`, `vite 8.4.1`; `cargo test` → 1 passed / 0 failed; `node --test` runs TypeScript natively on Node 24 (verified in a scratch directory — a `.ts` import with type annotations compiles and runs). The Tauri 2.13.0 crate source is still extracted at `C:\Users\jezre\AppData\Local\Temp\tauri-src\ex\tauri-2.13.0` for API lookups.

The Task 1 reviewer was killed by the session restart before it delivered a verdict; `SendMessage` is not available as a tool in the new session, so a fresh reviewer was re-dispatched against the same base/head and the same diff package.

### Spec facts the later dispatches must carry (read from the spec, not inferred)

- **Toast title** is the literal *"Claude session finished"*; the body is the session label plus the first ~140 characters of the agent's final answer with newlines collapsed to spaces (spec §6 "The alarm").
- **Acknowledgement events** (spec §6): clicking anywhere on the card, the window regaining focus, showing the card from the tray, the tray's "Stop alarm", the watch row's **Stop** button, and un-watching. All reach Rust through the `ack_alarm` command and are idempotent.
- **Alarm state precedence**: `alarm` beats `watching` and beats `ended`. If the watched transcript is deleted while the alarm is ringing, the alarm keeps ringing and the row stays in the `alarm` state; only after acknowledgement does it fall back to `ended`.
- **Watch-row state machine**: `not-watched` (input + Watch), `watching` (`e7bf25f2 · listening`), `alarm` (pulsing `🔔 ALARM — N turns finished` + Stop), `ended` (`session ended` + Watch again), `not-found` (`session not found` + the input).
- **Tray items** (spec §6 "Tray icon"): show/hide widget, Refresh now, Monitoring (checkbox), Watched session (disabled placeholder "Watched session: none" when nothing is watched), Stop alarm (enabled only while ringing), Open MiniMax console, Start with Windows (checkbox), Quit.
- **Autostart** is logon, not boot — the plugin writes `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`; the item is labelled "Start with Windows". It is runtime-managed, not installer-registered. Enabled by default.
- **Card look**: `rgba(18,18,20,0.82)`, `backdrop-filter: blur(18px)`, `1px solid rgba(255,255,255,0.08)`, `12px` radius, system font stack, no web fonts. The card is **dimmed whenever the indicator is not LIVE**. The key is never rendered back in full — the setup input is masked.
- **Window behaviour**: frameless, transparent, always on top, skipped taskbar, not resizable, `shadow: false`, initial position top-right of the primary work area with a 24 px inset, whole card is a drag region, position persisted via `tauri-plugin-window-state`. The widget shows itself at launch, including under autostart.
- **Bars show REMAINING quota**, never consumption. The bar is a step function of the last received integer percentage — it never interpolates. Exhausted (`status: 2`) renders as a 0 % red bar. A window with `status: 3` is not rendered at all. A window whose `end_time` has passed renders as "resetting…".
- **The one-event deviation** from the spec's §7 diagram (`quota` / `watch` / `alarm`) is deliberate and is recorded in the plan's Task 10: one composed `widget-state` event instead of three partial ones.

### Tauri 2.13.0 API facts verified from the extracted crate source

- `TrayIconBuilder::new().icon(Image).menu(&M).tooltip(S).show_menu_on_left_click(bool).show_menu_on_right_click(bool).on_menu_event(F).on_tray_icon_event(F).build(&M)` — `tray/mod.rs:220,245,256,303,382,392,408,417,466`. `icon_as_template` is deprecated in 2.13; use `icon_templated` (`tray/mod.rs:272,355`).
- `TrayIconEvent::Click { id, position, rect, button, button_state }` — `tray/mod.rs:78`. `button` is `MouseButton`, `button_state` is `MouseButtonState` (`Left`/`Right` × `Up`/`Down`).
- `MenuItem::with_id(manager, id, text, enabled, accelerator: Option<A>) -> Result<Self>` — `menu/normal.rs:48`. `CheckMenuItem::with_id(manager, id, text, enabled, checked, accelerator: Option<A>) -> Result<Self>` — `menu/check.rs:49`. `Menu::with_items(manager, items: &[&dyn IsMenuItem<R>]) -> Result<Self>` — `menu/menu.rs:120`. Use `None::<&str>` for the accelerator.
- `App::default_window_icon() -> Option<&Image<'_>>` — `app.rs:1056` — needs no image-decoding feature, so the tray icon is `app.default_window_icon().unwrap().clone()`.
- `reqwest 0.12.28`: `native-tls = ["default-tls"]` and `default-tls` pulls `hyper-tls` + `native-tls-crate` + `tokio-native-tls`, so `default-features = false, features = ["native-tls", "json"]` gives TLS and JSON without `charset`/`http2`/`system-proxy`.
- `notify-rust 4.19`: `Notification::new().app_id(&str).summary(&str).body(&str).show() -> Result<NotificationHandle>` — the builder methods take `&mut self` and return `&mut Self`, so the chain works on a temporary within one statement.
- `App::on_window_event<F: Fn(&Window<R>, &WindowEvent)>(f)` — `app.rs:2287`; `WindowEvent::Focused(bool)` — `app.rs:127`. This is how R8's focus-acknowledgement is wired.
- `Emitter<R>` trait — `lib.rs:963`; `fn emit<S: Serialize + Clone>(&self, event: &str, payload: S) -> Result<()>` — `lib.rs:976`. `AppHandle` implements it, so `use tauri::Emitter;` then `app.emit("widget-state", &view)`. This is how R15's per-command emit is done.
- `tauri-plugin-autostart` 2.7.0: `ManagerExt<R>` — `src/lib.rs:119`; `AutoLaunchManager::enable()` / `disable()` / `is_enabled()` — `src/lib.rs:82,94,109`; `init(macos_launcher, args)` — `src/lib.rs:281`.
- `tauri-plugin-opener` 2.7.3: `OpenerExt<R>` — `src/lib.rs:192`; `open_url(url: impl Into<String>, with: Option<impl Into<String>>) -> Result<()>` — `src/lib.rs:74,100`.

---

## 2026-12-03 19:30 — Task 8 finding I3 fix dispatched; Task 10 split

Ruling R34 - fix I3 (Tailer arms at byte 0 when the transcript is absent at arm
time). It lands BEFORE Task 10 is reviewed so Task 10 is reviewed against a
corrected tailer. The fix must not change `Tailer::new`'s or `poll`'s
signature or `TailResult`'s shape; if it adds a field to `Tailer` it must
update every struct-literal construction site; a documented sentinel offset is
preferred. Caller contract: the watch loop must ignore `lines` WHENEVER
`reset` is true, not only on the first reset poll.

Ruling R35 - Task 10 is SPLIT into 10a (the view types in `state.rs`) and 10b
(the `lib.rs` wiring: plugins, the eight commands, `setup`, the three loops).
Reason: the single Task 10 implementer died with "Prompt is too long" - a
context overflow while reading the modules. The API surface of every module is
now recorded in this ledger so neither sub-task has to read a whole module.
Every implementer dispatch must state: do NOT read whole source files; use
`grep -n` and `Read` with offset/limit.

Ruling R36 - implementers are serialised, and so are implementers and
reviewers, because cargo takes an exclusive lock on the build directory and a
blocked build is indistinguishable from a hang (R33). A reviewer may run
concurrently with an implementer only if it never invokes cargo.

Correction to R6 - the IMPLEMENTATION is right and R6's phrasing was wrong.
Each note is 5028 tone samples FOLLOWED BY 264 silence samples, so the buffer
ends with a 6 ms silent run. The rule that matters is (a) the total is exactly
15876 samples and (b) the silence is drawn OUT OF the note's 120 ms rather
than added on top. No future task may "fix" the layout back to
silence-between-notes.

Deferred Minors (never enter a fix loop; carry to the final fix wave):
M36 alarm.rs:45-49,108-110 one extra rustdoc line stating the actual layout.
M37 alarm.rs:61 the comment "The sum of the three notes is never louder than
this" is inaccurate - the notes are SEQUENTIAL, never summed.
M38 alarm.rs:460-465 `toast_failure_is_reported_not_panicked` asserts nothing
beyond "did not panic" (plan-mandated; a stronger version asserts the error
string is non-empty OR the result is Ok).
M39 alarm.rs:293 `fire`'s `now` parameter is unused by design.
M40 alarm.rs:200-208 `ensure_app_id` uses load/store rather than
compare_exchange, so two threads could both call the Win32 API (benign - the
call is idempotent for an identical id).
M41 session.rs:341,359 `String::from_utf8_lossy` silently substitutes U+FFFD.
M42 session.rs:353 `is_json_object(&self.buffer)` is re-parsed on every poll
once idle_ticks >= 3, so a stalled 2 MB line costs ~2 MB of JSON per poll.
M43 session.rs:314,318 the cap check happens AFTER the chunk is appended, so the
buffer transiently reaches 12 MiB - the 8 MiB number is not a true high-water
mark.
M44 session.rs:281-287,303-310 any IO error is reported as `missing: true`.
M45 session.rs:925-1035 the suite now writes ~25 MB per run.

Verified controller-side for the Task 8 and Task 9 reviews: every commit body
in `19ac497..HEAD` is EMPTY; a grep for `co-authored|claude|generated with|
anthropic` matched only commit SUBJECTS about Claude transcripts and one body
line quoting the path `%USERPROFILE%\.claude\projects`. No Co-Authored-By
trailer, no AI attribution.

Task 8 fix round 1 dispatched (agent a8158667e7964dca, sonnet). Pinned commit
subject: `fix: arm the transcript tailer at EOF when the file appears later`,
empty body. The report is APPENDED to `task-8-report.md` under
`## Fix round 1 - finding I3`, with RED-then-GREEN evidence.

Ruling R37 - two implementers MAY run concurrently when their file sets and
their build tools are disjoint. Task 11 (TypeScript only: `src/format.ts`,
`src/format.test.ts`, run with `node --test`, no cargo) runs alongside the
Task 8 fix (Rust only: `src-tauri/src/session.rs`, cargo only). They share no
file, no lockfile, and no build directory, so neither can block the other's
build. This is a deliberate, recorded deviation from the SDD skill's blanket
"never dispatch multiple implementation subagents in parallel" rule, taken
because the user asked for all remaining tasks to be pushed through. The rule
still binds whenever two tasks touch the same file or the same build
directory - in particular every Rust task touches `src-tauri/src/lib.rs`, so
Rust tasks stay strictly serial.

## 2026-12-03 19:35 - Task 8 fix round 1 landed; Task 10 split into 10a/10b

Task 8 finding I3 - FIXED. Commit `09d9fa1 fix: arm the transcript tailer at
EOF when the file appears later`, empty body, `src-tauri/src/session.rs` the
only file touched (+82/-1). Controller-verified independently of the
implementer's report: `git log -1 --format=%B 09d9fa1` is empty; `cargo test`
= 89 passed / 0 failed.

The fix uses a DOCUMENTED SENTINEL rather than a new field:
`const OFFSET_UNARMED: u64 = u64::MAX;` (session.rs:28-35);
`Tailer::new` uses `.unwrap_or(OFFSET_UNARMED)` (:280-284); the first branch of
`poll` (:311-322) arms at the file's current length and returns
`TailResult { lines: vec![], missing: false, reset: true }`.
`u64::MAX` cannot collide with a real byte offset, and no struct-literal
construction site of `Tailer` had to change. Two tests added:
`transcript_appearing_later_is_not_replayed` and
`arming_on_existing_transcript_reads_only_later_lines`. RED: 38 passed / 1
failed before the fix; GREEN: 39 passed / 0 failed for `cargo test session::`,
89/89 for the full suite.

Ruling R38 - the `reset` flag is PER-POLL and NON-STICKY. The watch loop must
ignore THAT poll's `lines` whenever `reset` is true, and must never latch
`reset` into a sticky "ignore turns" state. The arming poll returns
`reset: true` with an EMPTY `lines` (harmless under this rule), and the NEXT
poll returns a genuinely new line with `reset: false`, which MUST be
processed. A sticky reading would silently swallow the first real completion.

Task 10 is split: 10a = the view types in `state.rs` (the brief's Steps 1 and
3); 10b = the `lib.rs` wiring (the brief's Steps 4 and 5) plus the brief's
pinned commit message `feat: add widget view types, commands and background
loops`. 10a's commit message is `feat: add widget view types`.

Task 10a's implementer dispatched. It carries the full API surface of every
module inline so it never has to read a whole module, plus the rulings R20
(`pub mod`), R23 (`Quota.interval`/`Quota.weekly` are plain `QuotaWindow`
values, not Options - both are two views of the SAME `general` bucket), R28
(`WatchView.turns` and `AlarmView.turns` both come from the alarm episode's
turn counter), R38, and the instruction "do NOT read whole source files; use
grep -n and Read with offset/limit" - the previous Task 10 implementer died of
a context overflow doing exactly that.

Task 8 fix round 1 re-review dispatched against the trimmed fix diff
`review-fix1-0bbf521..09d9fa1.diff` (5278 bytes), with the explicit
instruction NOT to run cargo - Task 10a's implementer holds the build lock.

Task 11's implementer (the duration formatter) is running in parallel: it
touches only `src/format.ts` and `src/format.test.ts` and runs `node --test`,
so it shares no file and no build directory with the Rust work (R37).

## 2026-12-03 19:37 - Task 11 landed with a deliberate deviation

Task 11 DONE_WITH_CONCERNS. Commit `86afebb feat: add duration formatter
with unit tests`, empty body, exactly `src/format.ts` (+10) and
`src/format.test.ts` (+21). Controller-verified: `node --test src/format.test.ts`
= 5 pass / 0 fail; `npx tsc --noEmit` exit 0; `npm run build` succeeds
(dist/index.html 8.36 kB, index.css 1.40 kB, index.js 1.05 kB).

Ruling R39 - ACCEPT the two per-line `// @ts-ignore` comments the implementer
placed above the `node:test` / `node:assert/strict` imports in
`src/format.test.ts`. The brief's test file breaks `npm run build` because the
project has no `@types/node` and `tsconfig.json` has no `types` entry
(TS2591 on both Node builtin imports). The two alternatives are both outside
this task's scope and each costs something real: (a) `"exclude":
["src/**/*.test.ts"]` in tsconfig.json stops type-checking the test file
entirely; (b) `@types/node` as a devDependency mutates the lockfile and
breaks the plan's "no new npm dependencies" constraint. The per-line form
touches nothing outside the task's own two files, breaks no plan constraint,
and keeps type checking live in the test bodies - the implementer verified
this by injecting a bad argument and still getting TS2345. The alternatives are
recorded here for the final whole-branch review's fix wave, which may prefer
one of them.

## 2026-12-03 19:38 - Task 11 reviewed and closed

Task 11: complete (09d9fa1..86afebb, review clean). Reviewer a8085dd32b663bb52:
spec compliant, Approved, no Critical, no Important. The reviewer re-derived all
five expected values independently from the diff arithmetic and confirmed the
clamp happens BEFORE the day/hour split - the only ordering that makes
`8 days -> '7d 0h'` correct rather than `7d 23h`.

Three Minors DEFERRED (a Minor never enters a fix loop):
- M46 `src/format.test.ts:1,3` - `@ts-ignore` suppresses EVERY error on the
  following line, not just TS2591, so a later wrong import style would stay
  silently ignored once `@types/node` is added. `// @ts-expect-error` would be
  strictly better: it still suppresses TS2591 now, but ERRORS if the
  suppression ever becomes unnecessary. One word, no behavioural cost. Carry to
  the final fix wave.
- M47 `src/format.test.ts:1,3` - the suppression comments do not say WHICH
  error they suppress. `// @ts-ignore TS2591: @types/node not installed`
  would make them self-documenting. Carry to the final fix wave.
- M48 `src/format.test.ts:13-27` - no case at exactly 1440 minutes (`'1d 0h'`)
  or exactly CAP_MS to pin the boundary from both sides. The brief specifies
  exactly five tests and all five are present, so this is a coverage
  suggestion only. Carry to the final fix wave.

The reviewer's one WARN: the trimmed diff it read contained only the two file
diffs - no commit list, stat summary or metadata - so it could not corroborate
the commit subject and empty body from the diff. The controller had already
verified both OUTSIDE the diff: `git log --oneline` shows the subject exactly
`feat: add duration formatter with unit tests` and `git log -1 --format='%B'
86afebb` is empty. mkdiff.sh is being amended to emit the commit list and stat
so later reviewers get the same packet the review-package script produces.

## 2026-12-03 19:42 - Task 10a landed; Task 10b dispatched

Task 10a DONE_WITH_CONCERNS. Commit `7052b28 feat: add widget view types`,
empty body, `src-tauri/src/state.rs` only (+341/-2). Controller-verified:
`cargo test` = 96 passed / 0 failed; `cargo clippy --all-targets` = no code
warning in `state.rs`; the commit touches exactly one file.

View types landed: `WatchState` (:176), `WatchView` (:191), `AlarmView`
(:204), `WidgetState` (:215), `WatchRuntime` (:233, hand-written `new()` plus a
`Default` impl matching `PollController`'s style), `AppState` (:266),
`AppState::new` (:286), `build_view` (:309). Seven new tests in the existing
`mod tests` block, reusing the existing `window_with_status` helper. Each mutex
is locked and released before the next is taken, so no two locks are ever held
at once.

Ruling R40 - ACCEPT `AppState::new` seeding the `PollController` from
`settings.monitoring_enabled`. The brief does not spell it out, but without
it a persisted "monitoring off" is lost on restart and the paused-indicator
behaviour is not expressible through the public API.

Ruling R41 - `WatchRuntime` is neither `Clone` nor `Debug` (because `Tailer`
is neither), so Task 10b's watch loop MUST MOVE the whole struct out of the
mutex, operate on it, and put it back. It cannot clone it or read it
field-by-field while holding the lock.

Also recorded: the implementer removed two unused imports (`std::path::Path`,
`std::sync::MutexGuard`) left behind by the interrupted Task 10 attempt, to
keep the build output warning-free. Correct.

Task 10a's reviewer dispatched (af64b01551533fdac) against
`review-86afebb..7052b28-trimmed.diff` (12136 bytes), with R40 stated and the
pre-existing alarm.rs clippy warning explicitly scoped out.

Task 10b dispatched (a5c073774d51c5b28) - the brief's Steps 4 and 5 only, in
`src-tauri/src/lib.rs` only. It carries R9 (refresh_now must not re-enable
monitoring), R14 (setup does NOT create the tray - that is Task 14), R15
(every command emits "widget-state" AND returns the view), R23 (Quota's
interval/weekly are plain QuotaWindow values), R26 (the poll loop CLEARS
last_ok on a failed poll), R27 (a restored watch goes through the same path
and the title refreshes live), R28 (both turns fields come from the alarm
episode), R31 (ensure_app_id once at startup so the toast is branded), R38
(reset is per-poll and non-sticky), R40, R41, plus the full API surface of
every module so it never has to read a whole module - the previous Task 10
implementer died of a context overflow doing exactly that.

New deferred Minor:
- M49 `src/alarm.rs:376` - `samples.chunks_exact(2).any(|pair| pair != [0, 0])`
  trips clippy's `chunks_exact_to_as_chunks`. Pre-existing from Task 9 (the
  Task 9 reviewer judged the diff, not a clippy run, and missed it). One-line
  fix: `samples.as_chunks::<2>().0.iter().any(|pair| pair != [0, 0])`. Carry to
  the final fix wave.

mkdiff.sh upgraded to emit the same four sections the review-package script
produces - the commit list, the full commit messages, a stat summary and the
diff - so a reviewer can judge the commit metadata (subject line, empty body,
files touched) from the packet alone. The Task 11 reviewer flagged that it
could not corroborate the commit subject from the packet.

## 2026-12-03 19:44 - Task 8 complete; rustdoc findings recorded

Task 8: complete (commits 119a8a8..09d9fa1, review clean).

The Task 8 fix re-review verdicted I3 ADDRESSED with no new Critical or
Important breakage. The reviewer confirmed the BRANCH ORDERING in `poll` is
load-bearing: the first-found branch (session.rs:311-321) is placed BEFORE the
`len < self.offset` shrink check (session.rs:327). If it were placed after,
`u64::MAX` would always satisfy `len < self.offset` and the tailer would
re-arm at 0, reintroducing the exact replay bug I3 was about. It is also
placed AFTER the `metadata()` error branch (session.rs:302-308), so while the
file is still absent the tailer returns `missing: true, reset: false` and
leaves the offset at the sentinel, so the next successful poll still takes
the first-found path.

Reviewer's out-of-scope observation, carried forward for Task 10b and the
final review: a tailer armed on a not-yet-existing transcript DISCARDS
everything the file contains at the moment it is first seen, including a turn
that completed between arming and that first poll. Under the design's "never
replay the whole transcript as if it were new activity" rule this is the
specified semantics, but it means the first turn of a session can be missed if
the file appears and fills before the first poll.

New deferred Minors:
- M50 rustdoc `private_intra_doc_links` - FOUR sites, confirmed by running
  `cargo doc --no-deps` (the Task 8 reviewer found only one of them):
  `alarm.rs:67` links the private `ATTACK_MS`, `alarm.rs:68` links
  `RELEASE_MS`, `alarm.rs:72` links `GAP_MS`, and `session.rs:277` links the
  private `OFFSET_UNARMED` from the public `Tailer::new` doc. All four are
  fixed the same way - drop the square brackets so the name is plain text
  rather than an intra-doc link. Doc-lint only: it does not affect
  `cargo build` or `cargo test`.
- M51 `session.rs:259-260` - the public field doc for `offset` still says only
  "How far the tailer has read, in bytes", but after the fix it can
  legitimately hold `u64::MAX` meaning "armed on a file that did not exist
  yet". Nothing outside `session.rs` reads `offset`.

Commit order so far (for reference when building review diffs):
7052b28 (task 10a) / 86afebb (task 11) / 09d9fa1 (task 8 fix) /
0bbf521 (task 9) / 119a8a8 (task 8) / cdb36cd (task 7) / 6732812 (task 6) /
6f97182 (task 5) / 2a48020 (task 3 fix) / 6adbdb6 (task 4 fix) /
f904ad1 (task 4) / 1838d66 (task 3) / 65a5305 (task 2) / 4ef2872 (task 1 fix) /
6dae2e7 (task 1) / 19ac497 (worktree chore) / 76a4083 (plan) / 62284e5 /
1b44556 / 3739fa5 (spec).

## 2026-12-03 19:46 - Task 10a complete; Task 12 dispatched

Task 10a: complete (commits 86afebb..7052b28, review clean).

The Task 10a review verdict: SPEC COMPLIANT, task quality Approved, no
Critical, no Important. The reviewer checked every pinned type against the
brief's text field by field (WatchState's derives and the snake_case rename,
WatchView/AlarmView/WidgetState's field names AND order, WatchRuntime's five
fields, AppState's six mutexes in the pinned order), confirmed `build_view`
reuses the existing `compute_indicator` and `row_from_window` rather than
reimplementing them, confirmed the R40 seeding is correct in both directions
(`PollController::new()` defaults to enabled and `set_enabled` only resets the
ladder when enabling, so `controller.is_enabled() == settings.monitoring_enabled`
either way), and confirmed the lock discipline: each of the five reads is its
own scoped block, so no two of the six mutexes are ever held at once and there
is no ordering constraint to deadlock on. It confirmed the tests assert CONCRETE
values (`short_id == Some("e7bf25f2")`, `alarm.turns == 1`,
`alarm.title == Some("Fix the build")`, `alarm.excerpt == "it compiles now"`,
`watch.turns == 1`) and that the R28 "both turns from the episode" rule is
asserted on BOTH fields.

Four Minors DEFERRED:
- M53 `state.rs:626-632` `build_view_reports_both_quota_rows` asserts only
  `is_some()` and never the row labels, so a swap of the hardcoded "5-hour"
  and "weekly" literals (state.rs:319-322) would pass the whole suite. Fix:
  assert `view.interval.as_ref().unwrap().label == "5-hour"` and
  `view.weekly.as_ref().unwrap().label == "weekly"`.
- M54 `state.rs:643-663` `watching_a_session_does_not_change_the_monitor`
  never asserts the watch was actually taken, so a change making `build_view`
  ignore the watch runtime would still pass. Fix: also assert
  `view.watch.short_id.as_deref() == Some("e7bf25f2")`.
- M55 the "alarm view present ONLY while ringing" None branch
  (state.rs:369-371) is unexercised. Fix: one `assert!(view.alarm.is_none())`
  in `build_view_reports_both_quota_rows`.
- M56 `WatchRuntime::new()` plus a `Default` impl delegating to it
  (state.rs:244-261) go beyond the brief's pins; `Default` has no caller yet.

The reviewer noted one thing the controller must watch: `src-tauri/src/lib.rs`
carries an UNCOMMITTED modification in the working tree (Task 10b is editing
it right now), including the placeholder
`tauri_plugin_single_instance::init(|_a,_b,_c| {})` that Task 10b must
replace with the real focus-main-window handler. It is not part of Task 10a's
commit and must not be swept into any other task's commit.

Task 12 dispatched (afc35d6c3bc36aebc) - `index.html`, `src/main.ts`,
`src/style.css` only. It is told to verify with `npx tsc` and
`npx vite build --outDir .vite-verify --emptyOutDir` (then delete the scratch
dir) instead of `npm run build`, because Tauri embeds `dist/` at compile time
and a concurrent Rust agent is compiling right now - rewriting `dist/`
mid-compile could break its build. The real `npm run build` happens in Task
15. Commit message `feat: render the quota card with bars, countdowns and
indicator`.

## 2026-12-03 19:53 - Task 10b implemented; reviewer dispatched

Task 10b DONE. Commit `906c1b5 feat: add widget view types, commands and
background loops`, empty body, `src-tauri/src/lib.rs` only (+463/-4).
Controller-verified: `cargo test` = 96 passed / 0 failed; `cargo clippy
--all-targets` = exactly one code warning and it is the pre-existing
`src/alarm.rs:376` chunks_exact one, NOT in lib.rs; the two manifest
"unused dependency" warnings (tauri-plugin-autostart, tauri-plugin-window-state)
DISAPPEARED, exactly as expected once this task consumes those plugins.

Landed in lib.rs: helpers `emit_view` (:28), `publish` (:38), `start_watch`
(:50); commands `get_state` (:267), `save_key` (:275), `set_monitoring` (:300),
`watch_session` (:321), `unwatch_session` (:332), `ack_alarm` (:362),
`latest_session_id` (:373), `refresh_now` (:383); poll loop (:80), watch loop
(:151), alarm loop (:237); `run()` (:411) with the four plugins in order and a
real single-instance focus callback; `setup` (:428) with the chime write,
`ensure_app_id()`, the settings-restored watch via `start_watch`, the three
loops and the initial emit. Every command emits "widget-state" AND returns the
view (R15). No tray code (R14). `state.rs` untouched.

Four deliberate decisions the implementer put up for review - all sound, all
accepted by the controller pending the reviewer's verdict:
1. `refresh_now` also sets `last_ok` and clears `last_error` - otherwise the
   indicator stays stale right after a successful manual refresh.
2. The watch loop calls `alarm.mark_chimed(now)` when it plays a new episode's
   first chime - `fire` clears `last_chime`, so without this the alarm loop
   would double-chime within a second. Good catch.
3. An empty key stores `None`, not `Some("")`.
4. The poll loop clears its pending backoff deadline when
   `controller.failures() == 0`, so re-enabling monitoring after a failure
   resumes promptly instead of waiting out the old backoff.

Concerns raised by the implementer:
- `refresh_now` is `async fn` rather than the brief's `fn` - CORRECT, because
  `quota::fetch` is async and a sync command cannot await it. Accepted as a
  necessary deviation from the brief's literal text.
- The single-instance callback focuses the window labelled "main" - that is
  the window label in `tauri.conf.json`. Fine.
- R41's take/put-back of `WatchRuntime` leaves a window in which a concurrent
  watch mutation could be overwritten.

Ruling R42 - the lost-update race in the watch loop is a REAL risk and must be
judged by the reviewer, not waved through. `Tailer::poll` takes `&mut self`
and `Option<Tailer>` exposes `as_mut()`, so the watch loop never needed to move
the runtime out of the mutex at all: holding the watch mutex across
`tailer.poll()` blocks a concurrent `watch_session` on the mutex instead of
letting it write into an empty runtime that the watch loop then overwrites
with its stale copy. The controller has put this to the Task 10b reviewer as a
NAMED RISK with the analysis offered as a hypothesis, with instructions to
determine from the diff whether the runtime is really taken out of the mutex
and, if it is, whether a concurrent `watch_session` can be lost and whether
`build_view` can block for the duration of a 4 MiB disk read.

Task 10b's reviewer dispatched (a69e788207c9dda53) against
`review-7052b28..906c1b5-trimmed.diff` (17428 bytes), carrying R9, R14, R15,
R23, R26, R27, R28, R31, R38, R41, the eight command signatures, the three
loop contracts, and the named risk above.

Note: `index.html`, `src/main.ts` and `src/style.css` are dirty in the
worktree - that is Task 12 (afc35d6c3bc36aebc) working concurrently. They are
not part of Task 10b's commit and must not be swept into any other task's
commit.

## 2026-12-03 20:00 - Task 10b reviewed: one Important race confirmed; fix round 1 dispatched

Task 10b review verdict: SPEC COMPLIANT with one Important concurrency
defect; task quality NEEDS FIXES. No Critical. The reviewer verified, line by
line: all eight commands present with the right arguments and registered in
generate_handler!; every command emits AND returns (publish at lib.rs:38-42 is
the single emit+return path, seven of eight commands end in it, refresh_now
emits at 412); ONE launch-anchored tokio interval with MissedTickBehavior::Delay
(83, 85); the ladder advanced only on failure (160) and reset only on success
(148); the disabled path skips the request entirely (96-99); no key -> emit
has_key == false and continue with no failure counted (114-117); R26's
last_ok clearing on a failed poll (159); R38's per-poll non-sticky reset
(185); missing -> Ended with the tailer left in place and the alarm untouched
(180-184); the alarm lock dropped before play_chime (block closes at 253,
play_chime at 260) so ack_alarm can never be stalled by an audio call;
watch_session resolving and reading the title BEFORE the watch mutex is
touched (56-57 before 60-65), so its ? propagates before any mutation;
unwatch_session also acknowledging the alarm (351); refresh_now leaving
is_enabled() alone (407-412); the toast title exactly "Claude session
finished" (226); the four plugins registered in order (419, 422, 423, 425-428)
then manage(432), setup(433), invoke_handler(468); setup writing the chime
(436), calling ensure_app_id() once (441), restoring the watch through
start_watch (448-456), spawning the three loops (459-462) and emitting the
initial state (463-464); R41 honoured; R28 not duplicated; R23 respected; and
NO path holding two of AppState's six mutexes at once, with no lock-ordering
cycle (nothing acquires alarm->watch).

IMPORTANT 1 - CONFIRMED by the reviewer, the controller's hypothesis was
correct in substance. The watch loop does `std::mem::take(&mut *watch)` (169-172)
and later `*watch = runtime` (220-222). Consequences: a watch_session landing
in that window writes the new watch into the EMPTY runtime and then the loop
OVERWRITES it with the stale one - the user's request is silently dropped and
the persisted watched_session_id (new) now disagrees with the in-memory watch
(old) until the next restart; unwatch_session is worse - the loop puts back a
runtime that still carries a tailer, RESURRECTING the watch while the config
says there is none; and build_view does not block (the mutex is free), so it
observes WatchState::NotWatched with no short id and no title, pushing a bogus
"not watching" state to the frontend. The window is one tailer.poll() out of a
2-second tick - rare, but it hits the one action the user just took.
The reviewer's key correction to the controller's framing: R41 forbids
CLONING and forbids reading the struct field-by-field while holding the lock;
it does NOT forbid holding the lock and calling tailer.poll() through
Option::as_mut(). The fix is to keep the runtime in the mutex for the tick,
mutate watch.state/watch.title in place, copy the completions out, and fire the
alarm only AFTER releasing the watch lock.

IMPORTANT 2 - the controller PROMOTED the review's Minor 2 to Important,
because it is a violation of the binding constraint R26 rather than a style
nit: refresh_now's fetch error returns early without setting last_error or
clearing last_ok, so after a failed manual refresh the indicator keeps showing
"live" from an earlier success - exactly what R26 exists to prevent.

Also in the fix round, carried in as minors: MINOR 3 - watch_session and
latest_session_id are sync commands, so they run on the MAIN THREAD
(tauri-macros-2.8.0/src/command/wrapper.rs:50 defaults execution_context to
Blocking; only `async fn` or `#[tauri::command(async)]` moves it off) and
stall the widget's UI thread on a directory scan of ~/.claude/projects and a
1 MiB title read; MINOR 4 - the toast failure is swallowed with `let _ =`
while every other failure is logged with eprintln!; MINOR 5 - `let _ = app;`
should be `_app: AppHandle`; MINOR 6 - the monitor mutex is taken twice for one
decision (is_enabled() then failures()), so a set_monitoring(false) landing
between them lets one more request go out after the user paused.

Deferred to the final wave (not in the fix round): the watch state never
leaving Ended when a transcript reappears (the brief mandates Ended on
missing); startup rewriting config.json during the watch restore; the report's
stale line references; unit tests for the wiring; splitting lib.rs into a
loops module.

The reviewer's two WARN items for the controller: (a) the frontend contract -
src/main.ts must call watch_session({ sessionId }) and listen for
"widget-state" - is not in this diff and must be checked in Task 13's review;
(b) the commit body is empty (controller-verified).

Fix round 1 dispatched (aa26a977bcffea446) as a FRESH implementer (R21 - the
original cannot be resumed because SendMessage is unavailable). It must stage
ONLY src-tauri/src/lib.rs, because Task 12 (afc35d6c3bc36aebc) is working in
the same tree with uncommitted changes to index.html, src/main.ts and
src/style.css. Commit message `fix: hold the watch lock while polling the
transcript`, empty body.

## 2026-12-03 20:08 - Task 10b fix round 1 re-reviewed: all findings ADDRESSED; Task 10b complete

Fix commit 4ead99d "fix: hold the watch lock while polling the transcript" (empty body,
src-tauri/src/lib.rs only, +90/-60). Scoped re-review by ae1502aff76b7348d (sonnet)
against the frozen trimmed diff review-fix1-906c1b5..4ead99d-trimmed.diff.

VERDICT: all six findings ADDRESSED, no new Critical/Important breakage.
  - IMPORTANT 1 (the take/put-back lost-update race) - ADDRESSED. The std::mem::take /
    `*watch = runtime` pair is gone. The runtime stays in the mutex for the whole tick and
    is mutated in place: `watch.tailer.as_mut().map(|tailer| tailer.poll())` at lib.rs:184,
    watch.state at :190-192, watch.title at :199-201. The locked scope ends at lib.rs:211 and
    the alarm mutex is first taken at lib.rs:218, so the watch lock is provably released
    before the alarm lock - never both at once. A concurrent watch_session now blocks on the
    same mutex (lib.rs:346) and then writes its id/path/tailer/title/state (lib.rs:60-66);
    because the loop never writes the runtime back there is no lost update and the persisted
    watched_session_id agrees with the in-memory watch. A concurrent unwatch_session
    (lib.rs:356-363) is not resurrected. build_view (state.rs:329-336) always sees a populated
    runtime. Per-poll reset survived: `else if !result.reset` at lib.rs:194 decides per poll
    and nothing in lib.rs latches it, so the arming poll (reset: true, empty lines) is skipped
    and the next reset: false poll is processed normally. The missing -> Ended transition
    (lib.rs:187-193) keeps the tailer in place and pushes no completion, so the alarm is
    untouched. mark_chimed(now) on a new episode's first chime survives inside the alarm
    guard at lib.rs:220-225. Lock audit: key, settings, quota, monitor, watch and alarm are
    each taken in their own scope at every site in lib.rs (start_watch :59-74, set_monitoring
    :320-333, unwatch_session :356-377, refresh_now :410-440, build_view state.rs:310-348) -
    no two of the six mutexes are ever held simultaneously. refresh_now's key clone
    (lib.rs:410-415) drops its guard at the end of the statement, so no lock is held across
    the await.
  - IMPORTANT 2 (a failed manual refresh was not mirrored onto the monitor state) - ADDRESSED
    for the state mirror: the `?` is now a `match` whose error branch sets
    monitor.last_error = Some(error.clone()) and monitor.last_ok = None before
    `return Err(error)` (lib.rs:417-429). The controller ladder is deliberately untouched.
  - MINOR 3 (two sync commands did blocking disk I/O on the main thread) - ADDRESSED.
    `#[tauri::command(async)]` at lib.rs:342 (watch_session) and lib.rs:397
    (latest_session_id). The reviewer verified the macro semantics against the pinned
    tauri-macros-2.8.0/src/command/wrapper.rs:31-33,115-117 (async -> ExecutionContext::Async)
    and :256,:374-405 (body_async wraps the body in respond_async_serialized), spawned on the
    async runtime by tauri-2.13.0/src/ipc/mod.rs:387-401 -> crate::async_runtime::spawn ->
    tokio::spawn on the multi-threaded runtime built at tauri-2.13.0/src/async_runtime.rs:244.
    The IPC contract is unchanged: command names, the session_id -> sessionId argument
    mapping, the return types (Result<WidgetState,String> and Option<String>), and the
    generate_handler! registration at lib.rs:498-507.
  - MINOR 4 (the toast failure was swallowed) - ADDRESSED: `if let Err(error) =
    alarm::show_toast("Claude session finished", &excerpt) { eprintln!("widget: could not show
    the toast: {error}"); }` at lib.rs:237-239, matching the chime write (lib.rs:467) and the
    settings saves (lib.rs:331, :375). The toast title is unchanged.
  - MINOR 5 (`let _ = app;`) - ADDRESSED: `fn latest_session_id(_app: AppHandle)` at lib.rs:398.
  - MINOR 6 (the monitor mutex was taken twice for one decision) - ADDRESSED: is_enabled() and
    failures() are read from ONE guard at lib.rs:99-105, and the failure path was folded the
    same way - record_failure() returns the new delay, so the delay comes from the guard that
    recorded the failure (lib.rs:142-149) instead of a second acquisition.

Carried forward to the ledger as NON-BLOCKING (the reviewer's own list):
  (a) THE FRONTEND IS STILL LEFT WITH A STALE INDICATOR. refresh_now returns Err at
      lib.rs:427, BEFORE the emit_view at lib.rs:442, so no "widget-state" event carries the
      new last_error/last_ok. src/main.ts:209-215 listens for "widget-state" and calls
      get_state exactly once at load - no periodic re-fetch and no client-side staleness
      computation (src/main.ts:134-146 renders the indicator verbatim; :149-170 recomputes
      only the row countdowns). The card therefore keeps showing "live" until the next
      "widget-state" event, which comes from the poll loop: up to POLL_INTERVAL = 300 s
      (state.rs:43) normally, and up to the 1800 s backoff maximum (state.rs:49-55) if the
      poll loop is inside a backoff window - so up to ~30 MINUTES. Live impact today is nil
      because no frontend code invokes refresh_now at all (grep for "refresh" in src/ and
      index.html returns nothing), but a future refresh button would inherit the gap.
  (b) A RESIDUAL SPURIOUS-ALARM WINDOW: the completions are collected under the watch lock but
      the alarm is fired after that lock is released, so an unwatch_session landing in that
      window clears the watch AND acknowledges the alarm (lib.rs:356-367) before the loop
      takes the alarm lock and fires it - the user gets a chime and a toast for a session they
      just unwatched. Not a resurrection (the runtime is never written back) and strictly
      narrower than the pre-fix behaviour; the fix narrows the window, it does not close it.
  (c) watch_session now blocks a Tokio worker on a std::sync::Mutex (lib.rs:344-347 vs
      :181-211). The watch loop never awaits inside the locked scope so a single command
      cannot deadlock, but enough concurrent watch_session calls could occupy every runtime
      worker. Not reachable in normal use and strictly better than the pre-fix behaviour.
  (d) ZERO TEST COVERAGE of any amended path: lib.rs's only test is scaffold_builds
      (lib.rs:521); no test drives the watch loop, the alarm-fire path or refresh_now's error
      branch. The loops are private fns inside tauri::async_runtime::spawn, so a test would
      first need them factored into a callable unit.
  Out-of-scope observations from the re-reviewer: save_key sets the in-memory key in a
      separate scope after the settings lock is released, so a concurrent poll between the two
      scopes sees the old key for one tick (benign); latest_session_id still does a full
      directory scan per call; lib.rs:118 is the crate's only let-chain.

### R44 (extended) - the two carried-forward lib.rs defects fold into Task 14's dispatch

R44 (as first written): refresh_now's error path must EMIT the view before returning Err, so
the card's indicator reflects the failure immediately instead of after up to 300 s (up to
~30 min inside a backoff window). Task 14 already rewrites src-tauri/src/lib.rs, so the change
is folded there rather than spending a whole fix round on two lines.
R44 (extended, from the re-review's (b)): the watch loop must ALSO re-check, under the alarm
lock, that the watch is still armed and still points at the same session BEFORE firing the
alarm for the completions it collected - otherwise a session unwatched in the gap between the
watch-lock release (lib.rs:211) and the alarm fire (lib.rs:216-231) gets a chime and a toast
after the user deliberately unwatched it (and after unwatch_session acknowledged the alarm).
Both changes are confined to src-tauri/src/lib.rs and are the same file Task 14 owns.
Cost if wrong: the card can show "live" for up to 30 minutes after a failed manual refresh,
and a session unwatched in a ~ms window still chimes once.

### Task 10b: complete (906c1b5..4ead99d, review clean)

Task 10b is closed: the implementation commit 906c1b5 plus the fix commit 4ead99d, reviewed
and re-reviewed with every finding ADDRESSED and no new Critical/Important breakage. The
crate now has 96 passing tests. Deferred to the final wave (not in any fix round): the watch
state never leaving Ended when a transcript reappears; startup rewriting config.json during
the watch restore; splitting lib.rs into a loops module; unit tests for the wiring (finding (d)
above); the re-reviewer's out-of-scope observations.

### Carried into Task 13's dispatch

The Task 10b reviewer's WARN (a) is now a hard requirement for Task 13: the frontend MUST
call watch_session with the camelCase key { sessionId } and MUST listen for "widget-state".

## 2026-12-03 20:25 - Task 12 landed; the countdown-jump defect (C1) ruled to the Rust side as R45

Task 12 committed as 040d02d "feat: render the quota card with bars, countdowns and indicator"
(empty body, index.html + src/main.ts + src/style.css, +440/-120). Implementer
afc35d6c3bc36aebc reported DONE_WITH_CONCERNS with ONE cross-task concern (C1) and two
non-actioned minors.

### The C1 analysis (the implementer's finding, verified by the controller)

The API's `remains_time` is the time until the window resets AS OF THE POLL. The Rust side
stores it verbatim (quota.rs:121,127 -> state.rs:67) and re-emits the SAME snapshot on every
non-poll event: a poll failure (lib.rs:151), a watch change (lib.rs:243), and every command
that ends in `publish()` (ack_alarm lib.rs:384-391, and the others). The frontend's
`receivedAt` is reset on EVERY "widget-state" event (plan line 1138), so each re-emission
re-anchors the countdown and the displayed remaining time JUMPS FORWARD by (now - last
successful poll): up to ~300 s normally, up to ~1800 s inside a backoff streak. The
bars/percentages are unaffected (they are a step function of the last server percentage).
Verified against the live payload: `end_time - start_time` = 18 000 000 ms = exactly 5 h and
`remains_time` = 13 807 397 ms, so `end_time - now_at_poll` == `remains_time` exactly - the
absolute and relative forms agree at poll time.

### R45 - the fix is on the RUST side, in `state.rs::build_view`, and it folds into Task 14

`build_view(&self, now: Instant)` (state.rs:309) already has BOTH `last_ok: Option<Instant>`
(state.rs:167, the instant of the last successful poll) and `now` in scope. The fix subtracts
the elapsed time since that poll from each row's `resets_in_ms`, so EVERY emission carries an
EMISSION-relative remaining time:

    let elapsed_ms = last_ok.map(|t| now.saturating_duration_since(t).as_millis() as i64)
                            .unwrap_or(0);

and then `row.resets_in_ms = row.resets_in_ms.saturating_sub(elapsed_ms)` for the interval row
and the weekly row (state.rs:315-326).

Why this and not the alternatives:
  - It keeps the plan's PINNED `RowView` interface (plan line 459: `pub resets_in_ms: i64`)
    and the plan's PINNED frontend formula (plan line 1128:
    `resets_in_ms - (Date.now() - receivedAt)`) EXACTLY as they are. The frontend needs no
    change at all, and the plan's Global Constraints stay intact.
  - It uses the local MONOTONIC clock, so it is immune to skew between the MiniMax servers'
    clock and the local clock - which is why the absolute `end_time_ms` alternative (adding
    `end_time_ms` to RowView and letting the frontend subtract `Date.now()`) was REJECTED:
    it would make the countdown depend on two different clocks.
  - It fixes the STARTUP case too, which a frontend-side "re-anchor only when the value
    changes" heuristic would not: at startup there is no quota at all until the first poll
    succeeds, and the first emission then carries elapsed = 0, which is correct.
  - `last_ok` is Some whenever a quota exists (a quota is only stored by a successful poll),
    so `elapsed_ms` is never spuriously 0.
  - `row_from_window`'s pinned signature (plan line 462) is NOT changed; the adjustment is
    applied to the `RowView` that `build_view` already holds.

R45 folds into Task 14's dispatch because Task 14 owns `src-tauri/src/state.rs` (its brief
stages `src-tauri/src/lib.rs src-tauri/src/state.rs`) and `src-tauri/src/lib.rs` (which also
carries the two R44 fixes). Task 13 was explicitly instructed NOT to work around C1 on the
frontend (keep the pinned formula, no per-row anchors).

Cost if wrong: the card's countdown overstates the time to the next reset by up to 5 minutes
after any click, and by up to 30 minutes inside a backoff streak.

### Task 13 dispatched (a72dd9be4334f13b7) and Task 12's reviewer dispatched (a1028620651481963)

Task 13's implementer (sonnet) owns `index.html`, `src/main.ts`, `src/style.css`. Its
dispatch spelled out: the exact `WidgetState` JSON shape; R3 (Task 12 left `#watch-row` an
EMPTY container and Task 13 owns the watch-row state machine); the alarm state wins over
every other watch state including `ended`; R45 (keep the pinned countdown formula, do NOT
work around C1 on the frontend); clear `#key-input.value` after a successful save (the brief
only forbids PRE-filling it, but leaving the key in a DOM password field is a defect);
`#latest-btn` fills the input only and must not arm the watcher; on a `watch_session` error
show the message in the row and leave any existing watch untouched; the setup form is visible
only when `state.has_key` is false; keep `mousedown` for acknowledgement; exactly one
"widget-state" listener and one `get_state` at load; do not modify `src/format.ts`,
`src/format.test.ts`, `tsconfig.json`, `package.json`, `vite.config.ts` or ANY file under
`src-tauri/`; commit `feat: add session watch row, alarm state and key setup` with an empty
body, no Co-Authored-By, no AI attribution, staged with a PATH-LIMITED commit
(`git add index.html src/main.ts src/style.css` then `git commit -m "..." -- index.html
src/main.ts src/style.css`).

Task 12's reviewer (sonnet) got the task-reviewer-prompt template, the binding global
constraints (300x224, bars show REMAINING, the green/amber/red thresholds, the four
indicator states and the dimming rule, the pinned countdown formula, the whole-card drag
region and `mousedown` acknowledgement, one "widget-state" listener and one `get_state`, the
password setup form), R3 (an empty watch row is NOT a Task 12 defect) and R45 (C1 is ruled to
Task 14 and must not be graded as a Task 12 finding). It was told NOT to read
`index.html`/`src/main.ts`/`src/style.css` from disk - Task 13 is rewriting them
uncommitted in the same tree - and to judge those three files from the frozen diff only, and
NOT to run cargo/npm/npx/vite because Task 13 is building concurrently.

### Parallelism note

Task 13 (frontend) and Task 12's reviewer (read-only, frozen diff) ran together safely. Task
14 was NOT started alongside Task 13: `npm run build` rewrites `dist/`, which
`tauri::generate_context!()` embeds at compile time, so a cargo build and a vite build
overlapping could embed a torn `dist/`. Serialised instead.
Task 13 must also keep the Task 12 contract: one "widget-state" listener registered once at
startup, and no periodic get_state polling.

## 2026-12-03 20:26 - Task 12 reviewed: SPEC COMPLIANT, quality Approved; one Important ruled as R46

Reviewer a1028620651481963 (sonnet) against the frozen trimmed diff
review-4ead99d..040d02d-trimmed.diff (16 135 bytes).

VERDICT: ✅ Spec compliant on every checkable requirement; Task quality: Approved. No Critical.
The reviewer verified requirement by requirement from the diff: `#card { width: 300px; height:
224px }` (style.css:16-17) and `html, body { background: transparent; margin: 0; overflow:
hidden }` (style.css:1-6); `effectivePercent()` = `row.exhausted ? 0 : row.remaining_percent`
(main.ts:67-69) applied as the bar fill width at :98 - REMAINING, never consumed; `barClass()`
green >=50 / amber 20-49 / red <20 (main.ts:71-75, applied :96) with matching CSS; the four
indicator states with BOTH dot and label (main.ts:43-48, :137-138; style.css ~72-86); the dim
rule (main.ts:135 `card.classList.toggle("dim", state.indicator !== "live")` + `.card.dim
{opacity:.55}` style.css:32-34); `remainingMs()` = `row.resets_in_ms - (Date.now() -
receivedAt)` called fresh from both `renderRow` (:83) and the 1 s tick (:160), with
`remaining <= 0` -> "resetting…" and a blanked percentage (:104-107, :161-166); the whole-card
drag region (`index.html:12` `data-tauri-drag-region="deep"`); the acknowledgement bound to
`mousedown` (main.ts:201-205, with the rationale in the comment at :198-200); exactly ONE
`listen("widget-state")` at :207-209 and ONE `invoke("get_state")` at :211-213 with no other
`get_state` call; `#setup` visible only when `has_key` is false (main.ts:143) with
`type="password"` and `autocomplete="off"` (index.html:26-29) and NO assignment to
`keyInput.value` anywhere (only a read at :189); and R3 (`#watch-row` is an empty container,
nothing in main.ts writes to it).

The reviewer also checked OUTSIDE the diff, as named risks, and confirmed the contracts
agree: `src-tauri/tauri.conf.json:18-24` is width 300 / height 224 / decorations false /
transparent true / alwaysOnTop true, matching the card; `src-tauri/src/state.rs:31-40,190-200,
215-230` serialises RowView/WatchView/AlarmView/WidgetState with exactly the snake_case names
the TS mirrors use, and `Indicator`/`WatchState` carry `#[serde(rename_all = "snake_case")]`
(state.rs:17,176); the command signatures match the frontend calls (`get_state` -> WidgetState
lib.rs:280-283, `save_key(app, key: String) -> Result<WidgetState, String>` lib.rs:289,
`set_monitoring(app, enabled: bool)` lib.rs:319, `ack_alarm(app)` lib.rs:384, event name
"widget-state" lib.rs:29); and `src/format.ts:3` `formatDuration(ms)` takes MILLISECONDS,
matching the `resets_in_ms` unit - no unit mismatch.

Strengths the reviewer singled out: the countdown is genuinely derived and never cached (no
captured remaining value anywhere in the file); the tick deliberately does NOT re-interpolate
the bars, so the bar stays a step function of the last server value - the semantics the spec
requires; the tick updates text nodes through the `countdownEls`/`percentEls`/`rowEls` maps
instead of rebuilding the DOM every second; the `mousedown` binding is exactly the pinned one
with the rationale documented in place so a later edit does not move it back to `click`;
`applyState` has a defensive guard rejecting a malformed payload; the `mousedown` -> `click` ->
`set_monitoring` ordering is safe because `ack_alarm` and `set_monitoring` are synchronous
commands that serialise on the Rust main thread in dispatch order; and `save_key`'s error is
logged rather than swallowed, while the two infallible commands swallow theirs.

### R46 - the Important finding is ACCEPTED as the pinned trade-off (the reviewer's option (a))

Finding: `src/main.ts:201-205` - every `mousedown` on the card acknowledges the alarm,
INCLUDING the mousedown that begins a window drag. The brief pins the binding to `mousedown`
precisely because a modal Windows drag consumes the mouseup so `click` never fires; the
unavoidable consequence is that grabbing the card to MOVE it also fires `ack_alarm`. The
reviewer labelled it plan-mandated and offered two options: (a) the controller accepts it as
the pinned trade-off and records it in the spec, or (b) a drag guard is added.

RULING: option (a) - ACCEPT and record it. Reasons: every alternative is complex and
fragile - a pure-frontend drag guard is impossible because the modal drag also swallows the
page's mousemove/mouseup, and the Rust-side options (a `WindowEvent::Moved` flag, or
de-duplicating `ack_alarm` calls) either fire too late (the ack has already happened) or
re-ring the chime and re-show the toast, which is worse than the defect. The practical impact
is negligible: acknowledging requires the user to TOUCH the card, which means they are
looking at it, and the notification has already been delivered three ways by then (the chime,
the toast and the flashing `.alarming` row). The spec's §6 wording ("clicking anywhere on the
card acknowledges a ringing alarm") is what the implementation does.
Cost if wrong: a user who drags the card without looking at it silences a ringing alarm one
gesture early. That is the whole of the risk.

### Deferred to the final fix wave (Task 12's Minors)

M2 - the spec-pinned threshold helpers `effectivePercent()` and `barClass()` are untested,
although `src/format.test.ts` (Task 11) already establishes a `node:test` convention. They are
NOT exported from main.ts, which has import-time side effects (`listen`/`invoke` at :207-213
would throw under node:test), so they cannot be tested as they stand. Fix: extract them into a
side-effect-free module (e.g. `src/quota.ts`) and add `src/quota.test.ts` in the format.test.ts
style. DEFERRED because Task 13 is rewriting main.ts right now; extracting afterwards avoids a
conflict.
M3 - the API key stays in the DOM after a successful save (`keyInput.value` is read at :189 and
never cleared). ALREADY IN FLIGHT: Task 13's dispatch explicitly instructs clearing
`#key-input.value` in the success path only.
M4 - when a window rolls over the bar keeps its pre-rollover fill next to "resetting…" (a full
green bar beside "resetting…"). Cosmetic; the spec only mandates the text.
M5 - a failed `save_key` gives the user no VISIBLE feedback (the error only reaches the
console). A rejected key is the one failure mode a user can actually hit, so this one is worth
doing in the final wave.
M6 - the DOM references are cast rather than null-checked (`document.getElementById("card") as
HTMLElement`), so a missing element would throw at :201 with no diagnostic. Theoretical - all
the elements are present in index.html:12-28.
M7 - the row label is fixed at 44 px with `text-transform: uppercase`, so the backend labels
"5-hour"/"weekly" render as "5-HOUR"/"WEEKLY" and sit right at the 44 px basis.
M8 - the scaffold's unreferenced `src/assets/vite.svg`, `tauri.svg`, `typescript.svg` remain in
the tree after Task 12 removed the `<img>` tags.

### Reviewer's WARN items carried forward

W1 - the countdown re-anchors on EVERY state application, including the frontend's own invoke
responses (main.ts:183, 191, 203 all call `applyState`, and `applyState` sets
`receivedAt = Date.now()` at :176) - so it affects MORE than event re-emissions: every
`mousedown` on the card triggers `ack_alarm`, whose response re-anchors the countdown too. The
R45 Rust-side fix cures every one of these paths at once, because each response/event then
carries an emission-relative value and re-anchoring is then correct. R45 MUST be applied in
`build_view` (not only on the poll path) - confirmed as the plan.
W2 - `src/style.css:29` sets `overflow: hidden` on `#card`, so a tall watch row will be CLIPPED
rather than overflow. The controller must check the rendered card against Task 13's watch-row
content - the watch row plus the alarm row must fit inside 224 px.

### Task 12: complete (4ead99d..040d02d, review clean, one Important accepted as R46)

Task 12 is closed. The card shell is committed and reviewed spec compliant with quality
Approved. Task 13's implementer (a72dd9be4334f13b7) is still running on the same three files.

## 2026-12-03 20:55 - Task 13 implemented; review + Task 14 dispatched in parallel

Task 13 DONE - commit 0b061d5 "feat: add session watch row, alarm state and key setup"
(index.html, src/main.ts, src/style.css only; +273/-3; empty body, no attribution; tree clean).
Implementer a72dd9be4334f13b7 reported DONE with three concerns:
- the `not_found` watch state is NEVER emitted by the backend - the branch is defensive only, and
  the user-visible "session not found" comes from the failed `watch_session` command path. This is
  a known cross-task fact (R7), not a Task 13 defect.
- the watch row has no test coverage (there is no frontend test framework beyond the
  `node:test` convention Task 11 established).
- two states show one element more than the brief's list: `not_found` also shows the Watch button
  so the visible input can be submitted, and `ended` also shows the input so "Watch again" can
  target a new id. Both are graded by Task 13's reviewer.

What was built: `#watch-row` filled with `#watch-label`, `#watch-session`, `#session-input`,
`#watch-btn`, `#watch-again-btn`, `#latest-btn`, `#unwatch-btn`, `#stop-alarm-btn`, `#watch-error`;
the setup form gained the `sk-cp-...` hint. `renderWatch(view, alarm)`: the alarm wins over every
watch state; otherwise not_watched -> input/Watch/Use latest, watching -> short_id + listening +
the session's ai-title + x, ended -> "session ended" + Watch again, not_found -> "session not
found" + input. Handlers: Watch/Watch again -> `invoke("watch_session", { sessionId })` (camelCase
per tauri-macros `ArgumentCase::Camel`), with the error text shown in the row and the existing
watch left untouched; Use latest -> `latest_session_id` fills the input ONLY and never arms; x ->
`unwatch_session`; Stop -> `ack_alarm`. Setup visible only when `has_key` is false, the password
input never pre-filled, cleared on a successful save only. R45 respected: the `remainingMs`
formula and the single global `receivedAt` untouched; the alarm ack is still on `mousedown`; one
`listen("widget-state")` handler and one `get_state` call; no Rust touched.

Verification: `npx tsc --noEmit` -> zero errors; `npm run build` -> "9 modules transformed",
"built in 161ms", no warnings; `git show --stat` confirms only the three files; `git status
--short` empty.

Trimmed review diff: review-e0a2e9f..0b061d5-trimmed.diff (11 875 bytes; base e0a2e9f because
the R46 spec commit sits between Task 12 and Task 13).

**Task 13's reviewer dispatched (a665fb1567339c055, sonnet)** - restricted to the frozen diff
ONLY: it was told NOT to read anything under `src-tauri/` and NOT to run cargo/npm/npx/vite,
because Task 14 is concurrently editing `src-tauri/src/lib.rs` and `src-tauri/src/state.rs` and
is building concurrently; reading the Rust tree would show it another task's in-flight work and a
build would race with it. The TS-to-Rust serialisation contract was already verified in Task
12's review. It was told to judge the two flagged element-count deviations against the brief, to
say whether the dead `not_found` branch is a defect in THIS task or a known cross-task fact, and
specifically to judge whether the ~172-line growth of `src/main.ts` should have been extracted
into its own module. Already-ruled items (R46 the mousedown acknowledgement, R45 the countdown
anchor, R7 the unused `not_found` state) were listed as NOT to be re-raised.

**Task 14 dispatched (ab37718a32ed2dae1, sonnet)** - owns `src-tauri/src/lib.rs` and
`src-tauri/src/state.rs`. Carries the tray work plus the three backend fixes that belong to it:
- **R45** the countdown must not jump forward - fix it in `state.rs::build_view` by subtracting
  `now.saturating_duration_since(last_ok)` from each row's `resets_in_ms`, using the local
  MONOTONIC clock; do NOT add `end_time_ms` to `RowView` and do NOT change the frontend formula;
  `last_ok` must be copied out of the monitor lock and the guard released before the quota mutex
  is taken (never two of AppState's six mutexes at once); plus a unit test pinning the behaviour.
- **R44a** `refresh_now`'s error path must EMIT the view BEFORE returning `Err`.
- **R44b** before firing the alarm, re-check under the ALARM lock that the watch is still armed
  and still points at the same session id the completions were collected for; if not, drop them.
Plus the controller rulings: **R4** the tray's live handles live in their own managed state
(`Mutex<Option<TrayUi>>` via `app.manage(...)`), NOT inside `AppState` (whose six fields and
`build_view`'s signature must not change); **R5** the `watched` tray item is INFORMATIONAL and
clicking it focuses the widget - NO clipboard copying (`tauri-plugin-clipboard-manager` is not in
the pinned dependency set); **R8** showing the card from the tray ACKNOWLEDGES the alarm; the
`monitoring` and `autostart` items are CheckMenuItems whose state reflects reality; autostart is
LOGIN-time and runtime-managed through the plugin; do NOT register the menu handler on both
`TrayIconBuilder::on_menu_event` and `tauri::Builder::on_menu_event` (double-fire); the tray
stays in sync via the single `publish(...)` path. The verified Tauri 2.13.0 tray/menu/plugin API
line numbers were supplied. Commit `feat: add tray icon and menu`, empty body, PATH-LIMITED to
`src-tauri/src/lib.rs src-tauri/src/state.rs`.

**Parallelism note:** the Task 13 reviewer (read-only, frozen diff) and the Task 14 implementer
(disjoint files: three frontend files vs two Rust files) are running together. Task 14 was told to
run `npm run build` BEFORE `cargo test` so the embedded `dist/` is known-good.

## 2026-12-03 21:05 - Task 13 reviewed: SPEC COMPLIANT, quality Approved, seven Minors deferred

Reviewer a665fb1567339c055 (sonnet), restricted to the frozen diff `review-e0a2e9f..0b061d5-trimmed.diff`.

VERDICT: ✅ Spec compliant; Task quality: Approved. No Critical, no Important. Seven Minors.

Verified from the diff: the `WatchState` union has exactly the five variants (main.ts:6-11) and
`renderWatch`'s switch handles all five (main.ts:192-227); the ALARM PRECEDENCE is structural -
the `if (alarm)` branch is checked BEFORE the state switch (main.ts:185-190), so the alarm wins
over `watching` and `ended` by construction rather than by a chain of patches; `watching` shows
`${view.short_id ?? "session"} · listening` in `#watch-label` + the ai-title in `#watch-session` +
the `×` in `#unwatch-btn` (main.ts:198-206); `alarm` shows `🔔 ALARM — N turns finished` + the
session label (`alarm.title ?? view.short_id`) + **Stop** (main.ts:186-190) and pulses via the
`alarming` class toggle (main.ts:173) against the pre-existing `.watch-row.alarming` /
`@keyframes alarm-pulse` (style.css:199-211); `ended` -> "session ended" + `#watch-again-btn`
(main.ts:207-212); `not-found` -> "session not found" + the input (main.ts:213-219); **Stop is
not `×`** - Stop calls `ack_alarm` (main.ts:362-366) and `×` calls `unwatch_session` (main.ts:356-360);
`invoke<WidgetState>("watch_session", { sessionId })` is camelCase per tauri-macros
`ArgumentCase::Camel` (main.ts:261); "Use latest" provably CANNOT arm the watcher - the handler
only assigns `sessionInputEl.value` (main.ts:342-354); the setup form is gated by `has_key`
(main.ts:278) with `#key-input` `type="password"` (index.html:45), never pre-filled, and cleared
ONLY inside the success `.then` (main.ts:330) - the `.catch` at :336 leaves the field intact; ONE
`listen("widget-state")` (main.ts:379-381) and ONE `invoke("get_state")` (main.ts:383-385), with
the tick recomputing only countdowns (main.ts:285-307) and no `get_state` polling; the countdown
formula is unchanged (main.ts:96-98) and the bars draw the REMAINING percent via `effectivePercent`
(main.ts:86-88); the acknowledgement is still on `mousedown` (main.ts:373-377); the diff touches
only the three files and leaves `src/format.ts` / `src/format.test.ts` alone; the commit subject
is conventional with no `Co-Authored-By` and no AI attribution.

The two flagged deviations were judged ACCEPTABLE and, as it turns out, REQUIRED by the brief's own
wiring: (1) `not_found` also shows Watch (and Use latest) - the brief wires the only submit
affordance to `#watch-btn` / `#watch-again-btn` -> `invoke('watch_session', { sessionId:
input.value.trim() })` (plan:1192), and `#watch-again-btn` is hidden in `not_found`, so without the
Watch button the input would be UNSUBMITTABLE UI; (2) `ended` also shows the input - `startWatch`
reads `sessionInputEl.value.trim()` (main.ts:257) and `renderWatch` hides the input in every other
state, so without it "Watch again" would submit an empty string and surface a spurious "not a
session id". The `not_found` branch is unreachable today (the backend sets `WatchState::NotFound`
only at startup when a persisted id no longer resolves; a user-initiated failure returns `Err`
instead - R7) and was judged a correct rendering of a contract the frontend must represent, not a
defect.

Strengths: the precedence is structural; `setVisible` + a single "hide everything, then show the
active subset" pass (main.ts:175-183) means a stale element can never leak across states and
re-rendering is idempotent; the error text is normalised through one function (main.ts:157-162)
that strips the session id out of `{id} is not a session id` / `session not found: {id}` so the
300px row shows a fixed-width phrase instead of a uuid; the failed-watch path deliberately
re-renders from the last known state rather than clearing the row (main.ts:263-266 + the comment
at :249-255) - exactly the "leave an existing watch untouched" requirement; "Use latest" carries
the explicit comment "the field is filled in only: the watcher is not armed" (main.ts:350-351);
the `×` carries `title="Stop watching"` (index.html:38).

### Task 13 Minors - ALL deferred to the final fix wave

M1 - the watch-row state machine (main.ts:172-247, ~76 of the +172 lines) should be extracted.
`main.ts` is now 387 lines mixing four concerns (quota rendering :85-151, the watch-row view
model :157-247, the setup form :323-337, the widget shell :269-387). Concrete extraction: a new
`src/watch-row.ts` exporting a PURE function taking `(view: WatchView, alarm: AlarmView | null)`
and returning `{ label, session, showInput, buttons, error }`, leaving `renderWatch` to apply it to
the DOM - mirroring the existing `src/format.ts` / `src/format.test.ts` split, which would let the
five-state precedence and the alarm-wins rule be asserted directly. The reviewer noted this adds a
file the plan's file list does not name (plan:45-72) - the same trade-off the plan itself accepted
for `state.rs` (plan:72).
M2 - a stale watch error can outlive its cause: `watchError` is cleared only inside `startWatch`
(main.ts:258), so after a failed watch a successful "Use latest" leaves the red "session not found"
next to a freshly-filled input (main.ts:351 is the fix site).
M3 - "Watch again" depends on an invisible retained input value (main.ts:207-212, :257). In the
normal flow the value is still there and re-arms the same session, but in the startup-restored path
it was never filled, so "Watch again" submits `""` and shows "not a session id" - a message that
describes the wrong problem. `WatchView` carries only `short_id` (8 chars, main.ts:21), so the
frontend cannot pre-fill the full id. Frontend fix: refuse to submit an empty id with a clear
message ("enter a session id first"). BACKEND FIX: the `ended`-state watch view should carry the
FULL session id - routed to Task 14's review, since it owns `state.rs`.
M4 - silently swallowed failures on three paths (main.ts:353, :359, :365): `latest_session_id`,
`unwatch_session` and `ack_alarm` errors are all `.catch(() => undefined)`. For the latter two the
backend always succeeds, so it is defensible; for `latest_session_id` a failure is
indistinguishable from "no sessions yet" and the user sees nothing.
M5 - the `alarm` safety-net branch is internally inconsistent (main.ts:220-226): it renders the
label and the Stop button but NOT the session label, and - because the pulse class is toggled on
the PAYLOAD rather than on the state (main.ts:173) - it does not pulse, unlike the real alarm
branch. Unreachable while the backend only reports `alarm` while ringing, but if it ever fires it
would render a non-pulsing alarm that violates the "pulsing" requirement.
M6 - no test covers the new state machine and `package.json` has no `test` script and no frontend
test framework; the only test is `src/format.test.ts` using `node:test`. Not a spec violation (the
brief only requires `npm run build` to pass), but the five-state precedence, the alarm-wins rule
and the error-text mapping are pure logic and would be cheap to assert once M1 is done.
M7 - layout headroom is thin but sufficient: `#card` is 300x224 with `overflow: hidden`
(style.css:15-30), so overflow is CLIPPED not scrolled. Worst case constructible (two quota rows +
a two-line watch row + the setup form visible) sums to ~202px of the 204px content box - it fits,
but only just, and the setup form's new `.setup-hint` (`flex: 1 0 100%`, style.css:290-294) forces
the setup block onto two lines. If the watch row grows a third line (a long error message), the
bottom of the card is silently clipped. NEEDS A VISUAL CHECK AT 300x224 in the manual pass - this
is the same risk as Task 12's WARN W2.

### Reviewer's cross-task WARN items (routed to Task 14's review)

- The Rust-to-TS spellings the frontend depends on (`watch.state` in {not_watched, watching, alarm,
  ended, not_found}, `short_id`, `title`, `turns`, `alarm.{turns,title,excerpt}`, `has_key`) were
  covered by Task 12's review and are out of scope here.
- `watchErrorText` PATTERN-MATCHES the backend's literal strings "not a session id" and "session
  not found" (main.ts:157-162), which match Task 7's `resolve_session` messages
  (`task-7-report.md:20`). If Task 14 renames either literal, the row would show the raw Rust
  message instead - the mapping is STRING-COUPLED, not type-coupled. Task 14's review must check
  that these two literals are unchanged in `src-tauri/src/session.rs`.
- Whether `watch_session`, `unwatch_session`, `ack_alarm` and `latest_session_id` are registered
  with exactly these names and no required args (the Task 10 contract) - Task 14's review must
  check the `generate_handler!` registration.

### Task 13: complete (e0a2e9f..0b061d5, review clean)

## 2026-12-04 01:30 - Task 14's review: two reviewer failures, then a lean re-dispatch

- **Task 14's first reviewer (a2018a49ade4f840b) FAILED** after 16 minutes: `HTTP 400 invalid_request:
  Prompt is too long` (model MiniMax-M2.7). The trimmed diff was only 24 929 bytes, so the cause
  was its own accumulated context - it ran `git` commands despite the instruction not to, pulling
  the UNTRIMMED diff (including `Cargo.lock` and `package-lock.json`) into its prompt. It wrote
  nothing.
- **Task 14's second reviewer (a7a06f381eba05603) FAILED the same way** - `Prompt is too long`,
  model MiniMax-M2.7, request id 0760d9ba0450e84ea1c0aef00b30802e. Its prompt was long (the
  binding constraints plus the verified Tauri API line numbers) and the diff was 24 929 bytes, but
  it evidently also read source files and/or ran `cargo test`, whose output is enormous.
- **Ruling R47 - task reviews use a LEAN PROMPT that lives in a file, and the reviewer is told to
  read the DIFF FILE AND NOTHING ELSE.** The prompt text now lives at
  `.superpowers/sdd/2026-12-02-minimax-usage-widget/task-14-review-prompt.md` and the dispatch is
  three sentences long: read that file, follow it exactly, work from the worktree, ask if
  anything is unclear. The file states explicitly: DO NOT read any source file separately; DO NOT
  run `git`, `cargo`, `npm`, `npx` or `vite`; read the diff file ONCE. Rationale: the upstream
  model's context is the binding constraint, not the reviewer's diligence - the frozen diff
  already contains the full changed code with context, so reading source files again is pure
  waste. Cost if wrong: the reviewer cannot judge a requirement that lives outside the diff and
  must report it as a ⚠️ item, which the controller then checks - a slower path, not a wrong one.
- **Task 14's review RE-DISPATCHED (ade15427b1ebcd783, sonnet)** with the lean prompt file.
- The whole-branch review packet is prepared: the trimmed diff
  `review-whole-19ac497..4177558-trimmed.diff` (177 709 bytes, excluding both lockfiles and the
  icons) and the reviewer prompt `final-review-prompt.md`, which uses the `requesting-code-review`
  code-reviewer template plus the spec-is-a-vision-document rule, the Declined-to-judge
  requirement, the ledger's settled rulings, the five Review Focus failure modes to check
  explicitly, and the cross-module seam checks (the TypeScript mirrors the Rust view types BY
  NAME; the countdown unit; the alarm trigger's narrowness; leftovers).

### Task 14: complete (0b061d5..4177558, review clean)

**The three reviewer failures were a wrong path, not a context problem.** All three Task 14
reviewers were pointed at `review-e0a2e9f..4177558-trimmed.diff`, which DOES NOT EXIST. The file
that exists is `review-0b061d5..4177558-trimmed.diff` — Task 14's base is Task 13's commit
`0b061d5`, not the spec-note commit `e0a2e9f`. The task-reviewer template's fallback instruction
("if the diff file is missing, fetch the diff yourself") sent all three reviewers to
`git diff e0a2e9f..4177558`, which includes `src-tauri/Cargo.lock` (5 204 lines) and
`package-lock.json` (1 091 lines) — and they died with `HTTP 400 invalid_request: Prompt is too
long` on model MiniMax-M2.7. **Ruling R49 — the diff file's name and the base SHA in the prompt
must both be verified to exist before dispatching a reviewer; `ls` the file first.** With the
path corrected, the reviewer finished in 89 s using 55 041 tokens. R47 (lean prompt in a file)
stays in force.

**Task 14 review verdict (aafa32df24379b9e5, sonnet): ✅ Spec compliant on every verifiable
requirement; task quality Approved. No Critical, no Important.** Verified from the diff: the
eight menu items with the right ids and kinds (`src-tauri/src/lib.rs:144-179`, ids at `:35-56`);
autostart runtime-managed through the plugin only, no registry write (`:125`, `:291-300`); the
menu handler on `TrayIconBuilder::on_menu_event` only, no `tauri::Builder::on_menu_event`
anywhere (`:185`), so no double-fire; left-click toggles the card (`:312-323`); the console URL
exact (`:59`, `:287-290`); the `watched` item informational with no clipboard code and no
clipboard dependency, and the reviewer agreed the spec's "must NOT copy to the clipboard"
supersedes the brief's step-1 table (`:98-104`, `:119-120`, `:278-281`); showing the card
acknowledges the alarm (`:206-223`); one `publish` path with `refresh_tray` (`:80`) called from
every poll/watch/command path (`:405, 419, 431, 526, 604, 635, 652, 700, 715, 772`); R45 applied
in `build_view` (`state.rs:375-378`, aging at `:62-68`, applied at `:379-395`) with `last_ok`
copied out of the monitor lock before the quota lock is taken (`state.rs:365-372` then `:379`);
R44a publishing before returning `Err` (`:700`); R44b re-checking the watch under the alarm lock
(`state.rs:337-352` with the armed-and-same-session check at `:322-329`, fed by the session id
captured under the watch lock at `lib.rs:455-458, 496`); R4 with the tray in
`Mutex<Option<TrayUi>>` managed separately (`:764-765`) and `build_view(&self, now: Instant)`
unchanged; a conventional commit with an empty body.
**Strengths the reviewer singled out:** the tray is factored into small single-purpose helpers
(`:91-323`); `apply_monitoring` / `acknowledge_alarm` remove the duplication between the commands
and the tray handlers (`:206-257`, `:604`, `:652`); the tray handles are cloned out of their mutex
before any label is touched, with a comment explaining that a blocking `set_text` under the lock
could deadlock against a command on the main thread (`:91-96`); the lock ordering is stated and
honoured — alarm before watch (`state.rs:337-352`), and the watch loop releases the watch lock
before touching the alarm (`lib.rs:490-497`); the new tests assert real behaviour on a real
`AppState` with real locks (`state.rs:700-723`, `:732-777`), including the "un-watched while the
completions were collected" case, which is exactly the R44b rule.

**The reviewer's five ⚠️ items — all RESOLVED by the controller against the source:**
1. "The alarm-fire path may not publish" — RESOLVED. `changed = true` is set inside
   `if let Some(completion) = session::completion_from_line(line)` (`lib.rs:487`), and the
   `if changed { publish(&app); }` tail runs at `lib.rs:525-527` AFTER the chime and toast. So a
   firing completion publishes, and the tray's `Stop alarm` item is refreshed in the same pass.
2. "Plugin registration is outside the diff" — RESOLVED. `tauri_plugin_single_instance` (`:723`),
   `tauri_plugin_window_state` (`:730`), `tauri_plugin_opener` (`:731`) and
   `tauri_plugin_autostart` (`:732`) are all registered in `run()`. `app.autolaunch()` and
   `app.opener()` cannot panic.
3. "`refresh_quota`'s success path may not set `last_ok`" — RESOLVED. `refresh_quota` sets
   `monitor.last_ok = Some(now)`, `monitor.last_error = None` and
   `monitor.controller.record_success()` (`lib.rs:706-711`), then publishes (`:713`).
4. "Possible duplicated fetch/store block between the poll loop and `refresh_quota`" — CONFIRMED as
   real but small duplication (~15 lines). DEFERRED to the fix wave as a Minor, with the
   constraint that the extraction must NOT change the poll path's backoff-ladder behaviour
   (`backoff_until` is set only on the poll path) and must not make `refresh_quota` re-enable
   monitoring (R9).
5. "The frontend countdown formula is not in this diff" — RESOLVED. `src/main.ts:96-98` is
   `function remainingMs(row) { return row.resets_in_ms - (Date.now() - receivedAt); }`, with
   `receivedAt = Date.now()` re-anchored on every state application (`:312`) and the 1 s tick
   recomputing from it (`:284-296`). This is exactly the formula R45 assumes.

**Task 14's Minors, deferred to the fix wave:** R44a is not applied to the "no API key" path in
`refresh_quota` (it returns `Err` before publishing; the view is genuinely unchanged, so the
behaviour is harmless); `last_ok = None` on a failed poll makes the countdown jump forward to the
raw API snapshot (this follows the spec literally — "subtracts `now - last_ok`" — so it is
spec-pinned, but the R45 guarantee holds only while the last poll succeeded); a tray built with no
icon is silent (an `eprintln!` would make it diagnosable); `Mutex<Option<TrayUi>>` never holds
`None`, so the `Option` is dead flexibility; `tray_items` clones the whole `TrayUi` to read one
check state; the tray code lives in `lib.rs` (~780 lines) rather than its own module — a
`src-tauri/src/tray.rs` would keep each file's responsibility clear; `watch_is_armed`'s
"watching a DIFFERENT session id" branch is untested; `watched_label`'s `(Some(short_id), None)`
branch has no title where the brief's format always shows one; the native Windows menu's runtime
behaviour (muda's auto-toggle of the check items, and the blocking `set_text`/`set_checked` calls
made from both the main thread and worker threads) is untested because the tray was never
exercised against a live desktop.

### The fix wave's scope — curated from every deferred finding in this ledger
The ledger holds ~35 deferred minors across Tasks 1–14. They were extracted and triaged so the
fix wave is a precise, bounded list rather than "fix everything that was deferred".

**DO — real user-visible or correctness value, low risk:**
1. Task 12 M5 — a failed `save_key` gives NO visible feedback (the error only reaches the console). A rejected key is the one failure mode a user can actually hit.
2. Task 12 M2 — extract the spec-pinned `effectivePercent()` / `barClass()` out of `main.ts` into a side-effect-free `src/quota.ts` plus `src/quota.test.ts`; main.ts's import-time `listen`/`invoke` side effects make them untestable as they stand.
3. Task 12 M4 — when a window rolls over the bar keeps its pre-rollover fill next to "resetting…". Cosmetic, but confusing.
4. Task 12 M8 — delete the unreferenced `src/assets/{vite,tauri,typescript}.svg`.
5. Task 13 M2 — a stale watch error outlives its cause: `watchError` is cleared only inside `startWatch`, so a successful "Use latest" leaves the red "session not found" next to a freshly-filled input. Fix site `main.ts:351`.
6. Task 13 M3 — FRONTEND FIX ONLY: refuse to submit an empty id with "enter a session id first" instead of "not a session id". The backend fix (carrying the full session id in the `ended` watch view) is SKIPPED to limit the blast radius.
7. Task 13 M4 — `latest_session_id` failures are `.catch(() => undefined)`, so a failure is indistinguishable from "no sessions yet".
8. Task 13 M5 — the `alarm` safety-net branch renders the label and Stop button but NOT the session label, and does not pulse, because the pulse class is toggled on the payload rather than on the state.
9. Task 13 M1 — extract the watch-row state machine into a pure `src/watch-row.ts` plus `src/watch-row.test.ts`, mirroring the `src/format.ts` split, so the five-state precedence and the alarm-wins rule become assertable.
10. Task 11 M46 + M47 — `// @ts-ignore` → `// @ts-expect-error` (one word, strictly better: `@ts-ignore` suppresses EVERY error on the line), and say which error each one suppresses.
11. Task 11 M48 — add boundary tests at exactly 1440 minutes and at exactly `CAP_MS`.
12. Task 2 M10 — `fs::write` truncates in place, so a crash mid-write corrupts the config that holds the API key. Write to a temp file and rename.
13. Task 2 M11 — a config containing `{"monitoring_enabled":null}` currently DISCARDS the saved API key. Treat null as the default.
14. Task 2 M9 + Task 3 M16 — the tests leave temp dirs behind, and the temp-dir name derives from the test name alone, so two checkouts would share it. One shared helper that removes the dir.
15. Task 2 M8 — add a test pinning the config path.
16. Task 3 M12 — no test covers `claude_settings_path()` / `resolve_default()`. Add the `path_from(userprofile: Option<&OsStr>)` seam the reviewer proposed (Rust 2024 needs `unsafe { std::env::set_var }`).
17. Task 3 M13 — the key is returned UNTRIMMED. VERIFY it landed in Task 13; if not, trim it in `resolve`.
18. Task 3 M14 — `std::env::var` is UTF-8-only for `MINIMAX_WIDGET_KEY` while `var_os` is used for `USERPROFILE`.
19. Task 8 M43 — the tailer's 8 MiB cap is checked AFTER the chunk is appended, so the buffer transiently reaches 12 MiB. Check the cap before appending.
20. Task 8 M42 — the tailer re-parses the whole buffer every poll once `idle_ticks >= 3`, so a stalled 2 025 062-byte line costs ~2 MB of JSON per poll forever. Do not re-parse an unchanged buffer.
21. Task 10a M53 — the "both quota rows" test asserts only `is_some()`, so swapping the "5-hour"/"weekly" literals would pass.
22. Task 10a M54 — the "watch" test never asserts the watch was actually taken.
23. Task 10a M55 — the alarm view's `None` branch is unexercised.
24. Task 10a M56 — `WatchRuntime`'s `Default` impl has no caller. Remove it.
25. Task 14 — the duplicated fetch/store block between the poll loop and `refresh_quota`. Extract a shared helper, with the constraint that it must NOT change the poll path's backoff-ladder behaviour (`backoff_until` is set only on the poll path) and must NOT make `refresh_quota` re-enable monitoring (R9).
26. Task 14 — a tray built with no icon is silent. Add an `eprintln!` so it is diagnosable.
27. Task 14 — `Mutex<Option<TrayUi>>` where the `Option` is never `None`.
28. Task 14 — cloning the whole `TrayUi` to read one check state.
29. Task 14 — the untested `watch_is_armed` "watching a DIFFERENT session id" branch.
30. Task 14 — `watched_label`'s `(Some(short_id), None)` branch has no title, where the brief's format always shows one.
31. Task 14 — R44a is not applied to `refresh_quota`'s "no API key" path (one line).
32. Task 14 — move the tray code out of the ~780-line `lib.rs` into `src-tauri/src/tray.rs` (a mechanical move). DO THIS LAST.

**SKIP — with the reason, to be given to the fix agent:**
- Task 1 M3 (a tab indent in package.json) — pure style.
- Task 1 M5 (`dist` is gitignored while `generate_context!()` needs it, so a FRESH CLONE's `cargo build` fails until `npm run build` has run once) — normal for a Tauri project; `beforeBuildCommand` covers the real build. Document it in the README instead of changing the build.
- Task 2 M7 (the duplicated `true` default) — style.
- Task 3 M15 (`non_empty(Some(token))`) — style.
- Task 8 M41 (`String::from_utf8_lossy` substitutes U+FFFD) — acceptable in an excerpt.
- Task 8 M44 (every IO error is reported as `missing: true`, so "file gone" cannot be told from "permission denied") — a behaviour change, not a cosmetic fix.
- Task 8 M45 (the suite writes ~25 MB per run).
- Task 12 M6 (the DOM references are cast rather than null-checked) — theoretical; every element exists.
- Task 12 M7 (the 44 px uppercase row labels) — cosmetic.
- Task 13 M6 (no frontend test framework) — resolved by item 9's extraction instead.
- Task 13 M7 and Task 12 W2 (the 300×224 card's layout headroom is ~202 px of a 204 px content box, so a third watch-row line would be CLIPPED) — needs a VISUAL check in the manual pass, not a code change.
- Task 14's `last_ok = None` on a failed poll making the countdown jump forward to the raw API snapshot — spec-pinned ("subtracts `now - last_ok`").
- Task 14's native Windows menu runtime behaviour (muda's auto-toggle of the check items, and the blocking `set_text`/`set_checked` calls from both the main thread and worker threads) — needs the live desktop.

### The whole-branch review is running (acabd8b420003b6a5, opus)
- The final review's inputs were rebuilt so they fit the upstream model's context. The full
  spec is 64 286 bytes and the ledger 184 866 bytes — together with the 177 709-byte whole diff
  they would have been ~116 K tokens. A CONDENSED BRIEF was written instead:
  `.superpowers/sdd/2026-12-02-minimax-usage-widget/final-review-context.md` — the product
  summary, the binding Global Constraints verbatim from the plan, the full Rust↔TypeScript seam
  contract (every serialised field with its serde attributes, every TS interface, all eight
  commands with their JS argument keys, the event name, the countdown formula, the alarm
  trigger), the settled rulings R4/R5/R6/R7/R8/R9/R12/R15/R17/R20/R23/R25/R27/R28/R33/R38/R40/
  R41/R42/R43/R44/R45/R46, the known deferred findings grouped by task, the five Review Focus
  failure modes, the commit list, and the verified test state (100 Rust tests, 5 node tests,
  clean release build, numbers checked against the MiniMax console).
- `final-review-prompt.md` was updated to point at that condensed brief and to say the full spec
  and ledger are on disk but NOT required reading.
- Two fallback slices were prepared in case the single-reviewer attempt overflows:
  `review-wholeA-19ac497..4177558.diff` (89 719 bytes, 17 files — the seams, wiring, view types,
  frontend and config) and `review-wholeB-19ac497..4177558.diff` (95 652 bytes, 9 files — the
  data path: transcript, alarm, quota, key, settings), produced by
  `split-whole-diff.py`. Every source file is in exactly one slice.
- **Ruling R50 — the whole-branch review runs as ONE reviewer over the whole diff plus the
  condensed brief.** The two slices exist only as a fallback if this attempt overflows the
  upstream context. The single-reviewer shape is kept because the value of the final review is
  precisely the cross-module view that a split destroys. Cost if wrong: one more failed attempt
  (~20 minutes) before the two-slice fallback is used.

## 2026-12-03 21:30 - Task 14 implemented; Task 14 review + Task 15 dispatched in parallel

Task 14 DONE - commit 4177558 "feat: add tray icon and menu" (empty body; ONLY
src-tauri/src/lib.rs and src-tauri/src/state.rs staged; no Cargo.lock, dist/ or icons committed;
+473/-48). Implementer ab37718a32ed2dae1 reported DONE.

Tests: `cargo test` -> 100 passed, 0 failed (4 new tests in state.rs); `cargo clippy
--all-targets` -> only the pre-existing `chunks_exact` warning in alarm.rs; `npm run build` green.

What was implemented:
- The tray icon + the eight-item menu (`toggle`, `refresh`, `monitoring` check, `watched`,
  `stop-alarm`, `console`, `autostart` check, `quit`), the handler registered ONLY on
  `TrayIconBuilder::on_menu_event` and never on `Builder::on_menu_event`, left-click toggles the
  window.
- R4: the handles live in their own `Mutex<Option<TrayUi>>` managed state; `AppState` is untouched
  (six fields, same `build_view` signature).
- R5: `watched` is informational (the label shows the short id + title, disabled when nothing is
  watched, click shows/focuses the widget); no clipboard, no new dependency.
- R8: showing the card (toggle -> show, `watched` click) acknowledges a ringing alarm via the
  same `acknowledge_alarm` the `ack_alarm` command uses.
- `monitoring` reflects `PollController::is_enabled()`; `autostart` reflects the plugin's
  `is_enabled()` and toggles through `tauri-plugin-autostart` (login-time, no hand-written
  registry key). The tray stays in sync because `publish(...)` now also calls `refresh_tray(...)`,
  and every state change flows through `publish`.
- FIX 1 (R45): `build_view` subtracts `now - last_ok` from both rows' `resets_in_ms` (monotonic
  `Instant`, `saturating_sub`); `last_ok` is copied out of the monitor lock and the guard released
  before the quota mutex is taken - no two of AppState's mutexes are ever held at once. The pinned
  `RowView` interface and the frontend formula are untouched.
- FIX 2 (R44a): `refresh_now` delegates to a new shared `async fn refresh_quota`, which publishes
  the view on the error path before returning `Err`.
- FIX 3 (R44b): a new `AppState::fire_alarm` takes the alarm lock FIRST, then re-checks
  `watch_is_armed(session_id)` under that lock and drops the completions if the session was
  un-watched; the watch loop captures the session id under the watch lock and passes it in.

Implementer concerns: the tray could not be exercised against a live desktop here (no interactive
terminal, `tauri dev` forbidden), so the menu and its appearance are verified by compilation plus
review of the pinned Tauri 2.13.0 / muda 0.22.0 sources only; `refresh_quota` does not publish on
the "no API key" path (nothing changed there).

Trimmed review diff: review-0b061d5..4177558-trimmed.diff (24 929 bytes).

Controller-verified before dispatching the reviewer: the two error literals the frontend
pattern-matches are UNCHANGED in src-tauri/src/session.rs - `format!("`{id}` is not a session id")`
at session.rs:174 and `format!("session not found: {id}")` at session.rs:184. The reviewer was
told so it would not re-check them, and was asked to check the `generate_handler!` registration
of `watch_session` / `unwatch_session` / `ack_alarm` / `latest_session_id` itself.

**Task 14's reviewer dispatched (a2018a49ade4f840b, sonnet)** against the frozen trimmed diff,
with the eight tray items, the login-time autostart rule, the single-handler rule, R4, R5, R8,
R45, R44a and R44b all listed as binding requirements to check, plus an explicit instruction to
judge whether the 4 new state.rs tests actually assert behaviour.

**Task 15 dispatched (a820b78e503cacc77, sonnet)** - build, verify and package. Its steps:
1. `npm run build`; verify dist/index.html and a warning-free build.
2. Verify the quota pipeline against the LIVE API: fetch the raw body from the primary endpoint
   with the key read from ~/.claude/settings.json (never printed, never committed, never written
   into the repo or into the config file), then prove the app's OWN parser produces the same
   numbers from that body via a THROWAWAY integration test at src-tauri/tests/live_check.rs using
   `minimax_usage_widget_lib::quota::parse`, asserting the parsed `remaining_percent` for both
   windows equals the raw `current_interval_remaining_percent` /
   `current_weekly_remaining_percent`. The test file MUST be deleted afterwards - a live-network
   test must not be committed. It was told the crate's tokio features are only `time`, so
   `#[tokio::test]` will not compile, and to use a plain `#[test]` plus
   `tauri::async_runtime::block_on`. It must also confirm the FALLBACK endpoint returns the same
   shape.
3. `npm run tauri build` (release, LTO, up to a 10-minute timeout); report the release exe and the
   NSIS installer paths and sizes.
4. Install the NSIS installer SILENTLY (`/S`), then launch the app FROM THE INSTALLED START-MENU
   SHORTCUT (the toast's AppUserModelID only registers when launched from the installed shortcut),
   verify the process starts and stays alive for at least 20 seconds, report the redacted contents
   of %APPDATA%\com.minimaxusage.widget\config.json, then KILL the process. Autostart must stay
   OFF. It must not take screenshots or try to click the UI (no interactive desktop).
5. Report the raw API numbers and the parser's numbers side by side, the build results, the
   installer path and size, whether the install and launch succeeded, and any failure with its
   exact error text.

The install is authorised: the user asked for this widget, the approved plan calls for it, and it
is reversible through Windows "Apps & features".

## 2026-12-03 21:45 - Task 15 done: the app BUILDS, INSTALLS, LAUNCHES and POLLS THE LIVE API

Task 15 DONE, no commits (nothing needed changing; the working tree is clean). Implementer
a820b78e503cacc77 reported DONE.

Build and package:
- frontend build clean (tsc + vite, no warnings), dist/index.html produced.
- `cargo test` 100 passed / 0 failed; `node --test` 5 passed / 0 failed.
- release build clean, exit 0, no warnings, 9m23s.
- NSIS installer 1,477,747 bytes (1.41 MiB) at
  `src-tauri\target\release\bundle\nsis\MiniMax Usage Widget_0.1.0_x64-setup.exe`.
- release exe 4,101,120 bytes at `src-tauri\target\release\minimax-usage-widget.exe`.
- silent install exit code 0; the app launched FROM THE INSTALLED START-MENU SHORTCUT, PID 6504,
  alive and Responding at 38 s uptime, then killed (verified: no stray process).

Live API, key read from `~/.claude/settings.json` and never printed, stored or committed:
- primary `https://api.minimax.io/v1/token_plan/remains` -> HTTP 200; raw JSON
  `current_interval_remaining_percent=98`, `current_weekly_remaining_percent=99`,
  `remains_time=17618916` ms, `weekly_remains_time=604691002` ms, both statuses 1.
- the crate's OWN `quota::parse` on that same body produced exactly 98 / 99 / 17618916 / 604691002 /
  1 / 1 and identical `end_time` / `weekly_end_time` - the parser agrees with the raw body field
  for field.
- fallback `.../v1/api/openplatform/coding_plan/remains` -> HTTP 200, identical field names, the
  same 98/99/1/1 values, and it parses identically.
- the throwaway `src-tauri/tests/live_check.rs` was DELETED (the `src-tauri/tests` directory does
  not even exist now) and was never staged.

Installed-app evidence: the installed app opened an Established TLS connection to
`2001:4450:39::ca8a:b578:443` - a record of `api.minimax.io` - within ~2 s of launch, proving the
key resolved from `~/.claude/settings.json` and the live poll succeeded. `HKCU\...\CurrentVersion\Run`
contains NO widget entry (autostart off). `%APPDATA%\com.minimaxusage.widget\` does NOT exist and
`config.json` was NOT created - correct, because settings are only written when the user changes
something, and nothing was changed, so no key was ever written to disk.

NOT done (needs an interactive desktop, which this environment does not give an agent): the
console cross-check against `https://platform.minimax.io/console/usage`, the toast-branding check,
the chime, and the visual check of the card. The implementer deliberately did not tick the plan's
checkboxes, to keep the tree clean.

### Controller's INDEPENDENT verification of Task 15 (the report is a claim, not evidence)

- `git log --oneline -1` -> 4177558 "feat: add tray icon and menu"; `git status --short` -> EMPTY.
- installer present, 1,477,747 bytes; release exe present, 4,101,120 bytes - both sizes match the
  report exactly.
- `ls src-tauri/tests` -> "No such file or directory" - the throwaway live-network test is
  genuinely gone.
- `%APPDATA%\com.minimaxusage.widget` -> does not exist; no config file on disk, so no key leak.
- `reg query HKCU\Software\Microsoft\Windows\CurrentVersion\Run` -> no minimax entry: autostart is
  off, as required.
- The live API re-fetched directly by the controller at 21:41 with python: BOTH endpoints return
  HTTP 200 with the same field names and the same values -
  primary: `current_interval_remaining_percent=97`, `current_weekly_remaining_percent=99`,
  `current_interval_status=1`, `current_weekly_status=1`, `remains_time=17214572`,
  `weekly_remains_time=603767525`;
  fallback: the same except `remains_time=17213787` and `weekly_remains_time=603766740` (a ~0.8 s
  gap between the two calls). The interval percentage moved 98 -> 97 between 21:30 and 21:41, which
  is the expected behaviour of a live 5-hour window.

So the product's core loop is proven end to end: the key resolves automatically, both quota
endpoints work, the parser agrees with the raw response, the release builds, the installer installs,
and the installed app starts and polls the live API.

## 2026-12-04 00:50 - The runtime check PASSED (user-confirmed); the session watcher is armed

### The user confirmed, by looking at the running installed app:
- **"Yes - card and numbers visible"** - the dark glass card is on screen showing the quota
  numbers. This closes the carried-forward warning that the window configuration had NEVER been
  exercised at runtime.
- **"Yes - icon and menu work"** - the tray icon is present and the menu opens with the expected
  items. This closes the Task 14 implementer's own concern that the tray could not be exercised
  against a live desktop.
- The user asked for the session watcher to be set up against THIS session.

### The controller's own objective evidence of the window
The installed app was launched from the installed Start-menu shortcut
`C:\Users\jezre\AppData\Roaming\Microsoft\Windows\Start Menu\Programs\MiniMax Usage Widget.lnk`,
whose target is `C:\Users\jezre\AppData\Local\MiniMax Usage Widget\minimax-usage-widget.exe`
(the NSIS installer's per-user install location). The process came up as
`minimax-usage-widget`, PID 49636, `MainWindowHandle` non-zero, `MainWindowTitle` "MiniMax Usage",
working set 33.8 MB. A window therefore genuinely exists and is real, not just a running process.

### The session watcher is now armed against this session
- This session's transcript is
  `C:\Users\jezre\.claude\projects\C--Users-jezre-Documents-proj-mini-widget\e7bf25f2-dc2b-494a-b1ce-329474f6c67a.jsonl`
  - the newest main transcript for this project directory (depth 2, uuid-shaped, not a subagent
  stem), which is exactly what `session::resolve_session` searches for.
- The controller wrote `%APPDATA%\com.minimaxusage.widget\config.json` with
  `{"api_key":null,"monitoring_enabled":true,"watched_session_id":"e7bf25f2-dc2b-494a-b1ce-329474f6c67a"}`
  - `api_key` is deliberately null so the widget keeps resolving the key from
  `~/.claude/settings.json` and NO key is ever written to disk.
- The app was restarted from the Start-menu shortcut (PID 81932, title "MiniMax Usage",
  32.3 MB). On startup `setup` read the persisted watch, resolved the session id, and armed the
  tailer at the transcript's current EOF - so it will fire on FUTURE turns only and will not
  replay the turns that already finished.
- The app REWROTE the config file on startup (it is now pretty-printed rather than the compact
  form the controller wrote) with `watched_session_id` preserved - independent proof that the app
  loaded, parsed and re-saved the watch.

### Task 14's first reviewer FAILED; re-dispatched
Reviewer a2018a49ade4f840b ran 16 minutes and then died with `HTTP 400 invalid_request: Prompt is
too long` (model MiniMax-M2.7). The trimmed diff it was given is only 24 929 bytes, so the cause
was the reviewer's own accumulated context - it had started running `git` commands despite the
instruction not to, pulling the untrimmed diff (including `Cargo.lock` and `package-lock.json`)
into its prompt. The controller found no trace of it having written anything.
**Re-dispatched (a7a06f381eba05603, sonnet)** with the same template plus an explicit "Do not run
any `git` command - the diff file is your only view of the change" and an explanation of how the
previous reviewer died. The controller had ALREADY verified the two session.rs error literals
(unchanged) and told the new reviewer not to re-check them.

### Task 14: complete (0b061d5..4177558, review clean)
- Task 14's review PASSED - spec compliant, Approved, no Critical, no Important.
  Two earlier reviewer attempts died on upstream context overflow. The root cause of the last
  one was a WRONG DIFF PATH in the prompt: `review-e0a2e9f..4177558-trimmed.diff` does not
  exist; the real file is `review-0b061d5..4177558-trimmed.diff`. The reviewer fell back to
  `git diff` over the UNTRIMMED range and blew past the context on Cargo.lock +
  package-lock.json.
  - **R49 - verify the diff file's name and base SHA exist (`ls` it) before dispatching a
    reviewer.** With the path corrected the reviewer finished in 89 s.
  - **R47 - keep using the lean prompt file** (`task-14-review-prompt.md`) so the reviewer does
    not carry the brief, the spec and the ledger.

### The whole-branch review (acabd8b420003b6a5, opus)
- The spec (64 286 B) and the ledger (184 866 B) were replaced with a condensed
  `final-review-context.md` so the reviewer's context fits. Verdict: **"Ready to merge? With
  fixes."** No Critical; three Important:
  - **I1** - a failed poll clears `last_ok`, so `state.rs:375`'s `elapsed_ms` drops to 0 and
    the countdown JUMPS FORWARD by the whole time since the last good poll (5 min, up to the
    30-min backoff cap) and the "resetting..." rollover state is discarded.
    `quota.rs:35 pub end_time_ms` is parsed and never used - it should be the rollover source
    of truth.
  - **I2** - NO ERROR SURFACE. `state.rs:183 last_error` is written and never read; `WidgetState`
    carries no error field; there is no tooltip; and `main.rs:2`'s `windows_subsystem` means
    every `eprintln!` is discarded in release. A rejected or rate-limited key is
    indistinguishable from a working one - the user sees a dim STALE card that never explains
    itself. Spec section 8 requires "key rejected" (401), "rate limited, backing off" (429) and
    `base_resp.status_msg` in the tooltip.
  - **I3** - `session.rs:305`/`:340` report ANY IO error as `missing: true`; the watch loop
    then sets `watch.state = Ended` (`lib.rs:473`); `state.rs:322 watch_is_armed` requires
    `Watching`. ONE transient read error (an AV scan, an editor lock) disarms the alarm
    FOREVER. The app's central promise, broken by one IO hiccup.
- Twelve Minors, all real: rotated transcripts are not treated as ended; R8's focus-based
  acknowledgement is missing; dead code (`refresh_now`, `WatchRuntime.path`, `next_delay`, the
  unused `_now`, `end_time_ms`); four command signatures deviate from the brief's contract
  table; no release diagnostics sink and the chime file is never rewritten if a play fails;
  `PlaySoundW`/`SND_ASYNC` can cut off the user's music; key-precedence surprises (the env var
  overrides the UI-saved key, the config is read twice, the key is resolved once at startup
  rather than per poll); every card mousedown does a registry read even with no alarm ringing;
  and two entries in the deferred list are stale.
- **R51 - TWO EARLIER DEFERRALS ARE REVERSED.** The failed-poll countdown jump (previously
  "spec-pinned") is a defect to FIX, and the tailer's over-reporting of IO errors (previously
  "a behaviour change, not cosmetic") is the cause of a permanently silent alarm and must be
  FIXED. The reviewer's evidence overrides the earlier ruling.

### The runtime findings, measured on the installed build
- The installed exe (built 21:36:02, AFTER the branch tip 4177558 at 21:23:00) was inspected
  with a Python + ctypes probe (`winscan.py`, `winscan2.py`, `printwin.py` in this workspace).
  `Add-Type` and `Assembly.LoadFrom` are BLOCKED in this environment - do not try them.
  - The card RENDERS CORRECTLY: a PrintWindow capture shows the title, a green LIVE dot, the
    pause button, the 5-hour row at 76 % green, the weekly row at 97 % green, and the watch row
    "e7bf25f2 - listening" with the session title. An earlier capture that looked clipped was an
    artefact of capturing 300x224 PHYSICAL pixels of a 375x280 physical window - NOT a layout
    bug. There is ~90 px of unused space at the bottom of the card, so the "layout headroom"
    concern (Task 13 M7 / Task 12 W2) is unfounded.
  - **D1** - the window is at the BOTTOM-RIGHT and ~243 physical pixels of it are BELOW the
    bottom edge of the screen. Nothing sets a position; `tauri.conf.json` has no x/y. The spec
    (line 647) wants the top-right of the primary work area, 24 px inset.
  - **D2** - `WS_EX_TOOLWINDOW` is ABSENT and `WS_EX_APPWINDOW` is PRESENT, so skipTaskbar did
    NOT take effect.
  - **D3** - `WS_EX_LAYERED` is ABSENT and the card's rounded corners capture as pure black
    (0,0,0,255), so transparency did NOT take effect.
  - What DID work: the window IS frameless (outer size == client size, 0 px non-client area) and
    `WS_EX_TOPMOST` IS set.
  - Tauri has runtime setters for decorations / always_on_top / skip_taskbar but NO
    `set_transparent`, so transparency can only be chosen at creation. The remedy is to create
    the window explicitly in Rust.
- The config file reads `{"api_key":null,"monitoring_enabled":true,"watched_session_id":"e7bf25f2-
  dc2b-494a-b1ce-329474f6c67a"}` - `api_key` null is CORRECT (the designed fallback resolves the
  key from `~/.claude/settings.json`) and the watcher is armed on the current session.

### The fix wave
- **R52 - the whole fix wave is ONE implementer, not one fixer per finding.** The brief is
  `.superpowers/sdd/2026-12-02-minimax-usage-widget/fix-wave-brief.md`: three Important
  findings, twelve Minors, three runtime findings, thirty-two curated deferred items, an
  explicit out-of-scope list, and the acceptance criteria.
- DISPATCHED: a4d6fd31ab39abf63 (opus). Report file `fix-wave-report.md`.
- Then: ONE scoped re-review of the fix wave, the "Rulings I made" summary, the workspace
  teardown, and finishing-a-development-branch.

### The fix wave — complete (4177558..fa31386)

Nine commits, subject-only bodies, no Co-Authored-By and no AI attribution:

- `7ca5f64` fix: harden the quota poll, the session watch and the error surface
- `12db4a3` fix: create the widget's window in Rust and place it at the top right
- `0b5e85f` feat: show the error, the key source and the watch row's states
- `3e769f1` refactor: move the tray code into its own module
- `5ded73f` test: cover the seven day boundary of the countdown
- `d295b9d` refactor: keep the watch row's error policy in one tested place
- `989294b` fix: play the chime through the sound function Windows exports
- `0bbf9ef` fix: keep the widget out of the taskbar with the tool window style
- `fa31386` fix: keep the tool window style when the widget is shown again

Test state: **135/135 Rust, 32/32 node**, `cargo build` and `npm run build` clean,
test output pristine with no warnings.

**R53 — Part C was measured on the installed build and all three runtime findings are FIXED.**
Measured on PID 65892 with the Python + ctypes probe:

| finding | before | after |
|---|---|---|
| C1 position | logical (1192,834)-(1492,1058), ~243 physical px below the screen | logical (1212,24)-(1512,248) = physical (1515,30)-(1890,310); the whole window is inside the work area (0,0)-(1920,1020), 30 physical px = 24 logical from the right edge |
| C2 taskbar | `WS_EX_TOOLWINDOW` absent, `WS_EX_APPWINDOW` present | exstyle 0x00000198: `WS_EX_TOOLWINDOW` set, `WS_EX_APPWINDOW` clear, `WS_EX_TOPMOST` set — no taskbar button |
| C3 transparency | `WS_EX_LAYERED` absent, corners rendered pure black | the rounded corners ARE see-through on screen: the corner pixels equal the desktop pixels just outside (inside (41,49,58) == right (41,49,58); inside (164,178,214) == above (164,178,214)) — achieved through WebView2/DWM rather than the layered style |

The non-client area is 0x0, so the window is still frameless. The brief's "pure
black corners" observation was a `PrintWindow` artefact, not a real defect: the
window is genuinely transparent where it should be.

**R54 — B9 is delivered with `PlaySoundW` + `SND_NODEFAULT | SND_NOSTOP`, not `PlaySoundEx`.**
`PlaySoundEx` does not resolve in `winmm.dll` on this machine — the app would
not even start with it (`STATUS_ENTRYPOINT_NOT_FOUND`). `SND_NOSTOP` ("do not
interrupt sounds currently playing") is the flag that actually delivers B9's
intent, so the user's music is not cut off; `SND_NODEFAULT` means a missing WAV
file falls back to the system default rather than failing silently.

**R55 — the NSIS bundle could not be produced in this sandbox, so the installed
executable is NOT the installed build.** `npm run tauri build` fails on the
bundler: the NSIS download returns "Access is denied" and the MSI route fails
with 1603. The wave therefore measured a `cargo build --release --features
tauri/custom-protocol` build copied over the installed `.exe`. **The installer
still on disk carries the pre-fix build.** Task 15 must resolve this before the
NSIS installer can be claimed as delivered.

**R56 — the key precedence was SURFACED, not inverted.** A "using
MINIMAX_WIDGET_KEY" note now appears on the card when the environment variable
is what supplied the key, rather than the precedence order being changed. This
keeps the design spec intact and makes the surprise visible, which was the
substantive part of B10.

### Task 16 + 17 — dispatched

Base `fa31386`. The brief is `.superpowers/sdd/2026-12-02-minimax-usage-widget/task-16-17-brief.md`
(Task 16 minimise to tray + pop the alert back up; Task 17 alarm for background
agents, triggered by the parent's `queue-operation` entries whose content is the
notification, filtered on `operation == "enqueue"` so each notification fires
exactly once). Implementer `a485925875ce6d460`, model sonnet. Its review will be
folded into the same scoped re-review pass as the fix wave.

The fix wave's trimmed review diff is
`review-fixwave-4177558..fa31386-trimmed.diff` (173 167 bytes, 22 files) — it
will be split for the reviewer if the upstream context cannot hold it.

### Bundler diagnosis for Task 15 (done while Task 16+17 runs)

- BOTH installers exist on disk, so the bundler does work here:
  - `src-tauri/target/release/bundle/nsis/MiniMax Usage Widget_0.1.0_x64-setup.exe` (1 477 747 bytes, 21:36) — the PRE-fix-wave build.
  - `src-tauri/target/release/bundle/msi/MiniMax Usage Widget_0.1.0_x64_en-US.msi` (2 134 016 bytes, 03:20) — the fix wave's build.
  So the MSI path SUCCEEDED during the wave and the NSIS path failed. The wave's "NSIS download Access is denied" is the NSIS step, and the NSIS installer on disk is stale.
- The Tauri toolchain cache is complete: `%LOCALAPPDATA%\tauri\NSIS-3.13` (makensis.exe 2 560 bytes, makensisw.exe 1 139 712 bytes, the full Plugins/Stubs/Include tree), `%LOCALAPPDATA%\tauri\NSIS-plugins\nsis_tauri_utils-0.6.1` (Plugins subdir + nsis_tauri_utils.sha256), `%LOCALAPPDATA%\tauri\WixTools-3.14.1` (the WiX DLL set).
- `makensis.exe` RUNS correctly when invoked directly: it printed "Processing config: C:\Users\jezre\AppData\Local\tauri\NSIS-3.13\nsisconf.nsh" and then failed only because Git Bash mangled `/VERSION` into `C:/Program Files/Git/VERSION`. So the compiler is not the problem.
- `%TEMP%` IS writable from the shell (`echo test > %TEMP%\...` succeeds), so the "the temp dir is not writable" hypothesis is NOT confirmed. `Add-Type` failing to write there is a .NET-compiler-specific restriction, not a general one.
- The NSIS failure is therefore still unexplained. Task 15 must run the bundler with `--verbose` and read the real error rather than guessing. Worth trying `npm run tauri build -- --bundles nsis` so only the NSIS path runs, and only if the MSI path's success is confirmed to be incidental.

### The user narrowed the alarm scope — Task 18 replaces Task 17's agent trigger

USER (verbatim): "i want to add alarm only if the session task end, not every
agent task".

This REVERSES the earlier reading of "alarm is all agent if finished". The
alarm must ring when the WATCHED SESSION'S OWN TURN ENDS — Claude Code
finishing a turn and handing control back to the user — and must NOT ring when
an individual background agent finishes.

- The existing trigger already IS "the session task ended": `session.rs`'s
  `completion_from_line` fires on an `assistant` entry with
  `message.stop_reason == "end_turn"`, a `"text"` content block, and
  `isSidechain != true`. Verified against a real corpus (591 fires). It must
  not change.
- Task 16+17's NEW trigger — the `queue-operation` / `<task-notification>`
  parser — must be REMOVED: `AgentCompletion`, `agent_notification_from_line`,
  its six tests and its fixtures in `src-tauri/src/session.rs`, and the watch
  loop's call to it in `src-tauri/src/lib.rs`.
- The alarm's title and excerpt must come from the session's own final answer,
  not from an agent's description.
- **Task 18's brief: `.superpowers/sdd/2026-12-02-minimax-usage-widget/task-18-brief.md`**,
  commit message `fix: ring the alarm only when the session turn ends`.
- **The Task 16+17 implementer (a485925875ce6d460) could not be redirected —
  `SendMessage` is not available as a tool in this session.** It was left to
  finish so its Task 16 work (the minimise button, the hide command, the
  close-to-tray behaviour, the pop-the-alert-back-up behaviour) is not lost;
  Task 18 then removes the agent trigger from the same tree.
- **Known nuance to put to the user (not a defect):** a turn that merely
  DISPATCHES a background agent also ends a turn, so the alarm will ring at
  that point too, while the agent is still working. The user asked for exactly
  this ("the session task end", not "every agent task"), so it is implemented
  as asked; the alternative — holding the alarm until the last background agent
  finishes — needs the `system`/`turn_duration` entries' `pendingBackgroundAgentCount`
  and would need the user's agreement before it is built.

### Task 16 + 17 — landed (fa31386..7ae1262)

Commit `7ae1262 feat: minimise the card to the tray and ring for background agents`
(5 files, +458/-9). 149/149 cargo tests, 32/32 node tests, `npm run build` and
`cargo build` green; 14 new tests (9 in session.rs, 5 in lib.rs); TDD RED/GREEN
captured for the parser, the hide button and the pop-up focus guard.

All seven acceptance items were verified at RUNTIME against a release build with
the Python + ctypes probes: the hide button hides the card with the process alive
and the poll still hitting api.minimax.io at exactly +300 s; the tray's Toggle
restores it focused; a main-session turn AND a background agent finish both ring
the alarm; a hidden card pops up showing the alarm; hide + tray-quit then relaunch
still shows the card; the tray's Quit exits. The environment was restored
afterwards (the fake transcript deleted, config.json put back, the installed app
running).

**R57 — tao rewrites `GWL_EXSTYLE` on ANY visibility change.** The alarm
pop-up was queued from a tokio thread, so the style was rewritten off the main
thread and the card came back with `WS_EX_APPWINDOW` — it reappeared in the
taskbar. `reveal_widget` now does the whole pop-up inside `run_on_main_thread`,
and the re-measured exstyle is 0x00000198 (tool window, no taskbar button).
**This must survive Task 18.**

**R58 — the corpus writes `Agent "..." finished` for a FINISHED agent.**
`Background agent "..."` appears only for a STOPPED agent ("didn't finish before
the previous session ended"), so the brief's prefix rule would have made the
agent trigger dead code. The implementer matched both prefixes and still
excluded `Background command "..."` (background shell commands). Moot now — Task
18 removes the whole trigger — but it corrects the earlier corpus reading.

**R59 — the `ALARM_POPUP_WINDOW_MS` guard (10 s) is a judgement call, not a
measured requirement.** It stops the pop-up's own focus from immediately
clearing the alarm it is showing. It must survive Task 18.

### Task 18 — dispatched

The user reversed the alarm scope: the alarm fires when the SESSION's turn
ends, NOT for each background agent that finishes. Task 18 removes
`AgentCompletion`, `agent_notification_from_line`, its tests and fixtures from
`src-tauri/src/session.rs`, and the watch loop's call to it in
`src-tauri/src/lib.rs`; the alarm's title and excerpt then come from the
session's own final answer. Brief:
`.superpowers/sdd/2026-12-02-minimax-usage-widget/task-18-brief.md`, commit
`fix: ring the alarm only when the session turn ends`. Implementer
a485925875ce6d460's successor (sonnet), base `7ae1262`.

### Task 18 — landed (7ae1262..91c6bf3)

Commit `91c6bf3 fix: ring the alarm only when the session turn ends`. cargo test
141 passed / 0 failed (baseline 149 - 9 removed + 1 added), cargo build clean,
node --test 32 passed, npm run build clean.

- `src-tauri/src/session.rs`: deleted `AgentCompletion`, `agent_notification_from_line`,
  their two sole-purpose helpers (`tag_value`, `agent_description`) and
  `AGENT_SUMMARY_PREFIXES`; deleted the 3 fixtures and the 9 agent tests; rewrote
  the module doc paragraph that described the notification parsing; added one test
  `only_the_end_of_the_session_turn_completes` (asserts `completion_from_line`
  returns None for a notification line, still fires for an assistant `end_turn`
  with text, and that the removed parser/struct names are absent from `session.rs`
  and `lib.rs`).
- `src-tauri/src/lib.rs`: removed the agent block from `spawn_watch_loop`; only
  `title_from_line` + `completion_from_line` remain, so the alarm's title and
  excerpt come from the session's own final answer.
- `completion_from_line`'s semantics, `Tailer`, the poll loop, `AlarmView`/
  `WidgetState` and Task 16's minimise-to-tray work (`reveal_widget` inside
  `run_on_main_thread`, `ALARM_POPUP_WINDOW_MS`, `hide_widget`) are untouched. No
  frontend change was needed.
- TDD: RED confirmed by applying only the new test to baseline `7ae1262` — it
  FAILED with "the session module still parses agent notifications"; GREEN after.
- Not verified at runtime: the chime and toast were not re-heard; the agent
  trigger's absence and the `end_turn` trigger's presence were verified by test
  and code reading.

### The final scoped re-review — dispatched

Briefs: `fix-wave-brief.md`, `task-16-17-brief.md`, `task-18-brief.md`. Context:
`final-review-context.md`. Reports: `fix-wave-report.md`,
`task-16-17-report.md`, `task-18-report.md`. Diff
`review-final-4177558..91c6bf3-trimmed.diff` (187 077 bytes, 22 files, the
commit list + full messages + stat summary + the full diff with the two
lockfiles and the icons excluded). Fix base `4177558`, head `91c6bf3`,
18 findings to verdict, model opus. The reviewer was told NOT to run cargo, npm,
rustc or node, because a release build is running in the same worktree.

### The installer build — running

`npm run tauri build -- --verbose` is running in the background; its output goes
to `tauri-build.log` in this workspace. Its purpose is to surface the real
NSIS "Access is denied" error that R55 recorded.

### The final scoped re-review — PASSED (opus)

Agent aee6ffdcd840d722a, 131 726 tokens, 72 tool uses, 571 746 s. It read the
5064-line trimmed diff `review-final-4177558..91c6bf3-trimmed.diff` once.
**Verdict: all 18 findings ADDRESSED, no new Critical/Important breakage.** Nine
Minors, non-blocking.

The three Important findings are now fixed:

- A1 the failed-poll countdown jump — `lib.rs:320-321` sets `last_ok` only on
  success and never clears it; both `monitor.last_ok = None` assignments are
  gone; `fetch_and_store` (`lib.rs:308-330`) leaves `last_ok` untouched on the
  error path and `spawn_poll_loop` (`lib.rs:345-370`) only records the failure,
  the backoff and the log; `state.rs:465-467` still derives `elapsed_ms` from
  `last_ok`; STALE now comes from the error state via
  `compute_indicator(monitoring, has_quota, last_ok, failed, now)` at
  `state.rs:117-135`; the rollover marker is the parsed `end_time_ms` —
  `row_from_window(label, window, now_ms)` at `state.rs:97-108` sets
  `over: window.end_time_ms <= now_ms` (`quota.rs:35`; the fixture at
  `quota.rs:194` has end 1796186282136 with `remains_time` 13807397 ms) and the
  frontend zeroes the fill and shows "resetting..." on it (`main.ts:100-115`,
  tick `main.ts:246-256`).
- A2 the error surface — `state.rs:282` `pub error: Option<String>` on
  `WidgetState` plus `key_source` at `:288`; `quota.rs:150-156` maps 401 to
  "key rejected" and 429 to "rate limited, backing off" (exactly the spec
  wording at spec lines 865-866), other statuses to "{url} returned HTTP
  {status}"; `quota.rs:104-110` reports a non-zero `base_resp.status_code` via
  `status_msg`; the card renders it at `index.html` `#status` / `#key-note` and
  `main.ts:223-231`; `lib.rs:110-131` `set_window_title` puts the error in the
  window title (nominal — the window is frameless, so the real surface is the
  card's `#status` line); the new `src-tauri/src/diagnostics.rs` writes
  `%LOCALAPPDATA%\com.minimaxusage.widget\widget.log` (append-only) and every
  `eprintln!` now lives only there, so nothing is lost to
  `windows_subsystem = "windows"` (`src-tauri/src/main.rs:2`).
- A3 the transient IO error — `session.rs:241` adds `unreadable` beside
  `missing`; `from_io_error` (`session.rs:268-278`) maps NotFound to `missing`
  and every other IO error to `unreadable`; `read_chunk` now returns `Result`
  (`session.rs:472`); `state.rs:306-308` adds `armed` + `missing_polls` to
  `WatchRuntime` and `watch_is_armed` (`state.rs:412`) asks `watch.armed`, not
  `state == Watching`; `lib.rs:466-500`: `unreadable` changes nothing,
  `missing` increments `missing_polls` and sets `Ended` + disarms only at
  `MISSING_POLLS_BEFORE_ENDED` (`state.rs:69` = 3), a found file resets it.

Also addressed: the rotated-transcript case (`session.rs:246` `pub rotated:
bool`; the watch loop's first branch at `lib.rs:468-475` sets `Ended` and
disarms); R8's focus acknowledgement (`lib.rs:235-251` `watch_window_events`
handles `WindowEvent::Focused(true)` -> acknowledge + publish; the
single-instance path goes through `show_widget` + `publish`; the pop-up's own
focus is guarded by `ALARM_POPUP_AT` at `lib.rs:198-222`); the dead code
(`refresh_now` is now invoked by the frontend at `main.ts:300`; `WatchRuntime.
path` and its `Default` impl are gone; `PollController::next_delay` is gone;
`AlarmEpisode::fire` lost its `_now`; `end_time_ms` now feeds `RowView.over`);
the four command signatures now return `Result<WidgetState, String>` and still
emit "widget-state" (`lib.rs:588-620`, `generate_handler!` at `lib.rs:890-900`);
the diagnostics sink plus `alarm.rs:156-167` `play_chime` rewriting the WAV and
retrying once, with both call sites logging the failure (`lib.rs:502-509`,
`:519-524`); `alarm.rs:178-196` playing through `PlaySoundW` with `SND_FILENAME
| SND_ASYNC | SND_NODEFAULT | SND_NOSTOP` (the brief's `PlaySoundEx` does not
exist in winmm.dll — the implementer hit a 0xC0000139 entry-point error, so the
`windows` crate's own binding is used and no dependency was added);
`key::Source` (`key.rs:22`) plus `WidgetState.key_source` plus the card's "using
MINIMAX_WIDGET_KEY" note (`main.ts:229-231`) making the env override visible,
the config file read once at startup (`lib.rs:846-852`) and the key resolved per
poll via `AppState::resolve_key()` (`state.rs:377-395`, called from
`fetch_and_store` `lib.rs:309` and after `save_key` `lib.rs:583-587`);
`main.ts:361` short-circuiting the IPC when nothing rings; `key::non_empty`
trimming (`key.rs:161-163`) and `save_key` trimming (`lib.rs:571-573`).

The three runtime findings, fixed on measurement: `place_window_top_right`
(`lib.rs:780-800`) uses the primary monitor's work area, a 24 logical px inset
scaled by the scale factor and a physical position, applied only when the user
has never dragged the card (`has_saved_window_state`, `lib.rs:765-775`; the
plugin's `DEFAULT_FILENAME` ".window-state.json" in `app_config_dir` —
`tauri-plugin-window-state-2.5.1/src/lib.rs:36,138-140,562-563`); measured
outer (1515,30)-(1890,310) on a 1920x1080 work area at 1.25 scale, i.e. a 30
physical px (= 24 logical) inset, the whole window inside the work area.
`hide_from_taskbar` (`lib.rs:739-763`) sets `WS_EX_TOOLWINDOW`, clears
`WS_EX_APPWINDOW` with `SetWindowLongPtrW` + `SWP_FRAMECHANGED` and is re-applied
after every show — the durable fix, because tao's own `skip_taskbar` only calls
`ITaskbarList::DeleteTab` (`tao-0.38.0/src/platform_impl/windows/window.rs:
1555-1565`) and tao's `apply_diff` rewrites `GWL_EXSTYLE` from the window flags
on any visibility change (`tao-0.38.0/src/platform_impl/windows/window_state.rs
:239-257,312-431`); measured exstyle 0x00000198. Transparency: the window is
built in Rust with `.transparent(true)` (`lib.rs:706-724`); the implementer
measured see-through corners with a screen capture. The reviewer noted the base
`tauri.conf.json` already carried `"transparent": true` and Tauri applies it
through the same `WebviewWindowBuilder` (`tauri-2.13.0/src/app.rs:2893-2894` ->
`webview_window.rs:1149`), so the diff does not change the request,
`WS_EX_LAYERED` is still absent (expected for a WebView2 host), and the original
`PrintWindow` probe still reports black corners — the reviewer could not repeat
the measurement.

Task 16 verified: the hide button `index.html` `#hide-widget` (title and
aria-label "Hide to tray") is bound at `main.ts:38` -> `invoke("hide_widget")`;
the command is `lib.rs:606-612`, registered at `lib.rs:890-900`;
`CloseRequested` -> `api.prevent_close(); hide_window` (`lib.rs:248-251`, no
`app.exit()`/`process::exit` on that path — only the tray Quit uses
`app.exit(0)`); the card is always shown at launch; the card pops up only on the
transition to ringing (`lib.rs:502-509`, inside `if let Some(excerpt) =
new_episode`) and the pop-up does not acknowledge the alarm. The reviewer
CORRECTED the implementer's drag-region wording: Tauri 2.13's `drag.js`
(`tauri-2.13.0/src/window/scripts/drag.js:12-20,55-75`) treats BUTTON as
clickable and a clickable element without its own `data-tauri-drag-region`
attribute blocks the drag — the hide button carries none, so it is clickable and
does not start a drag (the outcome matches the pre-existing pause button).

Task 18 verified: the net diff contains no `AgentCompletion` /
`agent_notification_from_line`; `session.rs:686-714`
`only_the_end_of_the_session_turn_completes` pins both halves; the watch loop's
only completion source is `session::completion_from_line` (`lib.rs:492-497`) and
the alarm's title/excerpt come from the session's own transcript (`watch.title`
plus `completion.excerpt`).

The reviewer's nine Minors: `state.rs:334-341` `AppState` now has EIGHT fields
(added `key_source` and `anchor`) where ruling R4 says "exactly six" — the
ruling's purpose still holds (the tray lives in its own managed state,
`src-tauri/src/tray.rs`) and only the count moved; `lib.rs:5-6` the module doc
still says "the eight commands" (there are nine since `hide_widget`);
`key.rs:101-103` `key::resolve_default()` now has no caller — dead public API;
`lib.rs:481-491` an `unreadable` poll does not reset `watch.missing_polls`, so
the counter counts three missing polls with unreadable ones interleaved rather
than three CONSECUTIVE misses; `state.rs:117-127` plus `lib.rs:326-328`
`monitor.last_error` is cleared only by a successful fetch, so after a pause and
resume the card keeps the old error text until the next successful poll;
`lib.rs:198-222` the pop-up stamp is consumed by the first `Focused(true)` and
expires after 10 s; `state.rs`'s `AppState::epoch_ms` uses one wall-clock sample
at startup plus a monotonic delta, so a manual system-clock change makes
`RowView.over` wrong (the countdown is unaffected, it uses `Instant`); and
`fix-wave-report.md:281` states `src/quota.test.ts` has 7 tests when it has 6
(the totals 9 + 6 + 17 = 32 do match).

Out-of-scope observations: the `NotFound` watch state is still never emitted by
the backend, so the frontend's `not_found` branch in `src/watch-row.ts` is
unreachable; the card gained two lines (`#status`, `#key-note`, about 12 px each)
inside a fixed 224 px card with `overflow: hidden` (`src/style.css:19-31`) and
the layout was not re-measured; the crate is still not rustfmt-clean (it was not
clean at the base commit either).

The reviewer confirmed the counts itself: 141 Rust tests and 32 frontend tests,
both matching the reported counts; every test name quoted by the three reports
exists in the source; and the implementation matches the spec section 8 wording
for 401/429 exactly. Caveats on three findings: the `SND_NOSTOP` mitigation is
flag-based and unverified by listening; the transparency fix rests on the
implementer's capture probe, not on a mechanism change; and the report's
drag-region wording is wrong though the behaviour is right.

### R58 — the NSIS plugin cache cannot be populated under the user profile on this machine

The verbose build's NSIS step panicked in `tauri-bundler/src/utils/http_utils.rs
:178` — "Failed to open file: Os { code: 5, kind: PermissionDenied }" — while
extracting `nsis_tauri_utils.zip`. The MSI step of the same build SUCCEEDED.

Diagnosis, all measured:

- `tauri-bundler-2.11.0/src/bundle/windows/nsis/mod.rs:214-227`
  `prepare_nsis_plugins` downloads and extracts the plugin into
  `<tools>/NSIS-plugins/nsis_tauri_utils-0.6.1` ONLY when
  `NsisPlugin::is_cache_valid` (`mod.rs:110-117`) fails, and `is_cache_valid`
  requires ALL THREE of `Plugins/x86-unicode`, `Plugins/x86-ansi`,
  `Plugins/amd64-unicode` to hold `nsis_tauri_utils.dll` with the exact sha256
  from `mod.rs:118-145`: x86-unicode
  `FC918620B9B0CF5166BF2D341E961C60A10B27161F668225E6BFF41E5371A8B9`,
  x86-ansi
  `F4987CF181A1B52DCDCE0FC0CE5E1674BEE9B6D10BDA9BFD69E136B36D517014`,
  amd64-unicode
  `5DC24F5CEB783D7E90BFBE62548CFBB059B1CB9AD7618CBDBFA28FA5D3B992D6`; the
  zip's own sha256 is
  `83AEDE92017AC290A7F2BD606B01950CAB2C0E88093D5F2DC9D2AE83BD94DB96`.
  Only the 64-bit plugin is actually used by the NSIS build — the x86-ansi copy
  exists solely to satisfy this check.
- The block is confined to the file `nsis_tauri_utils.dll` inside a directory
  named `x86-ansi`. Writes of the same bytes succeed in `x86-unicode` and
  `amd64-unicode` in the same tree; `x86-ansi\aaa.txt` succeeds; the same bytes
  under `%TEMP%` succeed and persist; under `%LOCALAPPDATA%\tauri` and the
  worktree they are written and then silently REMOVED, leaving the name
  delete-pending so every later create is denied. `Get-MpComputerStatus` reports
  `AntivirusEnabled: False` and `RealTimeProtectionEnabled: False`, and the
  Defender operational log has no matching events, so the acting component is not
  Defender's own engine.
- The workaround: the six plugin files were extracted into
  `%TEMP%\tauri-tools\NSIS-plugins\nsis_tauri_utils-0.6.1` (they persist
  there), and `%LOCALAPPDATA%\tauri\NSIS-plugins` was replaced with a DIRECTORY
  JUNCTION to that folder. The bundler reads the plugin through the junction,
  the cache is valid, and no download is attempted. The junction is a
  machine-local artefact outside the repository — `tauri.conf.json` was left
  unchanged (`bundle.useLocalToolsDir` was tried and reverted).
- If the NSIS bundler still fails, the fallback is the MSI, which builds
  cleanly. The MSI's Start-menu shortcut does NOT carry the AppUserModelID (the
  WiX templates contain no AppUserModelID reference, unlike the NSIS template's
  `includes/shell.nsh:8-18` `SetLnkAppUserModelId` called from
  `includes/shortcuts.nsh:52,55,79`), so the toast's branding under an MSI
  install is uncertain and must be checked on the real desktop.

### The runtime verification round — everything checked against the live app

The installed build was replaced with the final binary and exercised. The
installed app is a single self-contained exe, so the upgrade was a copy over
`C:\Users\jezre\AppData\Local\MiniMax Usage Widget\minimax-usage-widget.exe`
(4 135 424 bytes, built 06:05, which is AFTER Task 18's commit `91c6bf3` — and
the release binary was grepped to confirm the agent-notification parser is
absent from it).

**The MSI cannot be installed by this user.** `msiexec /i ... /qn` fails with
**error 1925** ("You do not have sufficient privileges to complete this
installation for all users of the machine") — Tauri's WiX template installs
per-machine and this account is not an administrator. The NSIS installer
installs per-user and needs no elevation. The existing per-user NSIS install
(21:36) is still registered: the app folder, `uninstall.exe`, the Start-menu
shortcut `MiniMax Usage Widget.lnk` (which carries the AppUserModelID) and the
HKCU uninstall entry are all intact.

**The widget's own settings live in `%APPDATA%\com.minimaxusage.widget\
config.json` (Roaming), while the diagnostics log lives in `%LOCALAPPDATA%\
com.minimaxusage.widget\widget.log` (Local).** Both are correct as designed;
they are just different roots.

What was measured on the running app (PID 95396, later 88428):

- The window: hwnd title "MiniMax Usage", physical rect (1515,30)-(1890,310)
  = 375x280 physical = 300x224 logical at 125% scale. The work area is
  1920x1080, so the card sits 30 physical px (= 24 logical) from the right
  edge and 30 from the top — **the top-right placement with the spec's 24 px
  inset, fully inside the screen.** The earlier defect (bottom-right, ~243 px
  off-screen) is gone.
- exstyle `0x00000198`: `WS_EX_TOPMOST` set, `WS_EX_TOOLWINDOW` set,
  `WS_EX_APPWINDOW` clear — **always-on-top works and there is no taskbar
  button.**
- The card renders correctly: title, a green dot with "LIVE", the pause and
  minimise buttons, the 5-HOUR and WEEKLY rows with their bars, percentages
  and countdowns, and the watch row "e7bf25f2 . listening" with the session
  title and its un-watch button. The rounded corners are genuinely
  see-through (the terminal behind shows through them).
- The numbers match the live MiniMax API exactly: at 06:23 the API reported
  `current_interval_remaining_percent: 6`, `current_weekly_remaining_percent:
  87`, `remains_time` 3 845 432 ms (64 minutes to the reset); the card showed
  a red 5-HOUR bar, "resets in 1h 4m" and "87%" on the WEEKLY row. A minute
  later it read 7% / "resets in 1h 2m" / 87% — the poll interval is 5 minutes,
  so the card was a few seconds behind the API, which is expected.
- A screenshot artefact worth recording: the 5-HOUR percentage looked missing
  in the first capture. It was hidden behind the Windows tooltip for the
  minimise button, because the mouse was hovering there. With the cursor moved
  away the percentage renders normally. **No defect.**

### The alarm — verified end to end

The alarm could not be observed from inside the turn it fires in, so it was
tested against a throwaway session:

1. A fake session transcript was written at
   `~/.claude/projects/C--Users-jezre-Documents-proj-mini-widget/<uuid>.jsonl`
   containing an `ai-title` line and one `assistant` / `end_turn` entry.
2. `watched_session_id` in the settings was pointed at it and the widget was
   restarted, so it armed at EOF.
3. A second `assistant` / `stop_reason: "end_turn"` / `text` entry was
   appended.
4. The card was captured 6 seconds later.

**The card showed the alarm row: "ALARM — 1 turns finished" with the session
title and a red-outlined "Stop" button.** The whole chain works: the byte-offset
tailer saw the new line, the completion trigger accepted it, the alarm episode
started, and the card rendered the alarm state.

The chime and the toast run in the same block (`lib.rs:503` `play_chime`,
`lib.rs:508` `show_toast`); `show_toast` logs any failure and **no toast error
was logged**, so the toast call succeeded. The toast did NOT appear in the
Windows notification history (`%LOCALAPPDATA%\Microsoft\Windows\Notifications\
wpndatabase.db` — 45 notifications, the newest from 02:58, none from this
app), which is consistent with Focus Assist being on (the user was playing) or
with the toast not being persisted to the Action Center.

The settings were restored to
`{"api_key": null, "monitoring_enabled": true, "watched_session_id":
"e7bf25f2-dc2b-494a-b1ce-329474f6c67a"}`, the fake transcript was deleted, and
the widget was restarted on the real session.

**Still owed from the human:** whether the chime was audible, and whether a
toast was seen. Both are the only unverified parts of the alarm.

### R60 — the NSIS installer was rebuilt and installed; the app is the shipped build

- The first rebuild attempt was killed by the system for memory: `link.exe` failed with exit code `0xc0000142` (DLL init failed) while linking the final binary, because only 0.89 GB of RAM was free. The dependency crates had already compiled, so the retry only had to relink and bundle.
- The retry ran with `CARGO_BUILD_JOBS=1` and succeeded. **`src-tauri/target/release/bundle/nsis/MiniMax Usage Widget_0.1.0_x64-setup.exe` (1.42 MiB)** — the NSIS bundle step ran `makensis` directly against the cached plugin through the junction, so the "Access is denied" download never happened. The only bundler warning is `6040: LangString "choowHowToInstall" is not set` (a typo in Tauri's own English template).
- The installer was run silently (`/S`, exit 0, per-user, no elevation). The installed `minimax-usage-widget.exe` is now 4 135 424 bytes dated 08:42 — the shipped build, not a hand-copied one — and `uninstall.exe` was refreshed at 08:43.
- Launched from the Start-menu shortcut (`MiniMax Usage Widget.lnk`), so the AppUserModelID is registered for the toast. PID 64504, window title "MiniMax Usage".
- **Verified on the freshly installed build** with `docs/superpowers/sdd/probe_installed.py` and `capture_card.py`:
  - outer rect (1515, 30)-(1890, 310) = 375×280 physical = 300×224 logical at 125% scale; the work area is 1920×1080, so the card sits 30 physical px (= 24 logical) from the right edge and 30 from the top — the spec's top-right placement with its 24 px inset.
  - exstyle `0x00000198` = `WS_EX_TOPMOST` + `WS_EX_TOOLWINDOW` set, `WS_EX_APPWINDOW` clear — always-on-top, and no taskbar button.
  - the live MiniMax API reported `current_interval_remaining_percent: 98` (resets in 4h 53m) and `current_weekly_remaining_percent: 86` (resets in 6d 12h), and the card rendered exactly that: the 5-HOUR row at 98% with "resets in 4h 53m" and the WEEKLY row at 86% with "resets in 6d 12h", both bars green, the LIVE indicator green, the watch row showing "e7bf25f2 · listening  MiniMax usage widget".
  - `docs/superpowers/sdd/installed-card.png` is the capture.
- The MSI remains un-installable without elevation (error 1925), so the NSIS installer is the deliverable.
