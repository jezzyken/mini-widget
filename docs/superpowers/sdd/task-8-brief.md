### Task 8: Tailing the transcript

**Files:**
- Modify: `src-tauri/src/session.rs`

**Interfaces:**
- Consumes: nothing beyond `std::fs` and `std::io`.
- Produces:
  ```rust
  pub const MAX_BUFFER_BYTES: usize = 8 * 1024 * 1024;
  pub const MAX_READ_PER_TICK: u64 = 4 * 1024 * 1024;
  pub const IDLE_TICKS_BEFORE_FLUSH: u32 = 3;

  #[derive(Debug, Clone, PartialEq)]
  pub struct TailResult {
      pub lines: Vec<String>,
      pub missing: bool,   // the file no longer exists
      pub reset: bool,     // the file shrank and was re-read from 0; the lines are historical
  }

  pub struct Tailer {
      pub path: PathBuf,
      pub offset: u64,
      pub buffer: Vec<u8>,
      pub idle_ticks: u32,
      pub suppress: bool,
  }

  impl Tailer {
      pub fn new(path: PathBuf) -> Tailer;      // arms at the current end of the file
      pub fn poll(&mut self) -> TailResult;
  }
  ```
  `Tailer::new` sets `offset` to the file's current length, so turns that completed before arming are never replayed. `poll` reads at most `MAX_READ_PER_TICK` bytes from `offset`, advances `offset` by the number of bytes **actually read**, splits the buffer into `\n`-terminated lines, and holds any trailing partial line. When the file has not grown for `IDLE_TICKS_BEFORE_FLUSH` ticks and the trailing buffer parses as a complete JSON object, the buffer is flushed as one line. If the file is shorter than `offset`, `offset` resets to 0, `suppress` becomes true, and the re-read lines are reported with `reset: true` so the caller can ignore them; `suppress` stays true until the reader has caught up to the end of the file. If the file no longer exists, `missing` is true. If the buffer would exceed `MAX_BUFFER_BYTES`, it is dropped up to the last `\n` and the reader resyncs there.

- [ ] **Step 1: Write the failing tests**

In `src-tauri/src/session.rs`, a `#[cfg(test)] mod tests`, each using a temp file:

- `arming_does_not_replay_old_turns` — write a completing line, then `Tailer::new(path)` → the first `poll()` returns no lines.
- `appended_completion_is_detected_once` — arm, append the completing line, `poll()` → exactly one line; a second `poll()` → no lines.
- `partial_line_does_not_fire` — arm, append half a JSON line without `\n`, `poll()` → no lines.
- `partial_line_fires_when_the_rest_arrives` — append the other half plus `\n`, `poll()` → one line.
- `trailing_buffer_is_flushed_after_three_idle_ticks` — append a complete JSON object with no `\n` → `poll()` three times; the third returns the line.
- `unparseable_buffer_is_not_flushed` — append `{"type":"assis` with no `\n` → three polls → still no lines.
- `shrinking_file_resets_and_suppresses` — arm on a 200-byte file, then replace it with a 40-byte file containing a completing line → `poll()` returns `reset == true` and the caller must not treat those lines as new (assert `reset` is true).
- `offset_advances_by_bytes_actually_read` — arm on an empty file, append 100 bytes, `poll()` → `tailer.offset == 100`.
- `missing_file_is_reported` — arm, delete the file, `poll()` → `missing == true`.
- `oversized_buffer_is_capped` — append 9 MiB with no newline, then a newline and a completing line → `tailer.buffer.len() <= MAX_BUFFER_BYTES` and the completing line is eventually detected.

- [ ] **Step 2: Run the tests to verify they fail**

```bash
cd /c/Users/jezre/Documents/proj/mini-widget/src-tauri
"C:/Users/jezre/.cargo/bin/cargo.exe" test session
```

Expected: FAIL — `cannot find function poll in this scope`.

- [ ] **Step 3: Implement the tailer in `session.rs`**

`poll` sequence: `fs::metadata(&self.path)` — on error return `TailResult { lines: vec![], missing: true, reset: false }`. If `len < self.offset`, set `self.offset = 0`, `self.buffer.clear()`, `self.suppress = true`, and mark this round as a reset. Open the file, `seek` to `self.offset`, and `read` at most `MAX_READ_PER_TICK` bytes into a chunk; add the chunk's length to `self.offset`; append the chunk to `self.buffer`. If `self.buffer.len() > MAX_BUFFER_BYTES`, truncate the buffer to the bytes after the last `\n` (or clear it entirely when there is no `\n`). Split the buffer at the last `\n` into complete lines and a trailing remainder. When `self.offset >= len` and the trailing remainder is non-empty, increment `self.idle_ticks` (reset it to 0 whenever bytes were read); when `self.idle_ticks >= IDLE_TICKS_BEFORE_FLUSH` and the remainder parses as a `serde_json::Value` that is an object, treat the remainder as one more line and clear the buffer. Return the lines.

When `self.suppress` is true and the reader has caught up (`self.offset >= len`), clear `suppress` so subsequent turns are reported normally.

- [ ] **Step 4: Run the tests to verify they pass**

```bash
cd /c/Users/jezre/Documents/proj/mini-widget/src-tauri
"C:/Users/jezre/.cargo/bin/cargo.exe" test session
```

Expected: PASS, 33 tests in the file.

- [ ] **Step 5: Commit**

```bash
git add src-tauri/src/session.rs
git commit -m "feat: tail Claude transcripts by byte offset"
```

---

