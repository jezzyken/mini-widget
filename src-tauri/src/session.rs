//! Detecting when a watched Claude Code session has finished a turn, and
//! finding the transcript of a session the user names.
//!
//! Claude Code appends one JSON object per line to
//! `~/.claude/projects/<encoded-cwd>/<session-id>.jsonl`. There is no
//! "result" entry type: the signal that the agent has answered lives in
//! `message.stop_reason`, and only the `end_turn` entries that also carry a
//! *text* block hold the agent's final answer. A `end_turn` entry with only
//! a thinking block is an intermediate step, not a finish.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// The maximum length of an excerpt, in characters.
pub const EXCERPT_LIMIT: usize = 140;

/// The maximum number of bytes [`read_title`] reads from the start of a
/// transcript. The largest transcripts are tens of megabytes; the title is
/// written near the beginning.
const TITLE_READ_LIMIT: u64 = 1024 * 1024;

/// The directory under the user's home that holds Claude Code's data.
const CLAUDE_DIR_NAME: &str = ".claude";
/// The directory under `.claude` that holds one directory per project.
const PROJECTS_DIR_NAME: &str = "projects";

/// The model name Claude Code gives to its own synthetic messages.
const SYNTHETIC_MODEL: &str = "<synthetic>";

/// A finished turn: the agent has answered.
#[derive(Debug, Clone, PartialEq)]
pub struct Completion {
    /// The agent's final answer, shortened for display.
    pub excerpt: String,
}

/// Decides whether a transcript line means the agent has finished its turn.
///
/// A line is a completion only when it is an assistant entry that is not a
/// sidechain, whose message stopped with `end_turn`, that was not produced
/// by Claude Code itself, and whose content carries a text block — that text
/// block is the agent's final answer. Every other line, including the
/// malformed ones, is not a completion.
pub fn completion_from_line(line: &str) -> Option<Completion> {
    let value: serde_json::Value = serde_json::from_str(line).ok()?;

    if value.get("type").and_then(serde_json::Value::as_str) != Some("assistant") {
        return None;
    }

    if value
        .get("isSidechain")
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(false)
    {
        return None;
    }

    if value.pointer("/message/stop_reason").and_then(serde_json::Value::as_str) != Some("end_turn") {
        return None;
    }

    if value.pointer("/message/model").and_then(serde_json::Value::as_str) == Some(SYNTHETIC_MODEL) {
        return None;
    }

    let content = value
        .pointer("/message/content")
        .and_then(serde_json::Value::as_array)?;

    let text = content
        .iter()
        .find(|block| block.get("type").and_then(serde_json::Value::as_str) == Some("text"))
        .and_then(|block| block.get("text"))
        .and_then(serde_json::Value::as_str)?;

    Some(Completion {
        excerpt: excerpt_of(text),
    })
}

/// Reads the title Claude Code attaches to a session.
pub fn title_from_line(line: &str) -> Option<String> {
    let value: serde_json::Value = serde_json::from_str(line).ok()?;

    if value.get("type").and_then(serde_json::Value::as_str) != Some("ai-title") {
        return None;
    }

    value
        .get("aiTitle")
        .and_then(serde_json::Value::as_str)
        .map(str::to_owned)
}

/// Shortens an agent answer for display: one line, at most
/// [`EXCERPT_LIMIT`] characters.
pub fn excerpt_of(text: &str) -> String {
    let collapsed = text
        .replace("\r\n", " ")
        .replace(['\r', '\n'], " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");

    collapsed.chars().take(EXCERPT_LIMIT).collect()
}

/// The root of Claude Code's project transcripts: `%USERPROFILE%\.claude\projects`.
///
/// Falls back to the system temp directory when `USERPROFILE` is not set.
pub fn projects_root() -> PathBuf {
    std::env::var_os("USERPROFILE")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join(CLAUDE_DIR_NAME)
        .join(PROJECTS_DIR_NAME)
}

/// Whether `candidate` is shaped like a Claude Code session id.
///
/// A session id is a UUID: eight hexadecimal digits, four, four, four and
/// twelve, separated by hyphens. The comparison is case-insensitive.
pub fn is_session_id(candidate: &str) -> bool {
    const GROUPS: [usize; 5] = [8, 4, 4, 4, 12];

    let mut parts = candidate.split('-');
    for length in GROUPS {
        match parts.next() {
            Some(part) if part.len() == length && part.chars().all(|c| c.is_ascii_hexdigit()) => {}
            _ => return false,
        }
    }

    parts.next().is_none()
}

