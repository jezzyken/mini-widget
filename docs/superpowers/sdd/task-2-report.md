# Task 2 Report — The widget's own config file

## What I implemented

### `src-tauri/src/settings.rs` (new)

A single module that owns the widget's persisted configuration — its location, its
schema, and how it is read and written. It knows nothing about what an API key or a
session id *means*, and nothing about polling.

- `pub struct Settings` with `api_key: Option<String>`, `monitoring_enabled: bool`,
  `watched_session_id: Option<String>`.
  Derives `Debug, Clone, PartialEq, Serialize, Deserialize` — **`Default` is NOT derived**
  (see ruling R12); it is implemented by hand so that `monitoring_enabled` defaults to
  `true` rather than `false`:
  ```rust
  impl Default for Settings {
      fn default() -> Self {
          Settings { api_key: None, monitoring_enabled: true, watched_session_id: None }
      }
  }
  ```
- Serde attributes per R13: `#[serde(default)]` on the two `Option<String>` fields and
  `#[serde(default = "default_true")]` on `monitoring_enabled`, with the private
  `fn default_true() -> bool { true }` in the same module.
- `config_dir()` — `%APPDATA%\com.minimaxusage.widget`, falling back to
  `std::env::temp_dir()` when `APPDATA` is unset (the app directory name is appended in
  both cases, so the fallback is `<temp>\com.minimaxusage.widget`).
- `config_path()` — `config_dir().join("config.json")`.
- `load()` / `load_from(path)` — `load_from` never panics and never returns an error:
  an unreadable file falls back to `Settings::default()`, and malformed JSON falls back
  through `serde_json::from_str(..).unwrap_or_default()`, which yields the hand-written
  default (`monitoring_enabled == true`).
- `save()` / `save_to(path)` — `save_to` creates the parent directory
  (`std::fs::create_dir_all`) when it does not exist, serialises with
  `serde_json::to_string_pretty`, and returns `Err(String)` (never a panic, never an
  `io::Error`) on any failure.

### `src-tauri/src/lib.rs` (modified)

One line added: the `settings` module declaration. The existing `run()` and the
`scaffold_builds` test are untouched.

## What I tested and the results

Six new tests in `src-tauri/src/settings.rs`, one per case in the brief, each using its
own fresh directory under `std::env::temp_dir()`
(`minimax_usage_widget_settings_<test_name>`, removed and recreated at the start of the
test so a leftover from a previous run cannot influence the result):

| Test | What it pins down |
| --- | --- |
| `missing_file_yields_defaults` | nonexistent path → `monitoring_enabled == true`, both options `None` |
| `existing_file_is_read` | the three-field JSON → exactly those three values |
| `absent_monitoring_field_defaults_to_true` | `{"api_key":"sk-cp-x"}` → `monitoring_enabled == true` |
| `malformed_json_yields_defaults` | `not json` → defaults, no panic |
| `round_trip_preserves_all_fields` | `save_to` then `load_from` → the two `Settings` are equal |
| `save_to_creates_parent_directory` | save to `<temp>/nested/dir/config.json` → the file exists |

Final full-suite result: **7/7 passing** (the pre-existing `scaffold_builds` plus these
six), output pristine — the only warnings are the five expected cargo "unused dependency"
warnings (`notify-rust`, `reqwest`, and the autostart / single-instance / window-state
plugins), which later tasks consume and which I left alone. `cargo clippy --all-targets`
is also clean apart from those same five.

## TDD Evidence

### RED — before implementation

Command:

```bash
cd /c/Users/jezre/Documents/proj/mini-widget/.worktrees/minimax-widget/src-tauri
"C:/Users/jezre/.cargo/bin/cargo.exe" test settings
```

Relevant failing output:

