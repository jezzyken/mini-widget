### Task 9: The alarm — chime, toast, and the episode state machine

**Files:**
- Create: `src-tauri/src/alarm.rs`
- Modify: `src-tauri/src/lib.rs` (add `mod alarm;`)

**Interfaces:**
- Consumes: `session::Completion` (Task 6).
- Produces:
  ```rust
  pub const REPEAT_INTERVAL: Duration = Duration::from_secs(30);
  pub const CHIME_SAMPLE_RATE: u32 = 44100;
  pub const CHIME_FREQUENCIES: [u32; 3] = [880, 1108, 1318];
  pub const CHIME_NOTE_MS: u32 = 120;

  pub fn synthesise_chime() -> Vec<u8>;
  pub fn chime_path() -> PathBuf;                            // %TEMP%\minimax-widget-chime.wav
  pub fn write_chime(path: &Path) -> Result<(), String>;
  pub fn play_chime(path: &Path) -> Result<(), String>;
  pub fn show_toast(title: &str, body: &str) -> Result<(), String>;

  pub struct AlarmEpisode {
      turns: u32,
      ringing: bool,
      last_chime: Option<Instant>,
      title: Option<String>,
      excerpt: String,
  }
  impl AlarmEpisode {
      pub fn new() -> Self;
      pub fn is_ringing(&self) -> bool;
      pub fn turns(&self) -> u32;
      pub fn title(&self) -> Option<&str>;
      pub fn excerpt(&self) -> &str;
      pub fn fire(&mut self, title: Option<String>, excerpt: String, now: Instant) -> bool;
      pub fn due(&self, now: Instant) -> bool;
      pub fn mark_chimed(&mut self, now: Instant);
      pub fn acknowledge(&mut self);
  }
  ```
  `fire` returns `true` only when the episode **starts** (the toast is shown once, on that transition). A second `fire` while ringing increments `turns` and leaves `last_chime` untouched, so the 30-second grid is not pushed out. `due(now)` is true when the alarm is ringing and either the chime has never played or 30 s have elapsed since the last one. `acknowledge` clears the ringing flag, the turn count, the title, the excerpt and `last_chime`.

- [ ] **Step 1: Write the failing tests**

In `src-tauri/src/alarm.rs`, a `#[cfg(test)] mod tests`:

- `chime_starts_with_a_riff_header` — `synthesise_chime()[0..4] == b"RIFF"` and `[8..12] == b"WAVE"`.
- `chime_declares_its_data_length` — the u32 at offset 40 equals `chime.len() - 44`, and the u32 at offset 4 equals `chime.len() - 8`.
- `chime_is_audible` — the PCM samples are not all zero.
- `chime_has_the_expected_duration` — the sample count is `3 * 120 ms * 44100 / 1000 == 15876`.
- `fire_starts_an_episode` — `fire(...)` → returns true, `is_ringing()`, `turns() == 1`.
- `second_fire_does_not_restart_the_timer` — `fire` at `t0`, `mark_chimed(t0)`, `fire` at `t0 + 5s` → the second `fire` returns false, `turns() == 2`, and `due(t0 + 30s)` is true while `due(t0 + 20s)` is false.
- `due_is_false_when_not_ringing` — `due(now)` on a fresh episode → false.
- `acknowledge_clears_everything` — after a fire, `acknowledge()` → `is_ringing()` false, `turns() == 0`, `excerpt()` empty.
- `toast_failure_is_reported_not_panicked` — `show_toast` must return `Result` and must not panic when Windows drops the toast (call it; either `Ok` or `Err` is acceptable, the test only asserts it returns). This test may briefly display a toast on the test machine — that is expected.

- [ ] **Step 2: Run the tests to verify they fail**

```bash
cd /c/Users/jezre/Documents/proj/mini-widget/src-tauri
"C:/Users/jezre/.cargo/bin/cargo.exe" test alarm
```

Expected: FAIL — `cannot find function synthesise_chime in this scope`.

- [ ] **Step 3: Implement `alarm.rs`**

`synthesise_chime` builds a 16-bit mono PCM buffer at 44 100 Hz: for each of the three frequencies, generate `CHIME_NOTE_MS * 44.1` samples of a sine wave with an amplitude envelope that ramps up over the first 8 ms and ramps down over the last 40 ms, then append 6 ms of silence between notes. Write the standard 44-byte RIFF/WAVE header (PCM format tag 1, one channel, `byte_rate = 88200`, `block_align = 2`, `bits_per_sample = 16`).

`play_chime` calls:

```rust
use windows::core::PCWSTR;
use windows::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_FILENAME};

let wide: Vec<u16> = path.to_string_lossy().encode_utf16().chain(std::iter::once(0)).collect();
let ok = unsafe { PlaySoundW(PCWSTR(wide.as_ptr()), None, SND_FILENAME | SND_ASYNC) }.as_bool();
```

`show_toast` calls `notify_rust::Notification::new().app_id("com.minimaxusage.widget").summary(title).body(body).show()` and maps the error to a `String`.

- [ ] **Step 4: Run the tests to verify they pass**

```bash
cd /c/Users/jezre/Documents/proj/mini-widget/src-tauri
"C:/Users/jezre/.cargo/bin/cargo.exe" test alarm
```

Expected: PASS, 9 tests.

- [ ] **Step 5: Commit**

```bash
git add src-tauri/src/alarm.rs src-tauri/src/lib.rs
git commit -m "feat: add synthesised chime, toast and alarm episode"
```

---