/// Finds the transcript of the session `id` under `root`.
///
/// The layout is exactly two levels: `root/<project-dir>/<id>.jsonl`. A
/// subagent transcript lives one level deeper, under
/// `root/<project-dir>/<id>/subagents/`, and is never returned. When more
/// than one project directory holds the same id, the most recently modified
/// file wins.
///
/// Returns an error when `id` is not a session id, and another when no
/// transcript matches.
pub fn resolve_session(root: &Path, id: &str) -> Result<PathBuf, String> {
    if !is_session_id(id) {
        return Err(format!("`{id}` is not a session id"));
    }

    let newest = transcripts(root)
        .into_iter()
        .filter(|transcript| transcript.id.eq_ignore_ascii_case(id))
        .max_by_key(|transcript| modified_at(&transcript.path));

    match newest {
        Some(transcript) => Ok(transcript.path),
        None => Err(format!("session not found: {id}")),
    }
}

/// The id of the most recently modified session under `root`.
///
/// The search covers the same two-level shape as [`resolve_session`]; stems
/// that are not session ids — `notes.jsonl`, `agent-1a2b3c.jsonl` — are
/// ignored.
pub fn latest_session_id(root: &Path) -> Option<String> {
    transcripts(root)
        .into_iter()
        .filter(|transcript| is_session_id(&transcript.id))
        .max_by_key(|transcript| modified_at(&transcript.path))
        .map(|transcript| transcript.id)
}

/// Reads the title of a session transcript.
///
/// Claude Code writes an `ai-title` entry and revises it later in the same
/// file, so the **last** entry in the file carries the current title. Only
/// the first megabyte is read: the largest transcripts are tens of
/// megabytes, and the title is written near the beginning.
pub fn read_title(path: &Path) -> Option<String> {
    use std::io::Read;

    let file = std::fs::File::open(path).ok()?;
    let mut buffer = Vec::new();
    file.take(TITLE_READ_LIMIT).read_to_end(&mut buffer).ok()?;

    let mut title = None;
    for line in String::from_utf8_lossy(&buffer).lines() {
        if let Some(found) = title_from_line(line) {
            title = Some(found);
        }
    }

    title
}

/// The short form of a session id, as shown in the widget.
pub fn short_id(id: &str) -> String {
    id.chars().take(8).collect()
}

/// A transcript found under a projects root.
struct Transcript {
    /// The full path of the transcript.
    path: PathBuf,
    /// The file stem, which is the session id.
    id: String,
}

/// Every transcript under `root`, at the two-level layout only.
///
/// Only direct children of the project directories are considered: a
/// recursive walk would also find subagent transcripts, which are not
/// sessions of their own.
fn transcripts(root: &Path) -> Vec<Transcript> {
    let Ok(projects) = std::fs::read_dir(root) else {
        return Vec::new();
    };

    let mut transcripts = Vec::new();
    for project in projects.flatten() {
        if !project.path().is_dir() {
            continue;
        }

        let Ok(entries) = std::fs::read_dir(project.path()) else {
            continue;
        };

        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }

            let Some(id) = path
                .file_stem()
                .and_then(|stem| stem.to_str())
                .map(str::to_owned)
            else {
                continue;
            };
            if !path
                .extension()
                .and_then(|ext| ext.to_str())
                .is_some_and(|ext| ext.eq_ignore_ascii_case("jsonl"))
            {
                continue;
            }

            transcripts.push(Transcript { path, id });
        }
    }

    transcripts
}

