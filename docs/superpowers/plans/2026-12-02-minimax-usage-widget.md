# MiniMax Usage Widget Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A frameless, always-on-top Windows widget that shows the MiniMax Token Plan's 5-hour and 7-day remaining quota, polls on its own every 5 minutes, can be paused and resumed, and rings a chime + toast when a chosen Claude Code session finishes a turn.

**Architecture:** A Tauri v2 app. The Rust side owns everything that touches the network, the filesystem, the API key, the alarm and the poll cadence; the webview is a dumb renderer that receives one composed `widget-state` event and draws it. The quota poll runs on a launch-anchored 5-minute tokio tick gated by a persisted `monitoring_enabled` flag; a 2-second tailer reads a Claude transcript by byte offset; a 1-second alarm loop re-plays the chime every 30 s until the alarm is acknowledged.

**Tech Stack:** Rust 2024 (MSVC), Tauri 2.13.0 (`tray-icon` feature), `reqwest` 0.12 (`native-tls` + `json`), `notify-rust` 4.19, `windows` 0.62 (`Win32_Media_Audio`), `tokio` 1 (`time`), plugins `autostart` 2.7 / `window-state` 2.5 / `opener` 2.7 / `single-instance` 2.5. Frontend: vanilla TypeScript + Vite 8, no framework, no new npm dependency.

**Spec:** `docs/superpowers/specs/2026-12-02-minimax-usage-widget-design.md`

## Global Constraints

- Target Windows 11 only. Rust edition 2024, MSVC toolchain. `cargo` lives at `C:\Users\jezre\.cargo\bin\cargo.exe`; the MSVC linker resolves through the registry, so **do not** call `vcvars64.bat`.
- Tauri `2.13.0`. The `tray-icon` feature is **not** a default feature — `tauri = { version = "2", features = ["tray-icon"] }` is mandatory or the tray API will not exist.
- `bundle.identifier` = `com.minimaxusage.widget`. That string is also the config directory (`%APPDATA%\com.minimaxusage.widget`), the `config.json` filename's parent, and the AppUserModelID used for toasts.
- Quota endpoint, called **directly** against `api.minimax.io` — never through the `127.0.0.1:18787` billion-context proxy. Primary `https://api.minimax.io/v1/token_plan/remains`, fallback `https://api.minimax.io/v1/api/openplatform/coding_plan/remains`.
- Only `current_interval_remaining_percent` / `current_weekly_remaining_percent` are rendered. Every `*_count` / `*_total_count` field is ignored.
- Percentages are integers and are rendered exactly as received; the bar is a step function of the last received integer, never interpolated. The countdown is the only continuously-moving value.
- Poll cadence 300 s, anchored at launch. Backoff ladder after consecutive failures: 5 min → 10 min → 20 min → 30 min (capped). Staleness threshold = 2 × 300 s = 600 s.
- Watcher tick 2 s. Alarm chime repeat 30 s. Toast is shown once per alarm episode, never repeated.
- The completion trigger requires **all** of: `type == "assistant"`, `isSidechain != true`, `message.stop_reason == "end_turn"`, `message.model != "<synthetic>"`, and `message.content` is an array containing a block with `"type": "text"`.
- Only main transcripts count: `~/.claude/projects/*/<uuid>.jsonl`, exactly two levels deep. A stem that is not a UUID is rejected.
- Window: 300 × 224, `decorations: false`, `transparent: true`, `alwaysOnTop: true`, `skipTaskbar: true`, `resizable: false`, `shadow: false`.
- Card look: `rgba(18,18,20,0.82)` background, `backdrop-filter: blur(18px)`, `1px solid rgba(255,255,255,0.08)` border, `12px` radius, system font stack, no web fonts. Bar colour: green ≥ 50 % remaining, amber 20–49 %, red < 20 %; an exhausted row is a 0 % red bar.
- No new npm dependencies. Frontend tests run with `node --test` (Node 24 strips TypeScript types natively).
- The API key is read from `MINIMAX_WIDGET_KEY`, then `%APPDATA%\com.minimaxusage.widget\config.json`, then `~/.claude/settings.json` → `env.ANTHROPIC_AUTH_TOKEN`. It is stored plaintext in the user's own profile.
- Commit messages are conventional, with **no** `Co-Authored-By` trailer and **no** Claude/AI attribution.

## Review Focus

These are the failure modes a person using this widget would hit first. Each line is pinned to a test in the task named below.

1. A turn that ends in a tool call, a truncated response, a synthetic local message, or a subagent turn must never ring the alarm. → Task 6.
2. A pasted id that is not a session id (a subagent stem `agent-<hex>`, a typo, a mistyped uuid) must report "session not found" and must leave an already-watching session armed. → Task 7.
3. Launching the app, or rotating the transcript, when turns have already completed must not produce a burst of alarms for old turns. → Task 8.
4. A rejected key (401) or a dropped network must never leave a wrong number on screen: the widget dims, reads `STALE`, keeps the last good values, and backs off. → Tasks 4 and 5.
5. The transcript's last line may be a partial JSON line while the writer is mid-write. A partial line must not fire, and must not be lost when the rest of it arrives. → Task 8.

---

## File structure

```
mini-widget/
├── index.html                     # the card's DOM skeleton
├── package.json                   # name: minimax-usage-widget
├── tsconfig.json                  # from the scaffold, unchanged
├── vite.config.ts                 # from the scaffold; port 1420, ignores **/src-tauri/**
├── src/
│   ├── main.ts                    # event listener, render loop, command calls
│   ├── style.css                  # the dark-glass card
│   ├── format.ts                  # ms → "3h 50m" / "6d 12h"
│   └── format.test.ts             # node --test unit tests for format.ts
├── src-tauri/
│   ├── Cargo.toml
│   ├── build.rs                   # from the scaffold, unchanged
│   ├── tauri.conf.json
│   ├── capabilities/default.json
│   ├── icons/                     # from the scaffold, unchanged
│   └── src/
│       ├── main.rs                # thin entry point (scaffold convention)
│       ├── lib.rs                 # run(), plugins, setup, commands, background loops
│       ├── state.rs               # AppState, view types, indicator, PollController
│       ├── quota.rs               # API client, response types, status mapping
│       ├── key.rs                 # key resolution
│       ├── settings.rs            # the widget's own config file
│       ├── session.rs             # transcript resolution, completion trigger, tailer
│       └── alarm.rs               # WAV synthesis, PlaySoundW, toast, alarm episode
└── docs/superpowers/{specs,plans}/
```

`state.rs` is the one file the spec's source layout did not name; it exists so that `lib.rs` stays a wiring file rather than a 900-line file. `main.rs` remains the thin entry point that the Tauri scaffold generates.

---

### Task 1: Scaffold the app and prove it builds and links

**Files:**
- Create: `package.json`, `index.html`, `tsconfig.json`, `vite.config.ts`, `.gitignore`, `src/main.ts`, `src/style.css`
- Create: `src-tauri/Cargo.toml`, `src-tauri/build.rs`, `src-tauri/tauri.conf.json`, `src-tauri/capabilities/default.json`, `src-tauri/src/main.rs`, `src-tauri/src/lib.rs`, `src-tauri/icons/*`
- Test: `src-tauri/src/lib.rs` (inline `#[cfg(test)] mod tests`)

**Interfaces:**
- Consumes: nothing.
- Produces: a crate named `minimax-usage-widget` with lib target `minimax_usage_widget_lib`, `pub fn run()` in `src-tauri/src/lib.rs`, and `src-tauri/src/main.rs` calling `minimax_usage_widget_lib::run()`. The npm scripts `dev`, `build`, `preview`, `tauri`.

- [ ] **Step 1: Generate the scaffold into a temp directory and copy it in**

The template name is `vanilla-ts` (not `vanilla-typescript`); `--template vanilla-typescript` fails with "not a valid template". The repo already contains `docs/` and `.git/`, so scaffold elsewhere and copy:

```bash
cd /c/Users/jezre/Documents/proj/mini-widget
npm create tauri-app@latest "$TEMP/tauri-scaffold" -- --template vanilla-ts --manager npm --yes
```

