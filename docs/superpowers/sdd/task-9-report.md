# Task 9 report — the alarm: chime, toast, and the episode state machine

**Status:** DONE
**Commit:** `0bbf521` — `feat: add the alarm chime, toast and episode state machine` (empty body, no attribution)

## What I implemented

New module `src-tauri/src/alarm.rs` (public, per ruling R20) with three responsibilities:

### 1. The synthesised chime

- `synthesise_chime() -> Vec<u8>` builds a 44-byte RIFF/WAVE header followed by 16-bit mono PCM samples at 44 100 Hz.
- Constants exported as specified: `REPEAT_INTERVAL` (30 s), `CHIME_SAMPLE_RATE` (44 100), `CHIME_FREQUENCIES` (`[880, 1108, 1318]`), `CHIME_NOTE_MS` (120).
- **Ruling R6 applied**: the 6 ms of silence comes *out of* each note's 120 ms. One note is 5 292 samples, of which the last 264 (6 ms) are silent and the first 5 028 (114 ms) are tone. Three notes = **15 876 samples exactly**, two interior gaps, no trailing gap. The arithmetic and the "why" are documented in the rustdoc on `synthesise_chime` and in an inline comment at the gap site so the next reader does not "fix" it back to an appended gap.
- Per-note envelope: 8 ms attack, 40 ms release, peak amplitude 0.5 (so the sum of the three notes cannot clip).
- `chime_path()` → `%TEMP%\minimax-widget-chime.wav`; `write_chime(&Path)` writes it; `play_chime(&Path)` calls `PlaySoundW(PCWSTR, None, SND_FILENAME | SND_ASYNC)` (the brief's snippet, verified correct) and maps a falsy return to `Err(String)`.

### 2. The Windows toast

- `ensure_app_id() -> Result<(), String>` (ruling R31) calls `windows::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID(PCWSTR)` with `"com.minimaxusage.widget"`. Idempotent via a `static APP_ID_SET: AtomicBool` guard; the error is **returned**, not swallowed.
- `show_toast(title, body) -> Result<(), String>` calls `ensure_app_id()` first, then `notify_rust::Notification::new().app_id("com.minimaxusage.widget").summary(title).body(body).show()`, mapping the error to a `String`.
- `src-tauri/Cargo.toml`: the **only** change is adding `"Win32_UI_Shell"` to the existing `windows` dependency's feature list. No version change, no dependency added or removed:
  `windows = { version = "0.62", features = ["Win32_Media_Audio", "Win32_UI_Shell"] }`
  (Note: the ruling quoted the feature list of tauri's own transitive `windows` dependency; the project's own `windows` line only carried `["Win32_Media_Audio"]`, so `Win32_UI_Shell` was appended to the project's actual list. Verified locally that both `SetCurrentProcessExplicitAppUserModelID` and `PlaySoundW` resolve and link under this exact feature set.)

### 3. The episode state machine

`pub struct AlarmEpisode { turns: u32, ringing: bool, last_chime: Option<Instant>, title: Option<String>, excerpt: String }` with `new()`, `is_ringing()`, `turns()`, `title()`, `excerpt()`, `fire(title, excerpt, now) -> bool`, `due(now) -> bool`, `mark_chimed(now)`, `acknowledge()`, and a `Default` impl.

- `fire` returns `true` only on the transition into ringing (the moment the toast is shown). A second `fire` while ringing increments `turns` and leaves `last_chime` untouched, so the 30 s grid is not pushed out by each new turn.
- `due(now)` is true when ringing and either the chime has never played or `REPEAT_INTERVAL` has elapsed since it last played.
- `acknowledge()` clears the ringing flag, the turn count, the title, the excerpt and `last_chime`.

`src-tauri/src/lib.rs` changed by exactly one line: `pub mod alarm;` inserted in the alphabetical module list.

## TDD Evidence

### RED

The implementation was stripped out of `alarm.rs`, leaving only the constants and the `#[cfg(test)] mod tests` block, then:

```
cd C:/Users/jezre/Documents/proj/mini-widget/.worktrees/minimax-widget/src-tauri && "C:/Users/jezre/.cargo/bin/cargo.exe" test alarm
```

Expected failure — the tests referenced functions and a type that did not exist yet:

```
error[E0425]: cannot find function `synthesise_chime` in this scope
  --> src\alarm.rs:65:21
error[E0433]: cannot find type `AlarmEpisode` in this scope
error[E0425]: cannot find function `show_toast` in this scope
error: could not compile `minimax-usage-widget` (lib test) due to 17 previous errors
```

### GREEN

After restoring the implementation:

```
cd C:/Users/jezre/Documents/proj/mini-widget/.worktrees/minimax-widget/src-tauri && "C:/Users/jezre/.cargo/bin/cargo.exe" test alarm
```

```
running 9 tests
test alarm::tests::acknowledge_clears_everything ... ok
test alarm::tests::due_is_false_when_not_ringing ... ok
test alarm::tests::fire_starts_an_episode ... ok
test alarm::tests::second_fire_does_not_restart_the_timer ... ok
test alarm::tests::chime_is_audible ... ok
test alarm::tests::chime_declares_its_data_length ... ok
test alarm::tests::chime_has_the_expected_duration ... ok
test alarm::tests::chime_starts_with_a_riff_header ... ok
test alarm::tests::toast_failure_is_reported_not_panicked ... ok

test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 78 filtered out
```

### Full suite (before commit)

```
cd C:/Users/jezre/Documents/proj/mini-widget/.worktrees/minimax-widget/src-tauri && "C:/Users/jezre/.cargo/bin/cargo.exe" test
```

```
warning: unused dependency `tauri-plugin-autostart`
warning: unused dependency `tauri-plugin-single-instance`
warning: unused dependency `tauri-plugin-window-state`
warning: `minimax-usage-widget` (manifest) generated 3 warnings
test result: ok. 87 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

Exactly the three expected manifest-level "unused dependency" warnings remain. The `notify-rust` warning is gone because it is now used. No other warnings, no dead-code warnings (the module is `pub`, per R20).

## Manual smoke check (temporary, not committed)

A scratch test (added, run, then removed) exercised the real Windows paths on this machine:

```
path "C:\\Users\\jezre\\AppData\\Local\\Temp\\minimax-widget-chime.wav"
write Ok(())
play Ok(())
bytes Ok(31796)      # 44-byte header + 15876 samples * 2 bytes = 31796
appid Ok(())         # SetCurrentProcessExplicitAppUserModelID succeeds
appid2 Ok(())        # idempotent on the second call
```

The chime file was written, `PlaySoundW` accepted it, and the app id was set successfully and is idempotent.

## Files changed

- `src-tauri/src/alarm.rs` (new, 448 lines) — chime synthesis, WAV header, chime file I/O and playback, app-id branding, toast, `AlarmEpisode`.
- `src-tauri/src/lib.rs` — one line: `pub mod alarm;`.
- `src-tauri/Cargo.toml` — one line: added `"Win32_UI_Shell"` to the `windows` feature list.

## Self-review findings (fixed before commit)

- `warning: unused variable: 'now'` on `fire` — the timestamp is part of the specified interface but the state machine does not need it (the chime grid hangs off `last_chime`, not off the turn). Renamed the parameter to `_now` and documented why the parameter exists.
- `warning: constant 'TONE_MS' is never used` — the constant was a leftover; the tone length is computed as `note_samples() - gap_samples()` so the "silence comes out of the note" rule is expressed in one place. Removed the constant.

## Concerns

- The `fire` timestamp parameter is unused by design. The brief's signature requires it and the interface is preserved, but a caller reading only the implementation may wonder. This is documented in the rustdoc.
- `ensure_app_id` uses a `load`/`store` guard rather than a compare-exchange, so two threads racing could both call `SetCurrentProcessExplicitAppUserModelID`. The Windows API is itself idempotent for the same id (it returns success for a repeated identical id), so this is benign; the alternative would need a `Mutex`.
