# Task 8 Report — Tailing the transcript

**Status:** DONE
**Commit:** `119a8a8` — `feat: tail Claude transcripts by byte offset`
**Files changed:** `src-tauri/src/session.rs` (only file touched; `src-tauri/src/lib.rs` and `Cargo.toml` unchanged)
**Tests:** 78/78 passing, output pristine apart from the four expected manifest-level unused-dependency warnings

---

## What I implemented

Nothing new was written by me. A previous implementer's work was still uncommitted in the working
tree when I took over (472 insertions / 4 deletions in `src-tauri/src/session.rs`), and my job was
to audit it against the brief, fix what was wrong, and commit it.

**The audit found the implementation correct and complete against every clause of the brief.** I
made no code changes. Details of the clause-by-clause check are in "The audit" below.

The implementation adds a byte-offset transcript tailer to `src-tauri/src/session.rs`:

| Item | Behaviour |
|---|---|
| `pub const MAX_BUFFER_BYTES: usize = 8 * 1024 * 1024` | `session.rs:22` — the cap on the partial-line buffer. |
| `pub const MAX_READ_PER_TICK: u64 = 4 * 1024 * 1024` | `session.rs:26` — the most bytes read in one poll. |
| `pub const IDLE_TICKS_BEFORE_FLUSH: u32 = 3` | `session.rs:30` — idle polls before an unterminated but complete JSON line is flushed. |
| `pub struct TailResult { pub lines: Vec<String>, pub missing: bool, pub reset: bool }` | `session.rs:218-234` — `#[derive(Debug, Clone, PartialEq)]`. |
| `pub struct Tailer { pub path: PathBuf, pub offset: u64, pub buffer: Vec<u8>, pub idle_ticks: u32, pub suppress: bool }` | `session.rs:236-254` — all five fields public, exactly as the brief's Interfaces block specifies. |
| `Tailer::new(path: PathBuf) -> Tailer` | `session.rs:261-271` — arms at the file's **current** length (`metadata().len()`, `unwrap_or(0)`), so turns that completed before arming are never replayed. |
| `Tailer::poll(&mut self) -> TailResult` | `session.rs:280-371` — the read/split/flush cycle. |
| `fn read_chunk(&mut self) -> Option<Vec<u8>>` | `session.rs:373-384` — `File::open` + `seek(SeekFrom::Start(self.offset))` + `file.take(MAX_READ_PER_TICK).read_to_end`. |
| `fn is_json_object(bytes: &[u8]) -> bool` | `session.rs:387-392` — `serde_json::from_slice::<Value>` then `.is_object()`. |

The only non-additive change to pre-existing code is the local `use std::io::Read;` inside
`read_title`, hoisted to the module header as `use std::io::{Read, Seek, SeekFrom};` (`session.rs:11`)
because `read_chunk` needs `Seek`/`SeekFrom` at module scope.

---

## The audit

Every clause of the brief's **Interfaces** block (lines 9-34) and **Step 3** (line 62) was checked
against a specific line of `src-tauri/src/session.rs`.

### Interfaces block, item by item