A scaffold generated with exactly this command is already present at `C:\Users\jezre\AppData\Local\Temp\tauri-scaffold` — check for it and reuse it rather than regenerating; if it is gone, run the command above to recreate it.

Copy `package.json`, `index.html`, `tsconfig.json`, `vite.config.ts`, `.gitignore`, `src/`, `src-tauri/` into the repo root, leaving `docs/` and `.git/` untouched. Then `npm install`.

- [ ] **Step 2: Write `src-tauri/Cargo.toml` with the exact dependency set**

```toml
[package]
name = "minimax-usage-widget"
version = "0.1.0"
description = "Floating MiniMax Token Plan usage widget"
edition = "2024"

[lib]
name = "minimax_usage_widget_lib"
crate-type = ["staticlib", "cdylib", "rlib"]

[build-dependencies]
tauri-build = { version = "2", features = [] }

[dependencies]
tauri = { version = "2", features = ["tray-icon"] }
tauri-plugin-autostart = "2"
tauri-plugin-window-state = "2"
tauri-plugin-opener = "2"
tauri-plugin-single-instance = "2"
serde = { version = "1", features = ["derive"] }
serde_json = "1"
reqwest = { version = "0.12", default-features = false, features = ["native-tls", "json"] }
tokio = { version = "1", features = ["time"] }
notify-rust = "4"
windows = { version = "0.62", features = ["Win32_Media_Audio"] }

[profile.release]
codegen-units = 1
lto = true
opt-level = "s"
panic = "abort"
strip = true
```

`windows` stays on `0.62` so it unifies with Tauri 2.13's own dependency instead of pulling a second copy. `notify-rust` 4.19 depends on `tauri-winrt-notification` → `windows ^0.62`, so all three land on the same crate.

- [ ] **Step 3: Write `src-tauri/tauri.conf.json`**

Set `productName` to `MiniMax Usage Widget`, `identifier` to `com.minimaxusage.widget`, and the single window to:

```json
"windows": [{
  "label": "main",
  "title": "MiniMax Usage",
  "width": 300,
  "height": 224,
  "decorations": false,
  "transparent": true,
  "alwaysOnTop": true,
  "skipTaskbar": true,
  "resizable": false,
  "shadow": false,
  "visible": true
}]
```

Keep `app.withGlobalTauri: true`, `frontendDist: "../dist"`, `beforeDevCommand: "npm run dev"`, `beforeBuildCommand: "npm run build"`, `devUrl: "http://localhost:1420"`, and the scaffold's `bundle.icon` list. Leave `security.csp` as `null`.

- [ ] **Step 4: Write `src-tauri/capabilities/default.json`**

```json
{
  "$schema": "../gen/schemas/desktop-schema.json",
  "identifier": "default",
  "description": "Capability for the widget window",
  "windows": ["main"],
  "permissions": ["core:default", "core:window:allow-start-dragging", "opener:default"]
}
```

- [ ] **Step 5: Write a placeholder `src-tauri/src/lib.rs` with one passing test**

`lib.rs` holds `pub fn run()` (which does nothing yet) and one `#[cfg(test)] mod tests` with a single `#[test] fn scaffold_builds()` asserting `true`. `src-tauri/src/main.rs` keeps the scaffold's `windows_subsystem = "windows"` attribute and calls `minimax_usage_widget_lib::run()`.

- [ ] **Step 6: Verify the whole dependency tree compiles and links**

```bash
cd /c/Users/jezre/Documents/proj/mini-widget/src-tauri
"C:/Users/jezre/.cargo/bin/cargo.exe" build
```

Expected: `Finished dev profile` with no errors. This is the step that proves the MSVC linker, the `windows` crate's `Win32_Media_Audio` feature, `notify-rust`, and `reqwest`+`native-tls` all build on this machine.

- [ ] **Step 7: Verify the frontend builds**

```bash
cd /c/Users/jezre/Documents/proj/mini-widget
npm run build
```

Expected: `dist/index.html` exists.

- [ ] **Step 8: Commit**

```bash
git add package.json index.html tsconfig.json vite.config.ts .gitignore src src-tauri
git commit -m "feat: scaffold Tauri app with widget dependencies"
```

---

### Task 2: The widget's own config file

**Files:**
- Create: `src-tauri/src/settings.rs`
- Modify: `src-tauri/src/lib.rs` (add `mod settings;`)

**Interfaces:**
- Consumes: nothing.
- Produces:
  ```rust
  #[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
  pub struct Settings {
      #[serde(default)]
      pub api_key: Option<String>,
      #[serde(default = "default_true")]
      pub monitoring_enabled: bool,
      #[serde(default)]
      pub watched_session_id: Option<String>,
  }

  impl Settings {
      pub fn config_dir() -> PathBuf;                  // %APPDATA%\com.minimaxusage.widget
      pub fn config_path() -> PathBuf;                 // config_dir().join("config.json")
      pub fn load() -> Settings;                       // load_from(&config_path())
      pub fn load_from(path: &Path) -> Settings;       // never panics, never errors
      pub fn save(&self) -> Result<(), String>;        // save_to(&config_path())
      pub fn save_to(&self, path: &Path) -> Result<(), String>;
  }
  ```
  `load_from` on a missing file, an unreadable file, or malformed JSON returns the defaults: `api_key: None`, `watched_session_id: None`, `monitoring_enabled: true`. `save_to` creates the parent directory if it does not exist.

- [ ] **Step 1: Write the failing tests**

In `src-tauri/src/settings.rs`, a `#[cfg(test)] mod tests` with these cases, each using a fresh directory under `std::env::temp_dir()`:

- `missing_file_yields_defaults` — `Settings::load_from(&nonexistent)` → `monitoring_enabled == true`, `api_key.is_none()`, `watched_session_id.is_none()`.
- `existing_file_is_read` — write `{"api_key":"sk-cp-x","monitoring_enabled":false,"watched_session_id":"e7bf25f2-dc2b-494a-b1ce-329474f6c67a"}` → `load_from` returns exactly those three values.
- `absent_monitoring_field_defaults_to_true` — write `{"api_key":"sk-cp-x"}` → `monitoring_enabled == true`.
- `malformed_json_yields_defaults` — write `not json` → defaults, no panic.
- `round_trip_preserves_all_fields` — `save_to` then `load_from` → the two `Settings` compare equal.
- `save_to_creates_parent_directory` — save to `<temp>/nested/dir/config.json` → the file exists afterwards.

- [ ] **Step 2: Run the tests to verify they fail**

```bash
cd /c/Users/jezre/Documents/proj/mini-widget/src-tauri
"C:/Users/jezre/.cargo/bin/cargo.exe" test settings
```

Expected: FAIL — `cannot find function load_from in this scope`.

- [ ] **Step 3: Implement `settings.rs`**

`default_true()` is a private `fn default_true() -> bool { true }`. `config_dir()` reads `APPDATA` from the environment and falls back to `std::env::temp_dir()` when it is unset. `load_from` reads the file, `serde_json::from_str`s it, and returns `unwrap_or_default()` on any error — but `unwrap_or_default()` gives `monitoring_enabled: false` because `Default` is derived. **The default for `monitoring_enabled` must be `true`**, so implement `Default` by hand rather than deriving it:

```rust
impl Default for Settings {
    fn default() -> Self {
        Settings { api_key: None, monitoring_enabled: true, watched_session_id: None }
    }
}
```

and drop `#[derive(Default)]`. `save_to` serialises with `serde_json::to_string_pretty`, creates the parent with `std::fs::create_dir_all`, and writes the file.

- [ ] **Step 4: Run the tests to verify they pass**

```bash
cd /c/Users/jezre/Documents/proj/mini-widget/src-tauri
"C:/Users/jezre/.cargo/bin/cargo.exe" test settings
```

Expected: PASS, 6 tests.

- [ ] **Step 5: Commit**

```bash
git add src-tauri/src/settings.rs src-tauri/src/lib.rs
git commit -m "feat: add widget config file with monitoring flag"
```

---

### Task 3: Resolving the MiniMax API key

**Files:**
- Create: `src-tauri/src/key.rs`
- Modify: `src-tauri/src/lib.rs` (add `mod key;`)

