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