| Brief clause | Where in the file | Finding |
|---|---|---|
| `pub const MAX_BUFFER_BYTES: usize = 8 * 1024 * 1024` | `session.rs:22` | Matches exactly, including the `usize` type. |
| `pub const MAX_READ_PER_TICK: u64 = 4 * 1024 * 1024` | `session.rs:26` | Matches exactly, including the `u64` type. |
| `pub const IDLE_TICKS_BEFORE_FLUSH: u32 = 3` | `session.rs:30` | Matches exactly, including the `u32` type. |
| `#[derive(Debug, Clone, PartialEq)] pub struct TailResult { lines, missing, reset }` | `session.rs:218-234` | Derives and the three public field names/types match; the field comments carry the brief's own wording ("the file no longer exists" / "the file shrank and was re-read from 0; the lines are historical"). |
| `pub struct Tailer { path, offset, buffer, idle_ticks, suppress }` | `session.rs:236-254` | All five fields present, public, with the brief's types (`PathBuf`, `u64`, `Vec<u8>`, `u32`, `bool`). |
| `pub fn new(path: PathBuf) -> Tailer` | `session.rs:261` | Signature matches the brief verbatim. |
| `pub fn poll(&mut self) -> TailResult` | `session.rs:280` | Signature matches the brief verbatim. |
| "`Tailer::new` sets `offset` to the file's current length" | `session.rs:262` — `std::fs::metadata(&path).map(|meta| meta.len()).unwrap_or(0)` | Correct. A file that does not exist yet arms at 0, which is the only sensible reading (there is no length to arm at). |
| "`poll` reads at most `MAX_READ_PER_TICK` bytes from `offset`" | `session.rs:379-381` — `file.take(MAX_READ_PER_TICK).read_to_end(&mut chunk)` | `Take` caps the read at 4 MiB. |
| "advances `offset` by the number of bytes **actually read**" | `session.rs:312-313` — `let bytes_read = chunk.len() as u64; self.offset += bytes_read;` | Correct. Not the file length, not `MAX_READ_PER_TICK`. |
| "splits the buffer into `\n`-terminated lines, and holds any trailing partial line" | `session.rs:332-341` | The buffer is split at its **last** `\n`; the drained prefix is split on `\n` into complete lines (blank lines skipped), and everything after the last `\n` stays in `self.buffer` as the trailing partial. |
| "When the file has not grown for `IDLE_TICKS_BEFORE_FLUSH` ticks and the trailing buffer parses as a complete JSON **object**, the buffer is flushed as one line." | `session.rs:346-358` | The flush requires `self.offset >= len` (the file has not grown), `self.idle_ticks >= IDLE_TICKS_BEFORE_FLUSH`, **and** `is_json_object(&self.buffer)`. The flushed remainder is pushed as one line and the buffer is cleared. |
| "A buffer that does not parse is NOT flushed." | `session.rs:353` — the `is_json_object` guard is a conjunct, not an alternative | Correct. `is_json_object` returns `false` for malformed JSON, so the buffer is held. Covered by `unparseable_buffer_is_not_flushed`. |
| "If the file is shorter than `offset`: `offset` resets to 0, `buffer` clears, `suppress` becomes true, and the re-read lines are reported with `reset: true`" | `session.rs:294-301` — `if len < self.offset { self.offset = 0; self.buffer.clear(); self.suppress = true; reset = true; }` | All four effects are present. |
| "`suppress` stays true until the reader has caught up to the end of the file." | `session.rs:360-364` — `if self.suppress && self.offset >= len { self.suppress = false; }` | Correct. Also, `reset` is seeded from `self.suppress` at `session.rs:292` (`let mut reset = self.suppress;`), so **every** poll of a multi-poll re-read reports its lines as historical, not just the poll that noticed the shrink. That is the behaviour `a_re_read_that_spans_polls_stays_historical` pins. |
| "If the file no longer exists, `missing` is true." | `session.rs:281-287` (metadata error) and `session.rs:303-310` (the file vanished between the metadata call and the open) | Both paths return `TailResult { lines: Vec::new(), missing: true, reset: false }` — the exact shape the brief specifies in Step 3. |
| "If the buffer would exceed `MAX_BUFFER_BYTES`, it is dropped up to the last `\n` and the reader resyncs there." | `session.rs:318-330` | `rposition(|b| *b == b'\n')`; on a hit the buffer is drained through that newline (keeping the bytes **after** it, i.e. "truncate the buffer to the bytes after the last `\n`"); with no `\n` at all the buffer is cleared. A second guard clears the buffer if a single unterminated line still exceeds the cap, so `buffer.len() <= MAX_BUFFER_BYTES` is an invariant, not a hope. |

### Step 3 sequence, line by line

The brief's Step 3 (line 62) prescribes a specific order of operations. `poll` follows it in the
same order:

1. `fs::metadata(&self.path)` — on error return `TailResult { lines: vec![], missing: true, reset: false }` → `session.rs:281-287`. ✔
2. `if len < self.offset` → offset 0, buffer cleared, `suppress = true`, this round marked as a reset → `session.rs:294-301`. ✔
3. Open the file, seek to `self.offset`, read at most `MAX_READ_PER_TICK` bytes into a chunk; add the chunk's length to `self.offset`; append the chunk to `self.buffer` → `session.rs:303-314`. ✔
4. `if self.buffer.len() > MAX_BUFFER_BYTES`, truncate to the bytes after the last `\n` (or clear it entirely when there is no `\n`) → `session.rs:318-330`. ✔
5. Split the buffer at the last `\n` into complete lines and a trailing remainder → `session.rs:332-341`. ✔
6. "When `self.offset >= len` and the trailing remainder is non-empty, increment `self.idle_ticks` (reset it to 0 whenever bytes were read)" → `session.rs:343-358`.

   The ordering inside this step matters and is correct: the reset on "bytes were read"
   (`session.rs:343-345`) is applied **before** the increment, so a poll that read new bytes and
   landed at EOF counts as the *first* idle tick, not a flush. Had the reset come after the
   increment, `trailing_buffer_is_flushed_after_three_idle_ticks` would need four polls instead of
   three and would contradict the brief's Step 1 ("`poll()` three times; the third returns the line").
   The `self.buffer.is_empty()` branch (`session.rs:346-347`) resets the counter when there is no
   remainder to flush, which is consistent.