**Interfaces:**
- Consumes: `settings::Settings` from Task 2.
- Produces:
  ```rust
  pub fn resolve(env_key: Option<&str>, config: &Settings, claude_settings: &Path) -> Option<String>;
  pub fn resolve_default() -> Option<String>;   // env MINIMAX_WIDGET_KEY, Settings::load(), ~/.claude/settings.json
  pub fn claude_settings_path() -> PathBuf;      // %USERPROFILE%\.claude\settings.json
  ```
  `resolve` returns the first available of: `env_key` (non-empty), `config.api_key` (non-empty), then `env.ANTHROPIC_AUTH_TOKEN` from the Claude settings file. It never panics and never returns an empty string.

- [ ] **Step 1: Write the failing tests**

In `src-tauri/src/key.rs`, a `#[cfg(test)] mod tests` using temp files:

- `env_key_wins` — `resolve(Some("sk-cp-env"), &config_with_key, &claude_with_token)` → `"sk-cp-env"`.
- `config_key_beats_claude` — `resolve(None, &config_with_key, &claude_with_token)` → the config key.
- `claude_token_used_last` — `resolve(None, &empty_config, &claude_with_token)` → the token from the file.
- `missing_claude_file_returns_none` — `resolve(None, &empty_config, &nonexistent)` → `None`.
- `claude_file_without_env_returns_none` — write `{"other":1}` → `None`.
- `claude_file_without_token_returns_none` — write `{"env":{"FOO":"bar"}}` → `None`.
- `non_string_token_is_ignored` — write `{"env":{"ANTHROPIC_AUTH_TOKEN":123}}` → `None` (the file must not fail to parse and lose the whole object).
- `empty_env_key_is_skipped` — `resolve(Some(""), &config_with_key, &claude)` → the config key.

- [ ] **Step 2: Run the tests to verify they fail**

```bash
cd /c/Users/jezre/Documents/proj/mini-widget/src-tauri
"C:/Users/jezre/.cargo/bin/cargo.exe" test key
```

Expected: FAIL — `cannot find function resolve in this scope`.

- [ ] **Step 3: Implement `key.rs`**

Parse the Claude settings file into `serde_json::Value` (not a typed struct, so one non-string value cannot poison the whole object). Read `value["env"]["ANTHROPIC_AUTH_TOKEN"]` and take it only if it is a `&str`. Treat empty strings as absent. `claude_settings_path()` reads `USERPROFILE` and joins `.claude\settings.json`, falling back to `std::env::temp_dir()` when unset.

- [ ] **Step 4: Run the tests to verify they pass**

```bash
cd /c/Users/jezre/Documents/proj/mini-widget/src-tauri
"C:/Users/jezre/.cargo/bin/cargo.exe" test key
```

Expected: PASS, 8 tests.

- [ ] **Step 5: Commit**

```bash
git add src-tauri/src/key.rs src-tauri/src/lib.rs
git commit -m "feat: resolve the MiniMax token plan key"
```

---

### Task 4: The quota API client and its parser

**Files:**
- Create: `src-tauri/src/quota.rs`
- Modify: `src-tauri/src/lib.rs` (add `mod quota;`)

**Interfaces:**
- Consumes: nothing.
- Produces:
  ```rust
  pub const PRIMARY_URL: &str = "https://api.minimax.io/v1/token_plan/remains";
  pub const FALLBACK_URL: &str = "https://api.minimax.io/v1/api/openplatform/coding_plan/remains";

  #[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
  pub struct QuotaWindow {
      pub remaining_percent: u8,
      pub status: i32,
      pub resets_in_ms: i64,
      pub end_time_ms: i64,
  }

  #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
  pub struct Quota {
      pub model_name: String,
      pub interval: QuotaWindow,
      pub weekly: QuotaWindow,
  }

  impl QuotaWindow {
      pub fn is_applicable(&self) -> bool;   // status == 1 || status == 2
      pub fn is_exhausted(&self) -> bool;     // status == 2
  }

  pub fn parse(body: &str) -> Result<Quota, String>;
  pub async fn fetch(key: &str) -> Result<Quota, String>;
  pub async fn fetch_with(client: &reqwest::Client, key: &str, urls: &[&str]) -> Result<Quota, String>;
  ```

  `fetch_with` tries each URL in order with `Authorization: Bearer <key>`; a non-2xx status or a body that fails to parse moves on to the next URL; if every URL fails, the error string mentions the last failure.

- [ ] **Step 1: Write the failing tests**

In `src-tauri/src/quota.rs`, a `#[cfg(test)] mod tests`:

- `parses_the_live_response` — the exact JSON body from the spec's §5 → `model_name == "general"`, `interval.remaining_percent == 95`, `interval.status == 1`, `interval.resets_in_ms == 13807397`, `interval.end_time_ms == 1796186282136`, `weekly.remaining_percent == 97`, `weekly.status == 1`, `weekly.resets_in_ms == 563450922`, `weekly.end_time_ms == 1796735925661`.
- `non_zero_status_code_is_an_error` — a body with `"base_resp":{"status_code":1004,"status_msg":"bad key"}` → `Err`, and the message contains `bad key`.
- `missing_percent_field_is_an_error` — a body with `current_interval_remaining_percent` removed → `Err`.
- `unknown_extra_fields_are_ignored` — the live body plus `"extra_field":123` → `Ok`.
- `empty_model_remains_is_an_error` — `"model_remains":[]` → `Err`.
- `missing_general_bucket_is_an_error` — one entry with `"model_name":"video"` → `Err`.
- `status_three_is_not_applicable` / `status_zero_is_not_applicable` / `status_two_is_exhausted` / `status_one_is_normal` — build a body with the given `current_interval_status` and assert `is_applicable()` and `is_exhausted()`.
- `malformed_json_is_an_error` — `"not json"` → `Err`.

- [ ] **Step 2: Run the tests to verify they fail**

```bash
cd /c/Users/jezre/Documents/proj/mini-widget/src-tauri
"C:/Users/jezre/.cargo/bin/cargo.exe" test quota
```

Expected: FAIL — `cannot find function parse in this scope`.

- [ ] **Step 3: Implement `quota.rs`**

Deserialise into private structs `ApiEnvelope { model_remains: Vec<ApiWindow>, base_resp: ApiBase }`, `ApiBase { status_code: i64, status_msg: String }` and `ApiWindow` carrying the raw fields. `parse` checks `base_resp.status_code != 0` first and returns `Err(status_msg)`, then finds the entry whose `model_name == "general"`, then maps:

- `interval` ← `current_interval_remaining_percent`, `current_interval_status`, `remains_time`, `end_time`
- `weekly` ← `current_weekly_remaining_percent`, `current_weekly_status`, `weekly_remains_time`, `weekly_end_time`

`serde` ignores unknown fields by default, so the many unused `*_count` fields need no `#[serde(skip)]`.

`fetch_with` builds one `reqwest::Client` with a 15 s timeout and calls `client.get(url).bearer_auth(key).send()`. On a 2xx it reads `.text()` and calls `parse`; on any other outcome it records the error and continues to the next URL.

- [ ] **Step 4: Run the tests to verify they pass**

```bash
cd /c/Users/jezre/Documents/proj/mini-widget/src-tauri
"C:/Users/jezre/.cargo/bin/cargo.exe" test quota
```

Expected: PASS, 11 tests.

- [ ] **Step 5: Commit**

```bash
git add src-tauri/src/quota.rs src-tauri/src/lib.rs
git commit -m "feat: add MiniMax quota client and response parser"
```

---

### Task 5: The poll controller and the status indicator

**Files:**
- Create: `src-tauri/src/state.rs`
- Modify: `src-tauri/src/lib.rs` (add `mod state;`)

