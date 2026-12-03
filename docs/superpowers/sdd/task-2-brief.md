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

