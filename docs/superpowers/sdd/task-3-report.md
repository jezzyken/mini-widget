# Task 3 Report — Resolving the MiniMax API key

## What I implemented

`src-tauri/src/key.rs` (new module) with the three-source key resolution the
brief specifies:

- `pub fn resolve(env_key: Option<&str>, config: &Settings, claude_settings: &Path) -> Option<String>`
  — returns the first available of: `env_key` (non-empty), `config.api_key`
  (non-empty), then `env.ANTHROPIC_AUTH_TOKEN` from the Claude settings file.
  Never panics, never returns an empty string.
- `pub fn resolve_default() -> Option<String>` — reads `MINIMAX_WIDGET_KEY`,
  `Settings::load()` and `claude_settings_path()`, then delegates to `resolve`.
- `pub fn claude_settings_path() -> PathBuf` — `%USERPROFILE%\.claude\settings.json`,
  falling back to `std::env::temp_dir()` when `USERPROFILE` is unset.

Private helpers:
- `fn claude_token(path: &Path) -> Option<String>` — reads the file and parses
  it into a `serde_json::Value` (not a typed struct, so one non-string value
  elsewhere in the file cannot poison the whole object), then takes
  `value["env"]["ANTHROPIC_AUTH_TOKEN"]` only if it is a `&str`.
- `fn non_empty(value: Option<&str>) -> Option<&str>` — treats empty (and
  whitespace-only) strings as absent.

`src-tauri/src/lib.rs` changed by exactly one line: `pub mod key;` added above
`pub mod settings;`. The existing `scaffold_builds` test was not touched.

## What I tested and test results

8 new tests in `key::tests`, one per bullet in the brief:
`env_key_wins`, `config_key_beats_claude`, `claude_token_used_last`,
`missing_claude_file_returns_none`, `claude_file_without_env_returns_none`,
`claude_file_without_token_returns_none`, `non_string_token_is_ignored`,
`empty_env_key_is_skipped`.

Each test writes its fixture into its own fresh temp directory (named after the
test, cleared first) so tests never share state.

Full suite result: **15 passed; 0 failed** (1 `scaffold_builds` + 6
`settings::tests::*` + 8 `key::tests::*`), matching the expected test count.

Crate-level warnings: none. The only warnings in the build output are the
pre-existing `unused dependency` manifest warnings for `notify-rust`,
`reqwest`, `tauri-plugin-autostart`, `tauri-plugin-single-instance` and
`tauri-plugin-window-state` — these come from Task 2's pinned dependency set
and are not caused by this task's code (those deps get used by later tasks).

`cargo fmt -- --check` is clean.

## TDD Evidence

### RED

Command (run from `src-tauri` in the worktree):

```
cd /c/Users/jezre/Documents/proj/mini-widget/.worktrees/minimax-widget/src-tauri
"C:/Users/jezre/.cargo/bin/cargo.exe" test key
```

Failing output (abridged — the same `E0425` for each of the 8 call sites):

```
error[E0425]: cannot find function `resolve` in this scope
  --> src\key.rs:78:19
   |
78 |         let key = resolve(None, &config_without_key(), &claude);
   |                   ^^^^^^^ not found in this scope
...
error: could not compile `minimax-usage-widget` (lib test) due to 10 previous errors; 1 warning emitted
```

Why this failure was expected: the test module was written first, with only
`resolve` referenced and no implementation present in `key.rs`, so the
compiler cannot resolve the function under test. This is the exact error the
brief predicted.

### GREEN

Same command after implementing `key.rs`:

```
   Compiling minimax-usage-widget v0.1.0 (...\src-tauri)
    Finished `test` profile [unoptimized + debuginfo] target(s) in 31.04s

running 8 tests
test key::tests::missing_claude_file_returns_none ... ok
test key::tests::env_key_wins ... ok
test key::tests::config_key_beats_claude ... ok
test key::tests::empty_env_key_is_skipped ... ok
test key::tests::non_string_token_is_ignored ... ok
test key::tests::claude_file_without_env_returns_none ... ok
test key::tests::claude_token_used_last ... ok
test key::tests::claude_file_without_token_returns_none ... ok

test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 7 filtered out; finished in 0.02s
```