**Interfaces:**
- Consumes: `quota::Quota`, `quota::QuotaWindow` (Task 4).
- Produces:
  ```rust
  #[derive(Debug, Clone, Copy, PartialEq, Serialize)]
  #[serde(rename_all = "snake_case")]
  pub enum Indicator { Live, Paused, Stale, NoData }

  #[derive(Debug, Clone, Serialize)]
  pub struct RowView {
      pub label: String,          // "5-hour" | "weekly"
      pub remaining_percent: u8,
      pub exhausted: bool,
      pub resets_in_ms: i64,
  }

  pub fn row_from_window(label: &str, window: &QuotaWindow) -> Option<RowView>;

  pub fn compute_indicator(
      monitoring: bool,
      has_quota: bool,
      last_ok: Option<Instant>,
      now: Instant,
  ) -> Indicator;

  pub struct PollController { /* private fields */ }
  impl PollController {
      pub fn new() -> Self;
      pub fn is_enabled(&self) -> bool;
      pub fn set_enabled(&mut self, enabled: bool);
      pub fn next_delay(&self) -> Duration;
      pub fn failures(&self) -> u32;
      pub fn record_success(&mut self);
      pub fn record_failure(&mut self) -> Duration;
  }

  pub struct MonitorState {
      pub controller: PollController,
      pub last_ok: Option<Instant>,
      pub last_error: Option<String>,
  }

  pub const POLL_INTERVAL: Duration = Duration::from_secs(300);
  pub const STALE_AFTER: Duration = Duration::from_secs(600);
  pub const BACKOFF_LADDER: [Duration; 4] = [
      Duration::from_secs(300), Duration::from_secs(600),
      Duration::from_secs(1200), Duration::from_secs(1800),
  ];
  ```

  `compute_indicator` applies this precedence: `!monitoring` → `Paused`; else `!has_quota` → `NoData`; else `last_ok` is `None` or `now - last_ok >= STALE_AFTER` → `Stale`; else `Live`. `row_from_window` returns `None` for a window that is not applicable (`status` 3 or 0), and otherwise builds the `RowView` with `exhausted` taken from `status == 2`.

  `AppState`, `WidgetState`, `WatchView` and `AlarmView` are **not** defined here — they depend on `session::Tailer` (Task 8) and `alarm::AlarmEpisode` (Task 9), which do not exist yet. They are added in Task 10.

- [ ] **Step 1: Write the failing tests**

In `src-tauri/src/state.rs`, a `#[cfg(test)] mod tests`:

- `new_controller_is_enabled_at_base_interval` — `PollController::new()` → `is_enabled()`, `next_delay() == POLL_INTERVAL`, `failures() == 0`.
- `backoff_ladder_advances` — four successive `record_failure()` calls return 300 s, 600 s, 1200 s, 1800 s; a fifth returns 1800 s.
- `success_resets_the_ladder` — after two failures, `record_success()` → `failures() == 0` and `next_delay() == POLL_INTERVAL`.
- `paused_controller_does_not_move_the_ladder` — `set_enabled(false)` then `record_failure()` → `next_delay()` unchanged and `failures() == 0`.
- `resuming_resets_the_ladder` — after two failures, `set_enabled(false)` then `set_enabled(true)` → `next_delay() == POLL_INTERVAL`, `failures() == 0`.
- `indicator_is_paused_when_monitoring_is_off` — `compute_indicator(false, true, Some(Instant::now()), Instant::now())` → `Indicator::Paused`.
- `indicator_is_no_data_without_a_quota` — `compute_indicator(true, false, None, now)` → `Indicator::NoData`.
- `indicator_is_live_for_a_fresh_quota` — `compute_indicator(true, true, Some(now), now)` → `Indicator::Live`.
- `indicator_is_stale_for_an_old_value` — `compute_indicator(true, true, Some(now - STALE_AFTER), now)` → `Indicator::Stale`.
- `indicator_is_stale_after_a_failure` — `compute_indicator(true, true, None, now)` → `Indicator::Stale`.
- `not_applicable_window_is_hidden` — `row_from_window("5-hour", &window_with_status(3))` → `None`.
- `exhausted_window_is_rendered_as_exhausted` — `row_from_window("5-hour", &window_with_status(2))` → `Some` with `exhausted == true`.
- `normal_window_carries_its_percentage` — `row_from_window("weekly", &window_with(97, 1))` → `Some` with `remaining_percent == 97` and `exhausted == false`.

- [ ] **Step 2: Run the tests to verify they fail**

```bash
cd /c/Users/jezre/Documents/proj/mini-widget/src-tauri
"C:/Users/jezre/.cargo/bin/cargo.exe" test state
```

Expected: FAIL — `cannot find function compute_indicator in this scope`.

- [ ] **Step 3: Implement `state.rs`**

`PollController::record_failure` returns the current `next_delay` unchanged when `!enabled`; otherwise it increments `failures` and sets `next_delay = BACKOFF_LADDER[(failures - 1).min(3)]`. `record_success` sets `failures = 0` and `next_delay = POLL_INTERVAL` and does **not** touch `enabled`. `set_enabled(true)` resets the ladder; `set_enabled(false)` only flips the flag.

`compute_indicator` is a free function so it can be tested without constructing the whole app state; Task 10's `build_view` calls it with the live values. `row_from_window` returns `None` for a non-applicable window and otherwise builds the row.

- [ ] **Step 4: Run the tests to verify they pass**

```bash
cd /c/Users/jezre/Documents/proj/mini-widget/src-tauri
"C:/Users/jezre/.cargo/bin/cargo.exe" test state
```

Expected: PASS, 13 tests.

- [ ] **Step 5: Commit**

```bash
git add src-tauri/src/state.rs src-tauri/src/lib.rs
git commit -m "feat: add poll controller and status indicator"
```

---

### Task 6: The completion trigger

**Files:**
- Create: `src-tauri/src/session.rs`
- Modify: `src-tauri/src/lib.rs` (add `mod session;`)

**Interfaces:**
- Consumes: nothing.
- Produces:
  ```rust
  #[derive(Debug, Clone, PartialEq)]
  pub struct Completion { pub excerpt: String }

  pub fn completion_from_line(line: &str) -> Option<Completion>;
  pub fn title_from_line(line: &str) -> Option<String>;
  pub fn excerpt_of(text: &str) -> String;
  pub const EXCERPT_LIMIT: usize = 140;
  ```
  `completion_from_line` returns `Some` only for a line that satisfies **all** of: `type == "assistant"`, `isSidechain` is absent or not `true`, `message.stop_reason == "end_turn"`, `message.model` is absent or not `"<synthetic>"`, and `message.content` is an array containing a block whose `"type"` is `"text"`. The excerpt is that block's text, truncated to 140 characters with newlines collapsed to spaces. `title_from_line` returns the `aiTitle` of a line whose `type == "ai-title"`.

- [ ] **Step 1: Write the failing tests**

In `src-tauri/src/session.rs`, a `#[cfg(test)] mod tests` with a helper that builds a line from a JSON template:

- `end_turn_with_text_is_a_completion` — `{"type":"assistant","isSidechain":false,"message":{"stop_reason":"end_turn","model":"claude-x","content":[{"type":"text","text":"Done — global install only."}]}}` → `Some`, excerpt `"Done — global install only."`.
- `sidechain_is_not_a_completion` — the same line with `"isSidechain":true` → `None`.
- `tool_use_is_not_a_completion` — `"stop_reason":"tool_use"` → `None`.
- `stop_sequence_is_not_a_completion` — `"stop_reason":"stop_sequence"` → `None`.
- `max_tokens_is_not_a_completion` — `"stop_reason":"max_tokens"` → `None`.
- `null_stop_reason_is_not_a_completion` — `"stop_reason":null` → `None`.
- `thinking_only_end_turn_is_not_a_completion` — `"content":[{"type":"thinking","thinking":"hmm"}]` → `None`.
- `synthetic_model_is_not_a_completion` — `"model":"<synthetic>"` with an end_turn and a text block → `None`.
- `non_assistant_entry_is_not_a_completion` — `{"type":"user",...}` → `None`.
- `non_array_content_is_not_a_completion` — `"content":"hello"` → `None`.
- `malformed_line_is_not_a_completion` — `"not json"` → `None`.
- `excerpt_is_truncated_and_single_line` — a 400-character text with newlines → the result is at most 140 characters and contains no `\n`.
- `title_is_extracted` — `{"type":"ai-title","aiTitle":"MiniMax usage widget"}` → `Some("MiniMax usage widget")`.

- [ ] **Step 2: Run the tests to verify they fail**