7. "when `self.idle_ticks >= IDLE_TICKS_BEFORE_FLUSH` and the remainder parses as a `serde_json::Value` that is an object, treat the remainder as one more line and clear the buffer" → `session.rs:353-357`. ✔
8. "When `self.suppress` is true and the reader has caught up (`self.offset >= len`), clear `suppress`" → `session.rs:362-364`. ✔
9. "Return the lines." → `session.rs:366-370`. ✔

### Things I specifically looked for and did not find

- No `dbg!`, `println!`, `eprintln!`, `todo!`, `unimplemented!`, `TODO`, `FIXME` or `XXX` anywhere
  in `src-tauri/src/session.rs` (grepped) — the output is clean.
- No second implementation of the tailer or a stale copy of the constants.
- The four deleted lines in the diff are all accounted for: `use std::io::Read;` + its blank line
  (hoisted to the module header) and the two lines of the pre-existing `excerpt_is_truncated_and_single_line`
  test discussed below. No production logic from Tasks 6-7 was altered.

### One out-of-scope-looking hunk, and why it stays

The diff also tightens the **pre-existing** Task 6 test `excerpt_is_truncated_and_single_line`
(`session.rs:581-605`): the fixture changed from `"a".repeat(200)`/`"b".repeat(200)` to
`"a".repeat(50)`/`"b".repeat(400)`, and the loose `assert!(chars().count() <= EXCERPT_LIMIT)` became
`assert_eq!(chars().count(), EXCERPT_LIMIT)` plus two whitespace-collapse assertions.

This looks unrelated to tailing, but it is a **deliberate carry-in requirement**, not scope creep:
`progress.md:212` records the controller's ruling for this task —

> "M22 assert the excerpt truncation is exactly `EXCERPT_LIMIT` chars (not merely `<=`) and that the
> collapsed text contains 'second line' with a single space."

with the older fixture the "second line" text never reached the excerpt (it sat past the 140-char
truncation), so the collapse behaviour could not be asserted at all. The new fixture puts it inside
the window. I therefore kept the change. It is also consistent with the brief's own Step 1 wording
for Task 6 (`task-6-brief.md:36`: "a 400-character text with newlines → the result is at most 140
characters and contains no `\n`") — the strengthened test still satisfies that, and asserts more.

The other two carry-ins are the three extra tests the controller required, all present and passing:
`absent_is_sidechain_is_a_completion` (`session.rs:607`), `absent_model_is_a_completion`, and
`stop_sequence_with_synthetic_model_is_not_a_completion` (the real corpus shape, per M24).

### Test inventory (37 in `session.rs`)

- 23 pre-existing from Tasks 6-7.
- 11 tailer tests: the 10 named in the brief's Step 1 (`arming_does_not_replay_old_turns`,
  `appended_completion_is_detected_once`, `partial_line_does_not_fire`,
  `partial_line_fires_when_the_rest_arrives`, `trailing_buffer_is_flushed_after_three_idle_ticks`,
  `unparseable_buffer_is_not_flushed`, `shrinking_file_resets_and_suppresses`,
  `offset_advances_by_bytes_actually_read`, `missing_file_is_reported`,
  `oversized_buffer_is_capped`) plus `a_re_read_that_spans_polls_stays_historical`, which pins the
  multi-poll re-read of a transcript larger than `MAX_READ_PER_TICK`.
- 3 carry-in extras from M22-M24 (the excerpt tightening above plus the two absent-field fixtures
  and the synthetic-model fixture).

The brief's Step 4 says "33 tests in the file"; per the controller's ruling 37 is the correct number
(23 + 11 + 3). I added no tests and removed none.

---

## TDD Evidence

The RED phase happened in the previous attempt and cannot be re-run without destroying the work, so
I demonstrate instead that the tests **bite**: I mutated a behaviour-bearing constant/condition in
the implementation, showed the corresponding test failing, then restored the file and showed the
suite green again. Both mutations were reverted; the final file is byte-identical to the audited
version (verified by `git diff --stat` still reporting `472 insertions(+), 4 deletions(-)` and by the
green full suite).

