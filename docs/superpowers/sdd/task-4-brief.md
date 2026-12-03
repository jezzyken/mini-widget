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

