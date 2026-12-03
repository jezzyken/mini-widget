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