```bash
cd /c/Users/jezre/Documents/proj/mini-widget/src-tauri
"C:/Users/jezre/.cargo/bin/cargo.exe" test session
```

Expected: FAIL — `cannot find function completion_from_line in this scope`.

- [ ] **Step 3: Implement the trigger in `session.rs`**

Parse each line into a `serde_json::Value`. Use `value.get("type").and_then(Value::as_str)`, `value.get("isSidechain").and_then(Value::as_bool).unwrap_or(false)`, `value.pointer("/message/stop_reason").and_then(Value::as_str)`, `value.pointer("/message/model").and_then(Value::as_str)`, and `value.pointer("/message/content").and_then(Value::as_array)`. Return `None` on any mismatch. `excerpt_of` replaces `\r\n` and `\n` with a space, collapses runs of whitespace to one space, trims, and truncates to `EXCERPT_LIMIT` characters.

- [ ] **Step 4: Run the tests to verify they pass**

```bash
cd /c/Users/jezre/Documents/proj/mini-widget/src-tauri
"C:/Users/jezre/.cargo/bin/cargo.exe" test session
```

Expected: PASS, 13 tests.

- [ ] **Step 5: Commit**

```bash
git add src-tauri/src/session.rs src-tauri/src/lib.rs
git commit -m "feat: detect completed Claude turns in transcripts"
```

---

### Task 7: Resolving a session id to a transcript

**Files:**
- Modify: `src-tauri/src/session.rs`

**Interfaces:**
- Consumes: nothing beyond `std::fs`.
- Produces:
  ```rust
  pub fn projects_root() -> PathBuf;                       // %USERPROFILE%\.claude\projects
  pub fn is_session_id(candidate: &str) -> bool;            // 8-4-4-4-12 hex, case-insensitive
  pub fn resolve_session(root: &Path, id: &str) -> Result<PathBuf, String>;
  pub fn latest_session_id(root: &Path) -> Option<String>;
  pub fn read_title(path: &Path) -> Option<String>;
  pub fn short_id(id: &str) -> String;                      // first 8 characters
  ```
  `resolve_session` searches **exactly** `root/<project-dir>/<id>.jsonl` (one level of project directories, then the file). It rejects an id that is not a UUID with `"not a session id"` and reports `"session not found"` when no file matches. When several project directories hold the same id, the most recently modified file wins. `latest_session_id` scans the same depth-2 shape, ignores stems that are not UUIDs, and returns the stem of the most recently modified file. `read_title` reads at most the first 1 MiB of the file, and returns the **last** `ai-title` entry's `aiTitle` found in it.

- [ ] **Step 1: Write the failing tests**

In `src-tauri/src/session.rs`, a `#[cfg(test)] mod tests`, each building a temp `root` with project directories:

- `uuid_stems_are_recognised` — `is_session_id("e7bf25f2-dc2b-494a-b1ce-329474f6c67a")` → true; `is_session_id("agent-1a2b3c")` → false; `is_session_id("not-a-uuid")` → false; `is_session_id("")` → false.
- `resolves_a_main_transcript` — `root/proj/<uuid>.jsonl` → `resolve_session` returns that path.
- `subagent_stems_are_rejected` — `root/proj/<uuid>/subagents/agent-1a2b3c.jsonl` → `resolve_session(root, "agent-1a2b3c")` → `Err` containing `not a session id`.
- `missing_session_is_an_error` — `resolve_session(root, "<a valid uuid>")` → `Err` containing `session not found`.
- `newest_duplicate_wins` — two project dirs each holding `<uuid>.jsonl`, with the second one written later → `resolve_session` returns the second path.
- `latest_skips_subagent_files` — a main transcript and a newer `subagents/agent-1a2b3c.jsonl` beside it → `latest_session_id` returns the main transcript's uuid.
- `latest_ignores_non_uuid_stems` — a project dir holding `notes.jsonl` → `latest_session_id` → `None`.
- `title_is_the_last_one_in_the_first_mebibyte` — a file whose first `ai-title` is "old" and a later one is "new" → `read_title` returns `"new"`.
- `title_is_none_when_absent` — a file with no `ai-title` → `None`.
- `short_id_is_eight_characters` — `short_id("e7bf25f2-dc2b-...")` → `"e7bf25f2"`.

- [ ] **Step 2: Run the tests to verify they fail**

```bash
cd /c/Users/jezre/Documents/proj/mini-widget/src-tauri
"C:/Users/jezre/.cargo/bin/cargo.exe" test session
```

Expected: FAIL — `cannot find function resolve_session in this scope`.

- [ ] **Step 3: Implement the resolver in `session.rs`**

`resolve_session` iterates `std::fs::read_dir(root)`, keeps only directories, and inside each looks for `<id>.jsonl` — a **direct child**, never a recursive walk. Compare candidates by `metadata.modified()`. `latest_session_id` walks the same depth-2 shape and keeps the newest file whose stem passes `is_session_id`. `read_title` opens the file, reads up to 1 MiB into a buffer, splits it on `\n`, and keeps overwriting a `Option<String>` with each `ai-title` it parses.

- [ ] **Step 4: Run the tests to verify they pass**

```bash
cd /c/Users/jezre/Documents/proj/mini-widget/src-tauri
"C:/Users/jezre/.cargo/bin/cargo.exe" test session
```

Expected: PASS, 23 tests total in the file.

- [ ] **Step 5: Commit**

```bash
git add src-tauri/src/session.rs
git commit -m "feat: resolve Claude session ids to main transcripts"
```

---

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

### Task 10: The app view types and the wiring — plugins, commands and the three background loops

**Files:**
- Modify: `src-tauri/src/state.rs` (add the view types and `AppState`)
- Modify: `src-tauri/src/lib.rs`

**Interfaces:**
- Consumes: `settings` (Task 2), `key` (Task 3), `quota` (Task 4), `state`'s controller and indicator (Task 5), `session` (Tasks 6–8), `alarm` (Task 9).
- Produces, in `src-tauri/src/state.rs`:
  ```rust
  #[derive(Debug, Clone, Copy, PartialEq, Serialize)]
  #[serde(rename_all = "snake_case")]
  pub enum WatchState { NotWatched, Watching, Alarm, Ended, NotFound }

  #[derive(Debug, Clone, Serialize)]
  pub struct WatchView {
      pub state: WatchState,
      pub short_id: Option<String>,
      pub title: Option<String>,
      pub turns: u32,
  }

  #[derive(Debug, Clone, Serialize)]
  pub struct AlarmView {
      pub turns: u32,
      pub title: Option<String>,
      pub excerpt: String,
  }

  #[derive(Debug, Clone, Serialize)]
  pub struct WidgetState {
      pub indicator: Indicator,
      pub interval: Option<RowView>,
      pub weekly: Option<RowView>,
      pub watch: WatchView,
      pub alarm: Option<AlarmView>,
      pub has_key: bool,
      pub monitoring: bool,
  }

  pub struct WatchRuntime {
      pub state: WatchState,
      pub session_id: Option<String>,
      pub path: Option<PathBuf>,
      pub tailer: Option<Tailer>,
      pub title: Option<String>,
  }

  pub struct AppState {
      pub key: Mutex<Option<String>>,
      pub settings: Mutex<Settings>,
      pub quota: Mutex<Option<Quota>>,
      pub monitor: Mutex<MonitorState>,
      pub watch: Mutex<WatchRuntime>,
      pub alarm: Mutex<AlarmEpisode>,
  }

  impl AppState {
      pub fn new(settings: Settings, key: Option<String>) -> AppState;
      pub fn build_view(&self, now: Instant) -> WidgetState;
  }
  ```
  `AppState::new` takes the key as a parameter rather than resolving it, so tests never touch the real `~/.claude/settings.json`. `run()` passes `key::resolve_default()`.