```
error[E0599]: no method named `load_from` found for struct `settings::Settings` in the current scope
   --> src\settings.rs:125:18
    |
125 |         let loaded = Settings::load_from(&path);
    |                                ^^^^^^^^^ associated function or constant not found in `settings::Settings`
    |
help: there is a method `clone_from` with a similar name
    |
125 -         let loaded = Settings::load_from(&path);
125 +         let loaded = Settings::clone_from(&path);
    |

error[E0599]: no method named `save_to` found for struct `settings::Settings` in the current scope
   --> src\settings.rs:140:18
    |
 31 | pub struct Settings {
    | ------------------- method `save_to` not found for this struct
...
140 |         settings.save_to(&path).expect("save_to failed");
    |                  ^^^^^^^ method not found in `settings::Settings`

error: could not compile `minimax-usage-widget` (lib test) due to 7 previous errors; 1 warning emitted
```

Why this failure was expected: at that point `settings.rs` contained only the struct
definition and the test module — the `impl Settings` block with `load_from` / `save_to`
(and the `Default` impl) did not exist yet, so the compiler could not resolve the calls
the tests make. The brief predicts exactly this (`cannot find function load_from in this
scope`).

### GREEN — after implementation

Command (same as above):

```bash
cd /c/Users/jezre/Documents/proj/mini-widget/.worktrees/minimax-widget/src-tauri
"C:/Users/jezre/.cargo/bin/cargo.exe" test settings
```

Relevant passing output:

```
running 6 tests
test settings::tests::missing_file_yields_defaults ... ok
test settings::tests::save_to_creates_parent_directory ... ok
test settings::tests::malformed_json_yields_defaults ... ok
test settings::tests::absent_monitoring_field_defaults_to_true ... ok
test settings::tests::round_trip_preserves_all_fields ... ok
test settings::tests::existing_file_is_read ... ok

test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 1 filtered out; finished in 0.02s
```

Full suite before committing (`cargo test`, no filter):

```
running 7 tests
test tests::scaffold_builds ... ok
test settings::tests::missing_file_yields_defaults ... ok
test settings::tests::save_to_creates_parent_directory ... ok
test settings::tests::existing_file_is_read ... ok
test settings::tests::round_trip_preserves_all_fields ... ok
test settings::tests::malformed_json_yields_defaults ... ok
test settings::tests::absent_monitoring_field_defaults_to_true ... ok

test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
```

7 tests total, matching ruling R17.

## Files changed

- `src-tauri/src/settings.rs` (new)
- `src-tauri/src/lib.rs` (modified — one line added; `run()` and `scaffold_builds` untouched)

No other file was created or modified. No dependency was added.

## Self-review findings

- **`mod settings;` vs `pub mod settings;`** — the brief's file list says "add
  `mod settings;`", but with a private module the compiler emits five `dead_code`
  warnings (`struct Settings is never constructed`, `constant APP_DIR_NAME is never
  used`, `associated items config_dir, config_path, load, save are never used`, …),
  which would break the "pristine output" requirement. Declaring the module `pub`
  makes the already-`pub` items reachable from the crate root and removes every
  dead-code warning. It is still exactly one line added to `lib.rs`, and later tasks
  reach it the same way (`crate::settings::Settings`) either way. Flagging it here
  because it deviates from the brief's literal wording.
- **`config_dir()` fallback shape** — the brief says `config_dir()` "reads `APPDATA`
  from the environment and falls back to `std::env::temp_dir()` when it is unset" without
  saying whether the app directory name is still appended. I append
  `com.minimaxusage.widget` in both branches, so the fallback is
  `<temp>\com.minimaxusage.widget` — the config directory keeps its identity rather
  than collapsing into the temp root.
- `save_to` creates the parent directory only when the path has a non-empty parent
  (a bare relative filename has no directory component), and never panics: every
  failure path returns `Err(String)`.
- No `dbg!`, no commented-out code, no stray prints. Clippy is clean.

## Issues or concerns

Only the `pub mod settings;` note above. Nothing else outstanding; no open questions.
