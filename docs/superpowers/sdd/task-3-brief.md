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