### Mutation 1 — `IDLE_TICKS_BEFORE_FLUSH: u32 = 3` → `2`

Expected: `trailing_buffer_is_flushed_after_three_idle_ticks` should fail, because with a threshold
of 2 the buffer would be flushed on the *second* poll, so the assertion that the second poll is
still empty would trip.

```
$ sed -i 's/pub const IDLE_TICKS_BEFORE_FLUSH: u32 = 3;/pub const IDLE_TICKS_BEFORE_FLUSH: u32 = 2;/' src/session.rs
$ cargo test session
...
test session::tests::trailing_buffer_is_flushed_after_three_idle_ticks ... FAILED
...
---- session::tests::trailing_buffer_is_flushed_after_three_idle_ticks stdout ----

thread 'session::tests::trailing_buffer_is_flushed_after_three_idle_ticks' (77476) panicked at src\session.rs:904:9:
assertion failed: tailer.poll().lines.is_empty()
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace

failures:
    session::tests::trailing_buffer_is_flushed_after_three_idle_ticks

test result: FAILED. 36 passed; 1 failed; 0 ignored; 0 measured; 41 filtered out; finished in 0.57s
```

The single failing test is exactly the one that pins the idle-tick threshold.

### Mutation 2 — `self.offset += bytes_read;` → `self.offset += MAX_READ_PER_TICK;`

Expected: the "advance by the bytes actually read" rule is the core of the contract, so several
tests should fail — the offset test directly, and the others because the reader would skip past
the bytes it was supposed to read.

```
$ sed -i 's/self.offset += bytes_read;/self.offset += MAX_READ_PER_TICK;/' src/session.rs
$ cargo test session
...
thread 'session::tests::appended_completion_is_detected_once' panicked at src\session.rs:864:9:
a line must not be reported twice

thread 'session::tests::offset_advances_by_bytes_actually_read' panicked at src\session.rs:993:9:
assertion `left == right` failed
  left: 4194304
 right: 100

thread 'session::tests::trailing_buffer_is_flushed_after_three_idle_ticks' panicked at src\session.rs:908:9:
assertion `left == right` failed
  left: 0
 right: 1

thread 'session::tests::shrinking_file_resets_and_suppresses' panicked at src\session.rs:943:9:
the reader has caught up

thread 'session::tests::oversized_buffer_is_capped' panicked at src\session.rs:1037:9:
the completing line must still be detected after the resync

failures:
    session::tests::appended_completion_is_detected_once
    session::tests::offset_advances_by_bytes_actually_read
    session::tests::oversized_buffer_is_capped
    session::tests::shrinking_file_resets_and_suppresses
    session::tests::trailing_buffer_is_flushed_after_three_idle_ticks

test result: FAILED. 32 passed; 5 failed; 0 ignored; 0 measured; 41 filtered out; finished in 0.88s
```

Five tests catch the mutation, which shows the tailer's offset rule is genuinely exercised rather
than incidentally satisfied.

### Restored

