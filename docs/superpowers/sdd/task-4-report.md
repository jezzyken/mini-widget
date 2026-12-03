# Task 4 report — the quota API client and its parser

## What I implemented

`src-tauri/src/quota.rs` (new) — the module that talks to MiniMax's quota API
and turns the response into the two rows the card renders.

Public surface, exactly as the brief specifies:

- `pub const PRIMARY_URL` — `https://api.minimax.io/v1/token_plan/remains`
- `pub const FALLBACK_URL` — `https://api.minimax.io/v1/api/openplatform/coding_plan/remains`
- `pub struct QuotaWindow { remaining_percent: u8, status: i32, resets_in_ms: i64, end_time_ms: i64 }`
  with `is_applicable()` (`status == 1 || status == 2`) and `is_exhausted()` (`status == 2`)
- `pub struct Quota { model_name: String, interval: QuotaWindow, weekly: QuotaWindow }`
- `pub fn parse(body: &str) -> Result<Quota, String>`
- `pub async fn fetch(key: &str) -> Result<Quota, String>`
- `pub async fn fetch_with(client: &reqwest::Client, key: &str, urls: &[&str]) -> Result<Quota, String>`

Internals:

- Private wire structs `ApiEnvelope { model_remains, base_resp }`,
  `ApiBase { status_code, status_msg }`, `ApiWindow { … }`. Only the
  `*_remaining_percent` / `*_status` / `*_time` fields are declared; the many
  `*_count` fields are ignored by serde's default unknown-field behaviour, as
  the brief notes.
- `parse` checks `base_resp.status_code != 0` **first** and returns
  `Err("quota api returned status 1004: bad key")`, then finds the entry whose
  `model_name == "general"`, then maps
  `interval ← current_interval_remaining_percent / current_interval_status / remains_time / end_time`
  and `weekly ← current_weekly_remaining_percent / current_weekly_status / weekly_remains_time / weekly_end_time`.
- `fetch_with` tries each URL in order with `Authorization: Bearer <key>` via
  `client.get(url).bearer_auth(key).send()`. A transport error, a non-2xx
  status, a body that cannot be read, or a body that does not parse all move
  on to the next URL. When every URL fails, the error string is the last
  failure (each failure is recorded with its URL in the message).
- `fetch` builds one `reqwest::Client` with a 15 s timeout
  (`REQUEST_TIMEOUT = Duration::from_secs(15)`) and calls `fetch_with` with
  `[PRIMARY_URL, FALLBACK_URL]`.

`src-tauri/src/lib.rs` (modified) — one line added, `pub mod quota;`, placed
alphabetically between `pub mod key;` and `pub mod settings;`. The existing
`scaffold_builds` test and the settings/key tests were not touched.

No dependency was added, removed or re-versioned; `Cargo.toml` was not edited.
No test makes a network call; all eleven are pure functions over fixed JSON
strings, so no async runtime is needed.

## TDD evidence

### RED

Tests were written first, before any implementation existed (only the
`#[cfg(test)] mod tests` block was in `quota.rs`).

Command:

```
cd /c/Users/jezre/Documents/proj/mini-widget/.worktrees/minimax-widget/src-tauri
"C:/Users/jezre/.cargo/bin/cargo.exe" test quota
```

Output (tail):

```
error[E0425]: cannot find function `parse` in this scope
  --> src\quota.rs:95:21
   |
95 |         let quota = parse(&body_with_interval_status(3)).expect("body should parse");
   |                     ^^^^^ not found in this scope
...
error: could not compile `minimax-usage-widget` (lib test) due to 11 previous errors; 1 warning emitted
```

The failure was expected: `parse` did not exist yet. 11 errors, one per test
that calls `parse`; the two that do not (`unknown_extra_fields_are_ignored`
and `missing_percent_field_is_an_error` also call it — all eleven call it).

### GREEN

Command:

```
cd /c/Users/jezre/Documents/proj/mini-widget/.worktrees/minimax-widget/src-tauri
"C:/Users/jezre/.cargo/bin/cargo.exe" test quota
```

Output:

```
running 11 tests
test quota::tests::malformed_json_is_an_error ... ok
test quota::tests::non_zero_status_code_is_an_error ... ok
test quota::tests::missing_percent_field_is_an_error ... ok
test quota::tests::missing_general_bucket_is_an_error ... ok
test quota::tests::empty_model_remains_is_an_error ... ok
test quota::tests::status_three_is_not_applicable ... ok
test quota::tests::status_one_is_normal ... ok
test quota::tests::unknown_extra_fields_are_ignored ... ok
test quota::tests::status_two_is_exhausted ... ok
test quota::tests::parses_the_live_response ... ok
test quota::tests::status_zero_is_not_applicable ... ok

test result: ok. 11 passed; 0 failed; 0 ignored; 0 measured; 15 filtered out; finished in 0.00s
```

### Full suite before commit

```
cd /c/Users/jezre/Documents/proj/mini-widget/.worktrees/minimax-widget/src-tauri
"C:/Users/jezre/.cargo/bin/cargo.exe" test
```

Output (verbatim, test lines):