- Produces, in `src-tauri/src/lib.rs`: `pub fn run()` and the Tauri commands
  ```rust
  #[tauri::command] fn get_state(app: AppHandle) -> WidgetState;
  #[tauri::command] fn save_key(app: AppHandle, key: String) -> Result<WidgetState, String>;
  #[tauri::command] fn set_monitoring(app: AppHandle, enabled: bool) -> WidgetState;
  #[tauri::command] fn watch_session(app: AppHandle, session_id: String) -> Result<WidgetState, String>;
  #[tauri::command] fn unwatch_session(app: AppHandle) -> WidgetState;
  #[tauri::command] fn ack_alarm(app: AppHandle) -> WidgetState;
  #[tauri::command] fn latest_session_id(app: AppHandle) -> Option<String>;
  #[tauri::command] fn refresh_now(app: AppHandle) -> Result<(), String>;
  ```
  Tauri converts snake_case command arguments to camelCase in JavaScript, so `session_id` is `sessionId` on the frontend.

  The app emits exactly **one** event, `"widget-state"`, whose payload is a `WidgetState`. (The spec's diagram shows three events — `quota`, `watch`, `alarm`; one composed event removes the need to merge three partial updates on the frontend and is the only deviation from the diagram.)

- [ ] **Step 1: Write the failing tests**

Add to `src-tauri/src/state.rs` a `#[cfg(test)] mod tests` block:

- `paused_indicator_wins_over_a_fresh_quota` — an `AppState` with monitoring off and a fresh quota → `build_view(now).indicator == Indicator::Paused`.
- `build_view_reports_both_quota_rows` — a stored quota → the view's `interval` and `weekly` are `Some`.
- `build_view_omits_a_non_applicable_row` — a quota whose weekly window has `status = 3` → the view's `weekly` is `None` and `interval` is `Some`.
- `build_view_reports_the_short_id_and_turns` — a watch runtime with `session_id = Some("e7bf25f2-dc2b-…")` and `state = Watching` → the view's `watch.short_id == Some("e7bf25f2")` and `watch.state == WatchState::Watching`.
- `alarm_wins_over_the_watch_state` — the watch state is `Ended` and the alarm is ringing → the view's `watch.state == WatchState::Alarm` and `view.alarm.is_some()`.
- `watching_a_session_does_not_change_the_monitor` — enabling a watch leaves `monitor.controller.is_enabled()` and `monitor.controller.next_delay()` untouched.

- [ ] **Step 2: Run the tests to verify they fail**

```bash
cd /c/Users/jezre/Documents/proj/mini-widget/src-tauri
"C:/Users/jezre/.cargo/bin/cargo.exe" test state
```

Expected: FAIL — `cannot find function build_view in this scope`.

- [ ] **Step 3: Implement the view types in `state.rs`**

`build_view` assembles the `WidgetState`: the indicator from `compute_indicator(monitoring, quota.is_some(), last_ok, now)`; the two rows from the stored quota via `row_from_window("5-hour", &q.interval)` and `row_from_window("weekly", &q.weekly)`; the watch view from the watch runtime, with `WatchState::Alarm` taking precedence over every other watch state; and the alarm view present only while the alarm is ringing.

- [ ] **Step 4: Implement `lib.rs`**

`run()` registers, in order: `tauri_plugin_single_instance::init(|app, _args, _cwd| { focus the main window })`, `tauri_plugin_window_state::Builder::default().build()`, `tauri_plugin_opener::init()`, `tauri_plugin_autostart::init(MacosLauncher::LaunchAgent, None)`. Then `.manage(AppState::new(Settings::load(), key::resolve_default()))`, then `.setup(...)`, then `.invoke_handler(tauri::generate_handler![...])`.

`setup` creates the tray (Task 14), writes the chime file to `%TEMP%`, spawns the three loops, and emits the initial state.

**Poll loop** — `tauri::async_runtime::spawn`, using `tokio::time::interval(POLL_INTERVAL)` created once (which anchors the ticks to launch) with `MissedTickBehavior::Delay`. Each tick: read `controller.is_enabled()`; if false, `continue` without a request and without touching the ladder. Otherwise, if a backoff deadline is in the future, `continue`. Otherwise read the key; if there is no key, emit the state with `has_key == false` and `continue`. Otherwise call `quota::fetch(&key)`; on success store the quota, set `last_ok = Some(now)`, `controller.record_success()`, clear the backoff deadline; on failure set `last_error`, `controller.record_failure()`, and set the backoff deadline to `now + controller.next_delay()`.

**Watch loop** — `tauri::async_runtime::spawn`, `tokio::time::interval(Duration::from_secs(2))`. Each tick: take the watch runtime out of the mutex. If it has a tailer, call `tailer.poll()`. If `result.missing`, set the watch state to `Ended` (and leave the tailer in place — the alarm is untouched by this). If `result.reset`, ignore the lines for alarm purposes. Otherwise, for each line: if `session::title_from_line(&line)` yields a title, update the stored title; if `session::completion_from_line(&line)` yields a completion, fire the alarm (see below). Put the runtime back.

**Firing the alarm** — when a completion is detected: lock the alarm, call `alarm.fire(title, completion.excerpt, Instant::now())`; if it returned `true`, this is a new episode → play the chime immediately and show the toast once. Then emit the new `widget-state`.

**Alarm loop** — `tauri::async_runtime::spawn`, `tokio::time::interval(Duration::from_secs(1))`. Each tick: lock the alarm, check `alarm.due(Instant::now())`; if true, `alarm.mark_chimed(now)` and remember that a chime is due; drop the lock; if a chime is due, call `alarm::play_chime(&chime_path)` and ignore a failure (the alarm still shows on the card).

- [ ] **Step 5: Implement the commands**

Each command locks the state it needs, mutates it, and returns `app.state::<AppState>().build_view(Instant::now())`; the caller then emits `"widget-state"`.

- `save_key` — trims the key, writes it into `settings.api_key`, saves the settings, sets `state.key`, and returns the view. It must **not** re-enable monitoring.
- `set_monitoring` — calls `controller.set_enabled(enabled)` and persists `monitoring_enabled` into the settings. When `enabled` is true the ladder is reset.
- `watch_session` — trims the id; calls `session::resolve_session(&session::projects_root(), &id)`. On error, returns `Err(message)` **without** touching an existing watch. On success: builds a `Tailer::new(path)` (arming at EOF), reads the title with `session::read_title`, stores the id, path, tailer and title, sets the state to `Watching`, persists `watched_session_id`, and returns the view. A watch restored from the settings at startup goes through the same path, so it also arms at EOF.
- `unwatch_session` — clears the id, path, tailer and title, sets the state to `NotWatched`, persists `watched_session_id = None`, and **also acknowledges the alarm**.
- `ack_alarm` — calls `alarm.acknowledge()` and returns the view. It is idempotent.
- `refresh_now` — performs exactly one `quota::fetch` with the current key, stores the result on success, calls `controller.record_success()`, and **does not** change `controller.is_enabled()`. It returns `Err` when there is no key or the fetch failed.

- [ ] **Step 6: Verify the build and the existing tests**

```bash
cd /c/Users/jezre/Documents/proj/mini-widget/src-tauri
"C:/Users/jezre/.cargo/bin/cargo.exe" test
```

Expected: every test from Tasks 2–9 passes and the crate compiles.

- [ ] **Step 7: Commit**

```bash
git add src-tauri/src/lib.rs src-tauri/src/state.rs
git commit -m "feat: add widget view types, commands and background loops"
```

---

### Task 11: The duration formatter

**Files:**
- Create: `src/format.ts`
- Create: `src/format.test.ts`

**Interfaces:**
- Consumes: nothing.
- Produces: `export function formatDuration(ms: number): string` in `src/format.ts`.

- [ ] **Step 1: Write the failing test**

`src/format.test.ts`, using `node:test` and `node:assert/strict`:

```ts
import { test } from 'node:test'
import assert from 'node:assert/strict'
import { formatDuration } from './format.ts'

test('formats hours and minutes', () => {
  assert.equal(formatDuration(13807397), '3h 50m')
})
test('formats days and hours', () => {
  assert.equal(formatDuration(563450922), '6d 12h')
})
test('formats zero', () => {
  assert.equal(formatDuration(0), '0h 0m')
})
test('clamps negatives to zero', () => {
  assert.equal(formatDuration(-1), '0h 0m')
})
test('clamps beyond seven days', () => {
  assert.equal(formatDuration(8 * 24 * 60 * 60 * 1000), '7d 0h')
})
```

- [ ] **Step 2: Run the test to verify it fails**

```bash
cd /c/Users/jezre/Documents/proj/mini-widget
node --test src/format.test.ts
```

Expected: FAIL — `Cannot find module './format.ts'`.

- [ ] **Step 3: Implement `format.ts`**

```ts
const CAP_MS = 7 * 24 * 60 * 60 * 1000

export function formatDuration(ms: number): string {
  const clamped = Math.min(Math.max(ms, 0), CAP_MS)
  const totalMinutes = Math.floor(clamped / 60000)
  const days = Math.floor(totalMinutes / 1440)
  const hours = Math.floor((totalMinutes - days * 1440) / 60)
  if (days > 0) return `${days}d ${hours}h`
  return `${hours}h ${totalMinutes % 60}m`
}
```

- [ ] **Step 4: Run the test to verify it passes**

```bash
cd /c/Users/jezre/Documents/proj/mini-widget
node --test src/format.test.ts
```

Expected: PASS, 5 tests.

- [ ] **Step 5: Commit**

```bash
git add src/format.ts src/format.test.ts
git commit -m "feat: add duration formatter with unit tests"
```

---

### Task 12: The card — quota rows, bars, countdowns and the status indicator

**Files:**
- Modify: `index.html`
- Modify: `src/main.ts`
- Modify: `src/style.css`

**Interfaces:**
- Consumes: the `"widget-state"` event and the `get_state` command from Task 10; `formatDuration` from Task 11.
- Produces: the rendered card. The frontend holds one `WidgetState` and the `Date.now()` at which it arrived, so the countdowns can tick locally.

- [ ] **Step 1: Write the DOM in `index.html`**

A single `#card` element containing, in order: a `.card-header` with the title, the `.indicator` (a dot plus a label), and the `#monitor-toggle` button; a `#rows` container; a `#watch-row` container; and a `#setup` form (a masked `#key-input` and a `#save-key` button) that is hidden unless there is no key.

`#card` carries `data-tauri-drag-region="deep"`. Tauri treats a bare attribute as "this element only" and `"deep"` as "this element and its subtree"; with `"deep"` the `<button>` and `<input>` descendants still block the drag, because Tauri's drag script refuses to start a drag from a clickable element.

- [ ] **Step 2: Write `src/style.css`**

`html` and `body` get `background: transparent; margin: 0; overflow: hidden;` — required for the transparent window. `#card` gets `width: 300px; height: 224px; box-sizing: border-box; padding: 10px 12px; border-radius: 12px; background: rgba(18,18,20,0.82); backdrop-filter: blur(18px); border: 1px solid rgba(255,255,255,0.08); color: #e8e8ea; font-family: system-ui, -apple-system, "Segoe UI", sans-serif; display: flex; flex-direction: column; gap: 6px;`.

Add `.card.dim { opacity: 0.55; }` for the not-live state, `.bar { height: 6px; border-radius: 3px; background: rgba(255,255,255,0.10); }` with `.bar > i { display: block; height: 100%; border-radius: 3px; }` and `.bar.green > i { background: #3fb950; }`, `.amber > i { background: #d29922; }`, `.red > i { background: #f85149; }`. The bar fill width is set inline as a percentage. Add `.indicator.live`, `.paused`, `.stale`, `.no_data` colour rules for the dot. Add a `@keyframes alarm-pulse` animation applied to `.watch-row.alarming`.

- [ ] **Step 3: Write `src/main.ts`**

Import `invoke` from `@tauri-apps/api/core` and `listen` from `@tauri-apps/api/event`, plus `formatDuration` from `./format`.

Define the TypeScript mirrors of the Rust view types:

```ts
type Indicator = 'live' | 'paused' | 'stale' | 'no_data'
type WatchState = 'not_watched' | 'watching' | 'alarm' | 'ended' | 'not_found'
interface RowView { label: string; remaining_percent: number; exhausted: boolean; resets_in_ms: number }
interface WatchView { state: WatchState; short_id: string | null; title: string | null; turns: number }
interface AlarmView { turns: number; title: string | null; excerpt: string }
interface WidgetState { indicator: Indicator; interval: RowView | null; weekly: RowView | null; watch: WatchView; alarm: AlarmView | null; has_key: boolean; monitoring: boolean }
```

Keep `let current: WidgetState | null` and `let receivedAt = Date.now()`. `render(state)` rebuilds the rows, the indicator, and the watch row. A quota row is drawn as: the label, a bar whose fill width is `remaining_percent` (or 0 when `exhausted`), the percentage text, and the countdown line `resets in <formatDuration(remaining)>`. The countdown is recomputed every second from `resets_in_ms - (Date.now() - receivedAt)`; when it reaches 0 the row shows `resetting…` with no percentage.

The bar colour is green at `remaining_percent >= 50`, amber from 20 to 49, and red below 20.

`#card` gets the `dim` class whenever `state.indicator !== 'live'`.

The `#monitor-toggle` button shows `⏸` when `state.monitoring` is true and `▶` otherwise, and its click handler calls `invoke('set_monitoring', { enabled: !state.monitoring })`.

The `#setup` form is shown only when `state.has_key` is false; saving calls `invoke('save_key', { key })` with the value of `#key-input`.

`listen<WidgetState>('widget-state', (event) => { current = event.payload; receivedAt = Date.now(); render(current) })` and an initial `invoke<WidgetState>('get_state')`.

A `setInterval` of 1000 ms re-renders only the countdown text, using the stored `current` and `receivedAt`.

**Acknowledgement.** Attach the acknowledgement to `mousedown`, not `click`: Tauri's drag script calls `e.stopImmediatePropagation()` on the document's `mousedown` listener and then starts a modal window drag, so the `mouseup` never reaches the page and a `click` event is never generated on a drag region. A `mousedown` listener on `#card` runs *before* the document's bubble-phase listener, so it always fires. So:

```ts
document.getElementById('card')!.addEventListener('mousedown', () => {
  invoke('ack_alarm')
})
```

- [ ] **Step 4: Verify the build**

```bash
cd /c/Users/jezre/Documents/proj/mini-widget
npm run build
```

Expected: `dist/index.html` exists and `tsc` reports no errors.

- [ ] **Step 5: Commit**

```bash
git add index.html src/main.ts src/style.css
git commit -m "feat: render the quota card with bars, countdowns and indicator"
```

---

### Task 13: The watch row, the alarm state and the setup state

**Files:**
- Modify: `index.html`
- Modify: `src/main.ts`
- Modify: `src/style.css`

**Interfaces:**
- Consumes: the commands `watch_session`, `unwatch_session`, `ack_alarm`, `latest_session_id` from Task 10; the `WatchView` and `AlarmView` payloads.
- Produces: the five watch-row states and the setup form.

- [ ] **Step 1: Write the watch row markup**

`#watch-row` contains, in the `not_watched` state: a `#session-input` (text input), a `#watch-btn` ("Watch"), a `#latest-btn` ("Use latest"), and an `#unwatch-btn` (hidden). In the `watching` state: `<span id="watch-label">` showing `short_id · listening`, plus `#unwatch-btn` ("×"). In the `alarm` state: `<span id="watch-label">🔔 ALARM — N turns finished</span>` plus `#stop-alarm-btn` ("Stop"). In the `ended` state: `session ended` plus a `#watch-again-btn`. In the `not_found` state: `session not found` plus the input.

- [ ] **Step 2: Write the state machine in `src/main.ts`**

`renderWatch(view: WatchView, alarm: AlarmView | null)`:

- If `alarm` is not null → the alarm state wins over every other watch state, including `ended`. Show `🔔 ALARM — ${alarm.turns} turns finished`, the session label (`alarm.title ?? short_id`), and the **Stop** button.
- Else switch on `view.state`: `not_watched` → the input and the Watch button; `watching` → `short_id · listening` and the × button; `ended` → `session ended` and Watch again; `not_found` → `session not found` and the input.

Handlers:

- `#watch-btn` and `#watch-again-btn` → `invoke('watch_session', { sessionId: input.value.trim() })`. On `Err`, show the error message in the row (`session not found` / `not a session id`) and **leave any existing watch untouched**.
- `#latest-btn` → `invoke<string | null>('latest_session_id')` → fill `#session-input` with the value. It fills the field only; it does not arm the watcher.
- `#unwatch-btn` → `invoke('unwatch_session')`.
- `#stop-alarm-btn` → `invoke('ack_alarm')`.

- [ ] **Step 3: Write the setup state**

`#setup` is visible only when `state.has_key` is false. It contains a one-line hint ("Enter your MiniMax Token Plan key (sk-cp-…)"), `#key-input` with `type="password"`, and a `#save-key` button whose handler calls `invoke('save_key', { key })`. The input is never pre-filled with a stored key.

- [ ] **Step 4: Verify the build**

```bash
cd /c/Users/jezre/Documents/proj/mini-widget
npm run build
```

Expected: `dist/index.html` exists and `tsc` reports no errors.

- [ ] **Step 5: Commit**

```bash
git add index.html src/main.ts src/style.css
git commit -m "feat: add session watch row, alarm state and key setup"
```

---

### Task 14: The tray icon and its menu

**Files:**
- Modify: `src-tauri/src/lib.rs`

**Interfaces:**
- Consumes: the commands from Task 10; `tauri_plugin_autostart::ManagerExt`; `tauri_plugin_opener::OpenerExt`.
- Produces: a tray icon whose left click toggles the widget and whose right-click menu carries the items below.

- [ ] **Step 1: Build the tray menu in `setup`**

Use `tauri::menu::{Menu, MenuItem, CheckMenuItem}` and `tauri::tray::{TrayIconBuilder, TrayIconEvent, MouseButton, MouseButtonState}`:

| Item id | Kind | Label | Behaviour |
|---|---|---|---|
| `toggle` | MenuItem | "Hide widget" / "Show widget" | toggles the window's visibility |
| `refresh` | MenuItem | "Refresh now" | `invoke`-equivalent: one poll, does not re-enable monitoring |
| `monitoring` | CheckMenuItem | "Monitoring" | checked = `monitoring_enabled`; toggling calls `controller.set_enabled` and persists it |
| `watched` | MenuItem | "Watched session: e7bf25f2 — \"MiniMax usage widget\"" / "Watched session: none" | disabled when nothing is watched; clicking copies the session id to the clipboard |
| `stop-alarm` | MenuItem | "Stop alarm" | enabled only while the alarm is ringing; acknowledges it |
| `console` | MenuItem | "Open MiniMax console" | opens `https://platform.minimax.io/console/usage` |
| `autostart` | CheckMenuItem | "Start with Windows" | reflects `app.autolaunch().is_enabled()`; toggling calls `enable()` / `disable()` |
| `quit` | MenuItem | "Quit" | `app.exit(0)` |

Construct them with `MenuItem::with_id(app, id, text, enabled, None::<&str>)` and `CheckMenuItem::with_id(app, id, text, enabled, checked, None::<&str>)`, then `Menu::with_items(app, &[&toggle, &refresh, ...])`.

The tray icon uses `app.default_window_icon().unwrap().clone()` — the bundle icons are embedded at build time, so no PNG decoding (and therefore no `image-png` feature) is needed.

`TrayIconBuilder::new().icon(...).menu(&menu).tooltip("MiniMax usage").show_menu_on_left_click(false).on_menu_event(...).on_tray_icon_event(...).build(app)`.

- [ ] **Step 2: Wire the handlers**

`on_menu_event` dispatches on `event.id().as_ref()`. `on_tray_icon_event` handles `TrayIconEvent::Click { button, button_state, .. }`: on `MouseButton::Left` with `MouseButtonState::Up`, toggle the window's visibility.

Note that the same handler must **not** also be registered on `tauri::Builder::on_menu_event` — that would run it twice for one click.

- [ ] **Step 3: Keep the tray in sync with the state**

After every state change (poll result, watch change, alarm fire or acknowledge, monitoring toggle) the tray's labels and checkbox states are refreshed: the `toggle` label becomes "Hide widget" or "Show widget"; the `watched` item becomes the disabled "Watched session: none" placeholder when nothing is watched; the `stop-alarm` item is enabled only while the alarm rings; the `monitoring` and `autostart` checkboxes reflect their real state.

Because the menu items are created inside `setup`, keep them in the app state (a `Mutex<Vec<...>>` of the concrete item handles, or the `TrayIcon` handle plus the `Menu` handle) so they can be updated later.

- [ ] **Step 4: Verify the build and the tests**

```bash
cd /c/Users/jezre/Documents/proj/mini-widget/src-tauri
"C:/Users/jezre/.cargo/bin/cargo.exe" test
```

Expected: all tests pass and the crate compiles.

- [ ] **Step 5: Commit**

```bash
git add src-tauri/src/lib.rs src-tauri/src/state.rs
git commit -m "feat: add tray icon and menu"
```

---

### Task 15: Build, verify against the console, and package the installer

**Files:**
- Modify: `docs/superpowers/plans/2026-12-02-minimax-usage-widget.md` (tick the boxes as you go, if you are tracking progress here)

**Interfaces:**
- Consumes: everything above.
- Produces: `src-tauri/target/release/bundle/nsis/*.exe` — an installed build in which the toast is branded as the widget.

- [ ] **Step 1: Run the whole test suite**

```bash
cd /c/Users/jezre/Documents/proj/mini-widget/src-tauri
"C:/Users/jezre/.cargo/bin/cargo.exe" test
cd /c/Users/jezre/Documents/proj/mini-widget
node --test src/*.test.ts
```

Expected: all Rust tests pass and `node --test` reports 5 passing tests.

- [ ] **Step 2: Run the app and check the numbers**

```bash
cd /c/Users/jezre/Documents/proj/mini-widget
npm run tauri dev
```

Compare the 5-hour and weekly percentages in the widget with `https://platform.minimax.io/console/usage`. They must match exactly.

- [ ] **Step 3: Verify the behaviours that have no unit test**

In the running app:

- Drag the widget by its body; the window moves and the card stays put. Restart the app — the position is remembered (`tauri-plugin-window-state`).
- Press ⏸. The indicator reads `PAUSED`, the card dims, the countdown keeps ticking, and no request is made (watch the console's network tab or the app's log). Press **Refresh now** — the numbers update but the indicator **stays** `PAUSED`.
- Paste the current session's id (from `/status`) into the watch row and press **Watch**. The row shows the session's `ai-title`. Press **Use latest** while a subagent transcript is the newest file on disk — it must fill a real uuid, not `agent-<hex>`.
- Finish a turn. The chime plays, the card shows the pulsing alarm state, and the chime repeats every 30 s. Click the card — the alarm stops. In `tauri dev` the toast is expected to be **absent**; the chime is not.
- Finish a second turn while the first alarm is still ringing — the count goes to 2, the 30-second cycle does not restart, and no second toast appears.
- Hide the widget from the tray, then finish a turn — the chime still plays, and showing the card from the tray acknowledges the alarm.
- Restart the app with a watch already configured — it re-arms silently and does not fire for turns that finished while the app was closed.

- [ ] **Step 4: Build the release bundle**

```bash
cd /c/Users/jezre/Documents/proj/mini-widget
npm run tauri build
```

Expected: `src-tauri/target/release/bundle/nsis/*.exe` exists.

- [ ] **Step 5: Install it and re-verify the toast**

Run the installer, launch the widget from the Start menu, and finish a turn. The toast now appears branded as **MiniMax Usage Widget**, not as "Windows PowerShell". Confirm the tray's "Start with Windows" checkbox reflects the real `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` state.

- [ ] **Step 6: Commit**

```bash
git add -A
git commit -m "chore: verify and package the widget installer"
```

---

## Notes for the executor

- **Commands.** `cargo` is at `C:\Users\jezre\.cargo\bin\cargo.exe`. The `PATH` entry was added at User scope, so a *new* shell finds `cargo`; this session's shell does not. Call the absolute path, or open a fresh terminal. Do **not** run `vcvars64.bat` — rustc finds `link.exe` through the registry on its own.
- **Never fabricate a result.** If a step's verification does not produce the expected output, say so and fix it rather than marking the step done.
- **Do not** add a `Co-Authored-By` trailer or any Claude/AI attribution to a commit message.