```
$ grep -n "IDLE_TICKS_BEFORE_FLUSH: u32\|self.offset +=" src/session.rs
30:pub const IDLE_TICKS_BEFORE_FLUSH: u32 = 3;
313:        self.offset += bytes_read;
$ cargo test
running 78 tests
test result: ok. 78 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.57s
running 0 tests
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
running 0 tests
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

---

## What I tested and the results

- `cargo test` (full crate): **78 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out** in
  0.57 s, plus two doc-test binaries with 0 tests each, both ok. Output pristine apart from the
  four manifest-level unused-dependency warnings.
- `cargo test session`: 37 tests in `session.rs`, all passing.
- `cargo clippy --all-targets`: **no code warnings**. The only output is the four expected
  manifest-level "unused dependency" warnings (`notify-rust`, `tauri-plugin-autostart`,
  `tauri-plugin-single-instance`, `tauri-plugin-window-state`) — later tasks in this project consume
  those crates, so they are left alone.
- `git status --short`: only `M src-tauri/src/session.rs`. `src-tauri/src/lib.rs` and
  `src-tauri/Cargo.toml` are untouched, as the scope requires. `src-tauri/src/lib.rs`'s
  `scaffold_builds` test is untouched and still passes.
- The `warning: in the working copy of 'src-tauri/src/session.rs', LF will be replaced by CRLF the
  next time Git touches it` line is git's line-ending normalisation on this Windows checkout, not an
  error.

---

## Files changed

- `src-tauri/src/session.rs` — +472 / -4 (the tailer, its constants, and its tests).

Commit: `119a8a8` — `feat: tail Claude transcripts by byte offset` (conventional, no `Co-Authored-By`
trailer, no Claude/AI attribution). Only `src-tauri/src/session.rs` was staged.

---

## Self-review findings

- **Completeness:** every Interfaces-block item and every Step 3 clause is implemented and audited
  above. No clause is unaddressed.
- **Quality:** the implementation follows the existing file's style — rustdoc on every public item,
  the same `use std::fs`/`std::io` idioms as the rest of the module, and the same
  `expect(...)`-with-message assertion style as the neighbouring tests.
- **Discipline:** no new dependency, no new file, no change outside `src-tauri/src/session.rs`. The
  three carry-in extras (M22-M24) are in, and nothing beyond the brief's tailer scope was built.
  The only pre-existing test that was touched is `excerpt_is_truncated_and_single_line`, and that
  change is required by the controller's M22 ruling.
- **Testing:** the tests exercise real behaviour against real temp files — arming, appending,
  truncating, deleting — not mocks. The mutation exercise above confirms they bite.

## Issues or concerns

- **None blocking.** One note for the reviewer: the diff contains the M22 excerpt-test tightening
  in addition to the tailer. It is required by `progress.md:212` and is explained above, but it is
  the one hunk in this commit that is not tailer code.
- The `Tailer` is not yet wired into the app; that is later tasks (9-13) and outside this task's
  scope, as the brief states.

---

## Fix round 1 — finding I3

**Status:** DONE
**Commit:** `09d9fa1` — `fix: arm the transcript tailer at EOF when the file appears later`
**Files changed:** `src-tauri/src/session.rs` (only file touched)

### What I changed

The finding was that `Tailer::new` armed at byte 0 when the transcript did not exist yet
(`unwrap_or(0)`), so a transcript that materialised later with a large history was replayed
from the start and reported as new turns.

Three changes, all in `src-tauri/src/session.rs`:

1. **`src-tauri/src/session.rs:28-35`** — new private module constant:

   ```rust
   const OFFSET_UNARMED: u64 = u64::MAX;
   ```

   with a doc comment explaining that a tailer armed on a transcript that does not exist yet
   cannot know where the end of the file will be, so it arms at this sentinel instead of at
   byte 0.

2. **`src-tauri/src/session.rs:280-284`** — `Tailer::new` now uses `.unwrap_or(OFFSET_UNARMED)`
   instead of `.unwrap_or(0)`. The doc comment on `new` was extended to describe the
   missing-file case.

3. **`src-tauri/src/session.rs:311-322`** — the first branch of `Tailer::poll`, right after the
   `metadata()` call and before the shrink-detection logic:

   ```rust
   if self.offset == OFFSET_UNARMED {
       // The transcript appeared after the tailer was armed. Arm it at
       // the end of the file: the history it was created with is not
       // new activity and must not be replayed.
       self.offset = len;
       return TailResult {
           lines: Vec::new(),
           missing: false,
           reset: true,
       };
   }
   ```

   The offset is set to the file's *current* length, so nothing historical is ever read, and
   the poll reports `reset: true` with no lines so the caller treats nothing as new activity.

   The doc comment on `TailResult::reset` (`src-tauri/src/session.rs:234-247`) was extended to
   document this second way `reset` can be set.

### Sentinel vs. a new field

I used the **sentinel**, not a new field. `Tailer` has five public fields (`path`, `offset`,
`buffer`, `idle_ticks`, `suppress`) and is constructed by struct literal only inside
`Tailer::new` — no test or other module builds one by hand — so adding a field would have
compiled. But the sentinel keeps the struct shape and the public field set exactly as they
were, which is what the brief asked for in preference to adding a field. `u64::MAX` cannot
collide with a real byte offset: a transcript of that length does not exist, and `offset` is
always assigned from `metadata().len()` before any read.

### Tests added

In `src-tauri/src/session.rs`'s `#[cfg(test)] mod tests`:

- **`transcript_appearing_later_is_not_replayed` (`src-tauri/src/session.rs:901-928`)** — the
  covering test for the finding. Arms a `Tailer` on a path that does not exist, then creates the
  file with a completing line already in it, polls, and asserts `missing == false`,
  `reset == true`, and `lines.is_empty()` (no history replayed). It then appends a *new* line,
  polls again, and asserts exactly that one line comes back with `reset == false`. It uses the
  existing helpers `temp_root`, `write_file`, `append_to` and `completing_line`.