```
running 26 tests
test quota::tests::empty_model_remains_is_an_error ... ok
test quota::tests::missing_general_bucket_is_an_error ... ok
test quota::tests::malformed_json_is_an_error ... ok
test quota::tests::parses_the_live_response ... ok
test quota::tests::missing_percent_field_is_an_error ... ok
test quota::tests::non_zero_status_code_is_an_error ... ok
test quota::tests::status_three_is_not_applicable ... ok
test quota::tests::status_one_is_normal ... ok
test quota::tests::unknown_extra_fields_are_ignored ... ok
test quota::tests::status_two_is_exhausted ... ok
test quota::tests::status_zero_is_not_applicable ... ok
test tests::scaffold_builds ... ok
test settings::tests::missing_file_yields_defaults ... ok
test key::tests::env_key_wins ... ok
test key::tests::missing_claude_file_returns_none ... ok
test key::tests::empty_env_key_is_skipped ... ok
test key::tests::config_key_beats_claude ... ok
test settings::tests::malformed_json_yields_defaults ... ok
test settings::tests::save_to_creates_parent_directory ... ok
test settings::tests::absent_monitoring_field_defaults_to_true ... ok
test key::tests::claude_token_used_last ... ok
test settings::tests::existing_file_is_read ... ok
test settings::tests::round_trip_preserves_all_fields ... ok
test key::tests::claude_file_without_env_returns_none ... ok
test key::tests::non_string_token_is_ignored ... ok

test result: ok. 26 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.05s
```

`cargo check --lib` also passes with no compiler warnings.

**Test output is pristine.** The only warnings in the build are four
pre-existing manifest warnings from the Cargo.toml linter — `unused dependency
notify-rust`, `tauri-plugin-autostart`, `tauri-plugin-single-instance`,
`tauri-plugin-window-state` — which are dependencies reserved for later tasks
and were present before this task. No `dead_code` warning: `quota` is declared
`pub mod quota;` per R20, so every item in it is reachable from outside the
crate.

## Files changed

- `src-tauri/src/quota.rs` — new, 288 lines (178 implementation, 110 tests)
- `src-tauri/src/lib.rs` — one line added: `pub mod quota;`

## Commits

- `f904ad1` — `feat: add MiniMax quota client and response parser`
- `6adbdb6` — `fix: report the API status message when the error body has no buckets`

The second commit is a self-review refinement, described below.

## Self-review findings

1. **The `base_resp` status check must come first.** The brief says `parse`
   "checks `base_resp.status_code != 0` first and returns `Err(status_msg)`".
   With a strictly-required `model_remains` field, a real MiniMax error body
   that carries only `base_resp` (no buckets) would fail in serde and surface
   "failed to parse quota response: missing field `model_remains`" instead of
   the API's own message — the caller would never see "bad key". Fixed by
   marking `model_remains` `#[serde(default)]` so it deserializes to an empty
   vec, which the existing "no general bucket" check then rejects — the
   status code is genuinely checked first. The empty-vec case still errors,
   so `empty_model_remains_is_an_error` keeps passing. Covered by an extra
   assertion inside the existing `non_zero_status_code_is_an_error` test
   (folded in rather than added as a twelfth test, to hold the mandated count
   of 11 quota tests / 26 crate tests).
2. **`fetch_with`'s failure message.** The brief says the final error must
   "mention the last failure". Each failure is recorded with its URL
   (`"{url} returned HTTP {status}"`, `"{url} request failed: {e}"`,
   `"{url}: failed to read response body: {e}"`), and the last one is what
   the function returns. When the URL list is empty the error says so
   explicitly rather than being silently empty.
3. **Field types.** `remaining_percent` is `u8` per the brief. serde will
   reject a value outside 0–255, which subsumes the API's documented 0–100
   range; a value above 100 would be accepted as-is rather than clamped, since
   the brief specifies no clamping.
4. **`resets_in_ms` / `end_time_ms` are `i64`**, matching the plan's
   interface block. The epoch-millisecond values fit comfortably.
5. No `#[serde(skip)]` was needed on the unused `*_count` fields — they are
   simply not declared, and serde ignores unknown fields by default.
   `unknown_extra_fields_are_ignored` pins that behaviour.
6. Nothing was added beyond the brief: no extra public items, no extra
   files, no helper modules.

## Issues or concerns

- **Concurrent edits to `src-tauri/src/key.rs`.** While I was working, an
  uncommitted change appeared in `src-tauri/src/key.rs` (two new tests:
  `non_string_sibling_in_env_does_not_poison_the_token` and
  `non_string_sibling_beside_env_does_not_poison_the_token`). It is not mine —
  it appeared after my initial read of that file and after my commit, and it
  belongs to a parallel session working on Task 3's review findings. I left it
  completely untouched and committed only `src-tauri/src/quota.rs` and
  `src-tauri/src/lib.rs`. The 26/26 full-suite result above was recorded
  before that edit landed.
  As of the final run, the crate reports 28 tests and **one of the other
  session's tests fails** — its rewrite of `claude_token` into a typed
  `HashMap<String, String>` breaks the very property its own new test
  asserts:

  ```
  running 28 tests
  ...
  test key::tests::non_string_sibling_in_env_does_not_poison_the_token ... FAILED
  ...
  thread 'key::tests::non_string_sibling_in_env_does_not_poison_the_token' panicked at src\key.rs:215:9:
  assertion `left == right` failed
    left: None
   right: Some("sk-cp-claude")

  test result: FAILED. 27 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.04s
  ```

  All 11 `quota::tests::*` pass in that same run
  (`cargo test quota` → `11 passed; 0 failed; 17 filtered out`). The failure
  is entirely in `key.rs`, which I did not touch; the committed version of
  that file (1838d66) parses into `serde_json::Value` and passes everything.
  The controller may want to point whoever owns `key.rs` at this.
- The `fetch`/`fetch_with` functions are the only network-touching code and
  are deliberately untested here (the brief forbids live calls in tests), so
  the HTTP layer itself rests on `reqwest`'s behaviour rather than on a test.
  Task 5's poll controller is the first caller and will exercise it.