Full suite before committing:

```
running 15 tests
test tests::scaffold_builds ... ok
test key::tests::missing_claude_file_returns_none ... ok
test key::tests::config_key_beats_claude ... ok
test key::tests::empty_env_key_is_skipped ... ok
test settings::tests::missing_file_yields_defaults ... ok
test key::tests::env_key_wins ... ok
test settings::tests::save_to_creates_parent_directory ... ok
test settings::tests::malformed_json_yields_defaults ... ok
test key::tests::claude_file_without_token_returns_none ... ok
test settings::tests::absent_monitoring_field_defaults_to_true ... ok
test settings::tests::existing_file_is_read ... ok
test key::tests::non_string_token_is_ignored ... ok
test settings::tests::round_trip_preserves_all_fields ... ok

test result: ok. 15 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.03s
```

## Files changed

- `src-tauri/src/key.rs` (new) — module doc comment, `resolve`, `resolve_default`,
  `claude_settings_path`, private `claude_token` and `non_empty`, plus the
  8 tests.
- `src-tauri/src/lib.rs` — one line added: `pub mod key;`

## Self-review findings

- `lib.rs` diff is exactly one line, as ruled. `scaffold_builds` untouched and
  still passing.
- Module is `pub mod key;` (R20), so no `dead_code` warnings from the crate.
- The Claude settings file is parsed as `serde_json::Value` and the token is
  taken with `as_str()`, so `{"env":{"ANTHROPIC_AUTH_TOKEN":123}}` yields
  `None` instead of failing the whole parse — the specific behavior the brief
  asked for in `non_string_token_is_ignored`.
- A missing/unreadable/malformed file yields `None` rather than an error
  (`read_to_string(...).ok()?` / `from_str(...).ok()?`), matching the
  never-panic requirement.
- Whitespace-only strings are treated as absent; I judged this within the
  brief's "treat empty strings as absent" intent and it keeps the
  "never returns an empty string" guarantee robust.
- No extra files, no extra features, no dependency changes.

## Issues or concerns

- None blocking. The only build warnings are the pre-existing
  `unused dependency` manifest warnings for dependencies that later tasks
  will consume; they are outside this task's scope.

## Fix round 1 — finding I2

### What changed

Test-only change in `src-tauri/src/key.rs`. The implementation at
`src-tauri/src/key.rs:61-66` is untouched and still parses the Claude settings
file into `serde_json::Value`.

Two tests were added inside the existing `#[cfg(test)] mod tests` module:

- `src-tauri/src/key.rs:192-215` — `non_string_sibling_in_env_does_not_poison_the_token`.
  Fixture: `{"env":{"ANTHROPIC_AUTH_TOKEN":"sk-cp-claude","OTHER":123}}` →
  asserts `Some("sk-cp-claude")`. This is the **discriminating** case: the
  non-string value lives inside `env`, next to a valid token. Under the
  required `Value` implementation the neighbouring `123` is never looked at;
  under a typed `env: HashMap<String, String>` or `env: Env { ANTHROPIC_AUTH_TOKEN: String }`
  deserialization fails on the `123`, the whole file is lost, and the result
  is `None`.
- `src-tauri/src/key.rs:217-233` — `non_string_sibling_beside_env_does_not_poison_the_token`.
  Fixture: `{"env":{"ANTHROPIC_AUTH_TOKEN":"sk-cp-claude"},"other":123}` →
  asserts `Some("sk-cp-claude")`. This is the reviewer's suggested
  top-level-sibling case. It is kept as a second test (not folded into the
  first) because it does **not** discriminate — serde ignores unknown fields
  by default, so a typed struct passes it too. Its doc comment says so
  explicitly, so nobody later mistakes it for the discriminating guard.

The pre-existing `non_string_token_is_ignored` test (`src-tauri/src/key.rs:180-190`)
is kept unchanged; it covers a different case (the token itself is a
non-string).

### RED — the new test can fail

Temporarily replaced the `serde_json::Value` parse in `claude_token` with a
typed struct (the forbidden implementation):