- **`arming_on_existing_transcript_reads_only_later_lines` (`src-tauri/src/session.rs:930-950`)**
  — the regression guard for the unchanged path. Arms on an existing transcript that already has
  content, appends a *different* line, polls, and asserts only the appended line comes back and
  `reset == false`.

- **`appended_completion_is_detected_once` (`src-tauri/src/session.rs:883-893`)** — extended
  (not duplicated) with `assert!(!result.reset, ...)` to pin the existing behaviour that a line
  appended after arming is new activity.

### RED — before the fix

The new test was written first and run against the unmodified implementation:

```
$ cd src-tauri && C:/Users/jezre/.cargo/bin/cargo.exe test session::tests::
...
test session::tests::arming_on_existing_transcript_reads_only_later_lines ... ok
test session::tests::transcript_appearing_later_is_not_replayed ... FAILED
...
failures:

---- session::tests::transcript_appearing_later_is_not_replayed stdout ----

thread 'session::tests::transcript_appearing_later_is_not_replayed' (74816) panicked at src\session.rs:881:9:
the first poll of a new transcript resets
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace

failures:
    session::tests::transcript_appearing_later_is_not_replayed

test result: FAILED. 38 passed; 1 failed; 0 ignored; 0 measured; 50 filtered out; finished in 0.52s
```

The panic was on the `reset` assertion, the first one to trip; the historical lines were also
returned — `lines` was not empty — because the tailer had been armed at byte 0.

### GREEN — after the fix

```
$ cd src-tauri && C:/Users/jezre/.cargo/bin/cargo.exe test session::
...
test session::tests::transcript_appearing_later_is_not_replayed ... ok
test session::tests::arming_on_existing_transcript_reads_only_later_lines ... ok
test session::tests::appended_completion_is_detected_once ... ok
test session::tests::arming_does_not_replay_old_turns ... ok
test session::tests::shrinking_file_resets_and_suppresses ... ok
test session::tests::a_re_read_that_spans_polls_stays_historical ... ok
test session::tests::offset_advances_by_bytes_actually_read ... ok
test session::tests::missing_file_is_reported ... ok
test session::tests::oversized_buffer_is_capped ... ok
...
test result: ok. 39 passed; 0 failed; 0 ignored; 0 measured; 50 filtered out; finished in 0.57s
```

### Full suite before committing

```
$ cd src-tauri && C:/Users/jezre/.cargo/bin/cargo.exe test
...
test result: ok. 89 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.65s

   Doc-tests minimax_usage_widget_lib

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

89/89 passing. The only compiler output is the four pre-existing manifest-level
unused-dependency warnings that were present before this change; no new warnings were introduced.

### What did not change

- `Tailer::new(path: PathBuf) -> Tailer` and `Tailer::poll(&mut self) -> TailResult` keep their
  exact signatures.
- `TailResult { lines, missing, reset }` keeps its shape and its three fields.
- When the file exists at arm time, `new` still arms at its current length and the first poll
  still returns the lines appended after arming — every pre-existing test passes unchanged.
- While the file is still absent, `poll` still returns `TailResult { lines: vec![], missing: true,
  reset: false }` and leaves the offset alone: the `metadata()` failure branch returns before the
  sentinel check, and the sentinel value is still in place for the next poll.
- The byte-offset discipline is untouched: the offset still advances by bytes actually read, the
  read is still bounded by `MAX_READ_PER_TICK` (4 MiB), and the buffer cap and idle-flush logic
  are unchanged.
- `Tailer` was not wired into the app by this change; that is later tasks (9-13).

### Concerns

- **One subtlety worth flagging to the reviewer.** The `reset: true` returned by the arming poll
  is a *different kind* of reset than the existing `reset` semantics. The existing one means "the
  lines in this result are historical" (the shrink/re-read case). The new one means "nothing was
  read at all, and nothing here should be treated as new activity". The brief mandates
  `reset: true` with empty lines for exactly this poll, and the caller must simply not treat
  anything as a new turn — which holds because `lines` is empty. But a caller that latches
  `reset` into a sticky "ignore all turns until I see a fresh one" state could misbehave, since
  the *next* poll (which does return a genuinely new line) reports `reset: false`. The `Tailer`
  is not yet consumed by any production code in this crate, so there is no live caller to break
  today, but whoever wires it up in tasks 9-13 should treat the arming poll's `reset` as
  "no-op" rather than "sticky".