/// When `path` was last modified.
///
/// A file whose timestamp cannot be read counts as the oldest possible one,
/// so an unreadable file never wins a "most recent" comparison.
fn modified_at(path: &Path) -> SystemTime {
    std::fs::metadata(path)
        .and_then(|meta| meta.modified())
        .unwrap_or(SystemTime::UNIX_EPOCH)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Builds an assistant line from raw JSON fragments.
    ///
    /// `stop_reason`, `model` and `content` are inserted verbatim so a test
    /// can express `null` or a non-array content without escaping games.
    fn assistant_line(stop_reason: &str, model: &str, content: &str) -> String {
        format!(
            r#"{{"type":"assistant","isSidechain":false,"message":{{"stop_reason":{stop_reason},"model":{model},"content":{content}}}}}"#
        )
    }

    /// An assistant line that ends its turn with a text block.
    fn end_turn_with_text(text: &str) -> String {
        assistant_line(
            "\"end_turn\"",
            "\"claude-x\"",
            &format!(r#"[{{"type":"text","text":{}}}]"#, quoted(text)),
        )
    }

    /// Renders a string as a JSON string literal.
    fn quoted(text: &str) -> String {
        serde_json::to_string(text).expect("strings are always encodable")
    }

    #[test]
    fn end_turn_with_text_is_a_completion() {
        let line = end_turn_with_text("Done — global install only.");

        let completion = completion_from_line(&line).expect("end_turn with text should complete");

        assert_eq!(completion.excerpt, "Done — global install only.");
    }

    #[test]
    fn sidechain_is_not_a_completion() {
        let line = end_turn_with_text("Done.").replace("\"isSidechain\":false", "\"isSidechain\":true");

        assert!(completion_from_line(&line).is_none());
    }

    #[test]
    fn tool_use_is_not_a_completion() {
        let line = assistant_line(
            "\"tool_use\"",
            "\"claude-x\"",
            r#"[{"type":"text","text":"working"}]"#,
        );

        assert!(completion_from_line(&line).is_none());
    }

    #[test]
    fn stop_sequence_is_not_a_completion() {
        let line = assistant_line(
            "\"stop_sequence\"",
            "\"claude-x\"",
            r#"[{"type":"text","text":"working"}]"#,
        );

        assert!(completion_from_line(&line).is_none());
    }

    #[test]
    fn max_tokens_is_not_a_completion() {
        let line = assistant_line(
            "\"max_tokens\"",
            "\"claude-x\"",
            r#"[{"type":"text","text":"working"}]"#,
        );

        assert!(completion_from_line(&line).is_none());
    }

    #[test]
    fn null_stop_reason_is_not_a_completion() {
        let line = assistant_line("null", "\"claude-x\"", r#"[{"type":"text","text":"working"}]"#);

        assert!(completion_from_line(&line).is_none());
    }

    #[test]
    fn thinking_only_end_turn_is_not_a_completion() {
        let line = assistant_line(
            "\"end_turn\"",
            "\"claude-x\"",
            r#"[{"type":"thinking","thinking":"hmm"}]"#,
        );

        assert!(completion_from_line(&line).is_none());
    }

    #[test]
    fn synthetic_model_is_not_a_completion() {
        let line = end_turn_with_text("Done.").replace("\"claude-x\"", "\"<synthetic>\"");

        assert!(completion_from_line(&line).is_none());
    }

    #[test]
    fn non_assistant_entry_is_not_a_completion() {
        let line = r#"{"type":"user","message":{"stop_reason":"end_turn","content":[{"type":"text","text":"hi"}]}}"#;

        assert!(completion_from_line(line).is_none());
    }

    #[test]
    fn non_array_content_is_not_a_completion() {
        let line = r#"{"type":"assistant","isSidechain":false,"message":{"stop_reason":"end_turn","model":"claude-x","content":"hello"}}"#;

        assert!(completion_from_line(line).is_none());
    }

    #[test]
    fn malformed_line_is_not_a_completion() {
        assert!(completion_from_line("not json").is_none());
    }

    #[test]
    fn excerpt_is_truncated_and_single_line() {
        let text = format!("{}\nsecond line\n{}", "a".repeat(200), "b".repeat(200));

        let completion = completion_from_line(&end_turn_with_text(&text))
            .expect("end_turn with text should complete");

        assert!(completion.excerpt.chars().count() <= EXCERPT_LIMIT);
        assert!(!completion.excerpt.contains('\n'));
    }

    #[test]
    fn title_is_extracted() {
        let line = r#"{"type":"ai-title","aiTitle":"MiniMax usage widget"}"#;

        assert_eq!(
            title_from_line(line).as_deref(),
            Some("MiniMax usage widget")
        );
    }

    /// A session id shaped like the ones Claude Code writes.
    const UUID: &str = "e7bf25f2-dc2b-494a-b1ce-329474f6c67a";

    /// A fresh, empty `projects` root for one test, named after the test so
    /// that tests never share state and a leftover directory from an earlier
    /// run cannot influence the result.
    fn temp_root(test_name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("minimax_usage_widget_session_{test_name}"));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("failed to create temp root");
        dir
    }

    /// Writes `body` to `path`, creating the parent directories.
    fn write_file(path: &Path, body: &str) {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).expect("failed to create parent dir");
        }
        std::fs::write(path, body).expect("failed to write file");
    }

    #[test]
    fn uuid_stems_are_recognised() {
        assert!(is_session_id(UUID));
        assert!(!is_session_id("agent-1a2b3c"));
        assert!(!is_session_id("not-a-uuid"));
        assert!(!is_session_id(""));
    }

    #[test]
    fn resolves_a_main_transcript() {
        let root = temp_root("resolves_a_main_transcript");
        let transcript = root.join("proj").join(format!("{UUID}.jsonl"));
        write_file(&transcript, "{}\n");

        let resolved = resolve_session(&root, UUID).expect("the transcript should resolve");

        assert_eq!(resolved, transcript);
    }

    #[test]
    fn subagent_stems_are_rejected() {
        let root = temp_root("subagent_stems_are_rejected");
        write_file(
            &root
                .join("proj")
                .join(UUID)
                .join("subagents")
                .join("agent-1a2b3c.jsonl"),
            "{}\n",
        );

        let error = resolve_session(&root, "agent-1a2b3c")
            .expect_err("a subagent stem is not a session id");

        assert!(
            error.contains("not a session id"),
            "unexpected error: {error}"
        );
    }

    #[test]
    fn missing_session_is_an_error() {
        let root = temp_root("missing_session_is_an_error");

        let error =
            resolve_session(&root, UUID).expect_err("an absent transcript should not resolve");

        assert!(
            error.contains("session not found"),
            "unexpected error: {error}"
        );
    }

    #[test]
    fn newest_duplicate_wins() {
        let root = temp_root("newest_duplicate_wins");
        let older = root.join("proj-a").join(format!("{UUID}.jsonl"));
        let newer = root.join("proj-b").join(format!("{UUID}.jsonl"));
        write_file(&older, "{}\n");
        // The two files must not share a modification timestamp, or the
        // "most recently modified wins" rule would be untestable.
        std::thread::sleep(std::time::Duration::from_millis(50));
        write_file(&newer, "{}\n");

        let resolved = resolve_session(&root, UUID).expect("the transcript should resolve");

        assert_eq!(resolved, newer);
    }

    #[test]
    fn latest_skips_subagent_files() {
        let root = temp_root("latest_skips_subagent_files");
        let transcript = root.join("proj").join(format!("{UUID}.jsonl"));
        write_file(&transcript, "{}\n");
        std::thread::sleep(std::time::Duration::from_millis(50));
        write_file(
            &root
                .join("proj")
                .join(UUID)
                .join("subagents")
                .join("agent-1a2b3c.jsonl"),
            "{}\n",
        );

        let latest = latest_session_id(&root).expect("the main transcript should be found");

        assert_eq!(latest, UUID);
    }

    #[test]
    fn latest_ignores_non_uuid_stems() {
        let root = temp_root("latest_ignores_non_uuid_stems");
        write_file(&root.join("proj").join("notes.jsonl"), "{}\n");

        assert!(latest_session_id(&root).is_none());
    }

    #[test]
    fn title_is_the_last_one_in_the_first_mebibyte() {
        let root = temp_root("title_is_the_last_one_in_the_first_mebibyte");
        let transcript = root.join("proj").join(format!("{UUID}.jsonl"));
        write_file(
            &transcript,
            &format!(
                "{}\n{}\n{}\n",
                r#"{"type":"ai-title","aiTitle":"old"}"#,
                r#"{"type":"user","message":{"content":"hello"}}"#,
                r#"{"type":"ai-title","aiTitle":"new"}"#,
            ),
        );

        let title = read_title(&transcript).expect("the transcript should carry a title");

        assert_eq!(title, "new");

        // A title past the read limit stays invisible: the limit is what
        // keeps a 25 MB transcript from being read into memory.
        let late = root.join("proj").join("late.jsonl");
        let filler = "x".repeat(TITLE_READ_LIMIT as usize);
        write_file(
            &late,
            &format!("{}\n{}\n", filler, r#"{"type":"ai-title","aiTitle":"too late"}"#),
        );

        assert!(read_title(&late).is_none());
    }

    #[test]
    fn title_is_none_when_absent() {
        let root = temp_root("title_is_none_when_absent");
        let transcript = root.join("proj").join(format!("{UUID}.jsonl"));
        write_file(&transcript, "{}\n");

        assert!(read_title(&transcript).is_none());
    }

    #[test]
    fn short_id_is_eight_characters() {
        assert_eq!(short_id(UUID), "e7bf25f2");
    }
}