```rust
#[derive(serde::Deserialize)]
struct ClaudeSettings {
    env: std::collections::HashMap<String, String>,
}
let value: ClaudeSettings = serde_json::from_str(&raw).ok()?;
let token = value.env.get("ANTHROPIC_AUTH_TOKEN")?;
```

Command:

```
cd /c/Users/jezre/Documents/proj/mini-widget/.worktrees/minimax-widget/src-tauri
"C:/Users/jezre/.cargo/bin/cargo.exe" test key
```

Output:

```
running 10 tests
test key::tests::missing_claude_file_returns_none ... ok
test key::tests::config_key_beats_claude ... ok
test key::tests::empty_env_key_is_skipped ... ok
test key::tests::env_key_wins ... ok
test key::tests::claude_token_used_last ... ok
test key::tests::claude_file_without_env_returns_none ... ok
test key::tests::claude_file_without_token_returns_none ... ok
test key::tests::non_string_sibling_in_env_does_not_poison_the_token ... FAILED
test key::tests::non_string_token_is_ignored ... ok
test key::tests::non_string_sibling_beside_env_does_not_poison_the_token ... ok

failures:

---- key::tests::non_string_sibling_in_env_does_not_poison_the_token stdout ----

thread 'key::tests::non_string_sibling_in_env_does_not_poison_the_token' (66568) panicked at src\key.rs:215:9:
assertion `left == right` failed
  left: None
 right: Some("sk-cp-claude")

failures:
    key::tests::non_string_sibling_in_env_does_not_poison_the_token

test result: FAILED. 9 passed; 1 failed; 0 ignored; 0 measured; 18 filtered out; finished in 0.02s

error: test failed, to rerun pass `--lib`
```

Note the shape of the failure: exactly one test fails — the new
discriminating one — while the pre-existing `non_string_token_is_ignored`
and the top-level-sibling test both still pass. That is the proof the new
test separates the required implementation from the forbidden one, and that
the old test did not.

### GREEN — implementation restored

Restored `src-tauri/src/key.rs` from the backup copy (the `serde_json::Value`
parse at `src-tauri/src/key.rs:61-66` is byte-identical to the committed
version) and re-ran the same command:

```
running 10 tests
test key::tests::missing_claude_file_returns_none ... ok
test key::tests::env_key_wins ... ok
test key::tests::empty_env_key_is_skipped ... ok
test key::tests::config_key_beats_claude ... ok
test key::tests::non_string_sibling_in_env_does_not_poison_the_token ... ok
test key::tests::claude_token_used_last ... ok
test key::tests::non_string_sibling_beside_env_does_not_poison_the_token ... ok
test key::tests::claude_file_without_token_returns_none ... ok
test key::tests::claude_file_without_env_returns_none ... ok
test key::tests::non_string_token_is_ignored ... ok

test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 18 filtered out; finished in 0.02s
```

### Full suite

Command:

```
cd /c/Users/jezre/Documents/proj/mini-widget/.worktrees/minimax-widget/src-tauri
"C:/Users/jezre/.cargo/bin/cargo.exe" test
```

Result: `test result: ok. 28 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out`
(lib target; the binary target and doc-tests report 0 tests).

Warnings: the four expected `unused dependency` manifest warnings
(`notify-rust`, `tauri-plugin-autostart`, `tauri-plugin-single-instance`,
`tauri-plugin-window-state`) plus the manifest summary line
("`minimax-usage-widget` (manifest) generated 4 warnings") — the five expected
lines. `Cargo.toml` was not touched and no dependency was removed.

### Commit

`2a48020 test: pin the token survives a non-string sibling value`
(1 file changed, 41 insertions — `src-tauri/src/key.rs` only). No
`Co-Authored-By` trailer, no AI attribution.

### Note on the warning count

The brief expected five `unused dependency` warnings. What the build actually
emits is four such warnings — `notify-rust`, `tauri-plugin-autostart`,
`tauri-plugin-single-instance`, `tauri-plugin-window-state` — plus the
manifest summary line "`minimax-usage-widget` (manifest) generated 4
warnings", i.e. five warning lines in total. `Cargo.toml` was not edited and
no dependency was removed, so the set of unused dependencies is exactly what
the manifest declares.
