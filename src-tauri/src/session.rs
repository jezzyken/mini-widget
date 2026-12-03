//! Detecting when a watched Claude Code session has finished a turn, and
//! finding the transcript of a session the user names.
//!
//! Claude Code appends one JSON object per line to
//! `~/.claude/projects/<encoded-cwd>/<session-id>.jsonl`. There is no
//! "result" entry type: the signal that the agent has answered lives in
//! `message.stop_reason`, and only the `end_turn` entries that also carry a
//! *text* block hold the agent's final answer. A `end_turn` entry with only
//! a thinking block is an intermediate step, not a finish.
//!
//! A background agent finishes in the same transcript, but not in the same
//! shape: the notification of a finished agent is queued as a
//! `queue-operation` entry that carries a `<task-notification>` element.

use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// The maximum length of an excerpt, in characters.
pub const EXCERPT_LIMIT: usize = 140;

/// The maximum number of bytes the tailer holds in its partial-line buffer.
///
/// A single transcript line can be megabytes long; the cap keeps a runaway
/// buffer from growing without bound.
pub const MAX_BUFFER_BYTES: usize = 8 * 1024 * 1024;

/// The maximum number of bytes the tailer reads from the transcript in one
/// poll.
pub const MAX_READ_PER_TICK: u64 = 4 * 1024 * 1024;

/// The offset of a tailer that was armed on a transcript that did not exist
/// yet.
///
/// The tailer cannot know where the end of a file that is not there is, so it
/// arms at this sentinel instead of at byte 0. The first poll that finds the
/// file arms it at the file's current end, so the history the file was
/// created with is never replayed as new activity.
const OFFSET_UNARMED: u64 = u64::MAX;

/// The number of idle polls after which a complete but unterminated line is
/// flushed as a line.
pub const IDLE_TICKS_BEFORE_FLUSH: u32 = 3;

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

/// A background agent that has stopped.
#[derive(Debug, Clone, PartialEq)]
pub struct AgentCompletion {
    /// The id of the background task the notification belongs to.
    pub task_id: String,
    /// The status of the task: `completed`, `stopped` and so on.
    pub status: String,
    /// The summary of the notification, as Claude Code wrote it.
    pub summary: String,
}

/// The prefixes of the summaries that announce a background agent.
///
/// Claude Code writes `Agent "…" finished` for an agent that has finished,
/// and `Background agent "…" didn't finish …` for one that was stopped
/// before the session ended. A background shell command reads
/// `Background command "…" completed`, and it is not an agent at all.
const AGENT_SUMMARY_PREFIXES: [&str; 2] = ["Agent \"", "Background agent \""];

/// Decides whether a transcript line announces that a background agent has
/// stopped.
///
/// The notification of a finished background agent is queued in the parent
/// transcript as a `queue-operation` entry whose content holds a
/// `<task-notification>` element. The same notification is queued twice —
/// once with `operation: "enqueue"` and once with `operation: "remove"` —
/// so only the enqueue counts and no de-duplication is needed.
///
/// Only the notifications of *agents* count. The notification of a background
/// shell command reads `Background command "…" completed`, and it is not an
/// agent turn.
pub fn agent_notification_from_line(line: &str) -> Option<AgentCompletion> {
    let value: serde_json::Value = serde_json::from_str(line).ok()?;

    if value.get("type").and_then(serde_json::Value::as_str) != Some("queue-operation") {
        return None;
    }

    if value.get("operation").and_then(serde_json::Value::as_str) != Some("enqueue") {
        return None;
    }

    let content = value.get("content")?;

    // The content is a string today. If that ever changes, the value is
    // searched as text, so that a new shape degrades into "no trigger"
    // instead of a panic.
    let text = match content {
        serde_json::Value::String(text) => text.clone(),
        other => other.to_string(),
    };

    if !text.contains("<task-notification>") {
        return None;
    }

    let task_id = tag_value(&text, "task-id")?;
    let status = tag_value(&text, "status")?;
    let summary = tag_value(&text, "summary")?;

    if !AGENT_SUMMARY_PREFIXES
        .iter()
        .any(|prefix| summary.starts_with(prefix))
    {
        return None;
    }

    Some(AgentCompletion {
        task_id,
        status,
        summary,
    })
}

/// The description of a background agent, taken from its summary.
///
/// The summary quotes the description of the agent: `Agent "Implement Task
/// 5: state" finished`. The text between the first pair of quotes is the
/// description.
pub fn agent_description(summary: &str) -> Option<&str> {
    let start = summary.find('"')? + 1;
    let end = summary[start..].find('"')? + start;

    Some(&summary[start..end])
}

/// The value of a `<tag>value</tag>` element, without the tags.
fn tag_value(text: &str, tag: &str) -> Option<String> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");

    let start = text.find(&open)? + open.len();
    let end = text[start..].find(&close)? + start;

    Some(text[start..end].trim().to_string())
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

/// The outcome of one [`Tailer::poll`].
#[derive(Debug, Clone, PartialEq)]
pub struct TailResult {
    /// The complete lines the transcript grew by since the last poll.
    pub lines: Vec<String>,
    /// The transcript is gone.
    pub missing: bool,
    /// The transcript could not be read right now.
    ///
    /// A file that cannot be opened for a moment is not a file that is gone:
    /// the two are different facts, and only the first one ends a session.
    pub unreadable: bool,
    /// The transcript was truncated or replaced.
    ///
    /// A transcript that was rotated is a different transcript, so the
    /// session it belonged to is over.
    pub rotated: bool,
    /// The lines are historical, not new turns.
    ///
    /// This is set on the poll that notices the transcript shrank, and on
    /// every later poll until the reader has caught up with the end of the
    /// file: a re-read of a transcript larger than [`MAX_READ_PER_TICK`]
    /// takes several polls, and the lines of all of them are history.
    ///
    /// It is also set on the first poll that finds a transcript which did not
    /// exist when the tailer was armed. That poll reads nothing at all — the
    /// tailer arms at the end of the file it just found — so the caller must
    /// not treat anything of that poll as new activity either.
    ///
    /// The caller must not treat the lines of such a poll as new turns.
    pub reset: bool,
}

impl TailResult {
    /// A result that reports a file that could not be read.
    ///
    /// A file that is not there at all is missing; a file that is there but
    /// cannot be opened right now is unreadable.
    fn from_io_error(error: &std::io::Error) -> Self {
        let missing = error.kind() == std::io::ErrorKind::NotFound;

        TailResult {
            lines: Vec::new(),
            missing,
            unreadable: !missing,
            rotated: false,
            reset: false,
        }
    }
}

/// Follows a Claude Code transcript while it grows.
///
/// The transcripts are large — the largest one is tens of megabytes — so the
/// tailer never re-reads what it has already seen: it keeps a byte offset
/// and reads only what was appended since the last poll.
pub struct Tailer {
    /// The transcript being followed. It is resolved once, when the tailer
    /// is armed.
    pub path: PathBuf,
    /// How far the tailer has read, in bytes.
    pub offset: u64,
    /// The bytes of the line that has not been terminated by a newline yet.
    pub buffer: Vec<u8>,
    /// How many consecutive polls have seen no new bytes.
    pub idle_ticks: u32,
    /// Whether the reader is still working through a transcript it had to
    /// start over. The lines it reports meanwhile are historical.
    pub suppress: bool,
    /// How long the buffer was the last time it was parsed.
    ///
    /// An unchanged buffer is not parsed again: a stalled line of two
    /// megabytes would otherwise cost two megabytes of JSON on every poll.
    pub parsed_len: usize,
    /// How often the buffer was parsed.
    pub parses: u32,
    /// The largest the buffer ever got.
    ///
    /// The cap is a high-water mark, so this is the number that says whether
    /// the buffer stayed inside it.
    pub high_water: usize,
}

impl Tailer {
    /// Arms the tailer at the current end of `path`.
    ///
    /// The turns that finished before arming are never replayed: the tailer
    /// starts at the end of the file.
    ///
    /// When `path` does not exist yet, the tailer cannot know where the end
    /// of the file will be, so it arms at [`OFFSET_UNARMED`] and waits. The
    /// first poll that finds the file arms it at the end of that file, so the
    /// history the file was created with is never replayed either.
    pub fn new(path: PathBuf) -> Tailer {
        let offset = std::fs::metadata(&path)
            .map(|meta| meta.len())
            .unwrap_or(OFFSET_UNARMED);

        Tailer {
            path,
            offset,
            buffer: Vec::new(),
            idle_ticks: 0,
            suppress: false,
            parsed_len: 0,
            parses: 0,
            high_water: 0,
        }
    }

    /// Reads whatever the transcript grew by since the last poll.
    ///
    /// The offset advances by the bytes actually read, not by the length the
    /// file has, so a file that is being written concurrently is never
    /// skipped over. A transcript that shrank — because it was truncated or
    /// replaced — is re-read from the start, and the lines it produces are
    /// reported with `reset` set: they are history, not new turns.
    pub fn poll(&mut self) -> TailResult {
        let metadata = match std::fs::metadata(&self.path) {
            Ok(metadata) => metadata,
            Err(error) => return TailResult::from_io_error(&error),
        };
        let len = metadata.len();

        if self.offset == OFFSET_UNARMED {
            // The transcript appeared after the tailer was armed. Arm it at
            // the end of the file: the history it was created with is not
            // new activity and must not be replayed.
            self.offset = len;
            return TailResult {
                lines: Vec::new(),
                missing: false,
                unreadable: false,
                rotated: false,
                reset: true,
            };
        }

        // The lines of this poll are historical if the reader is still
        // working through a transcript it had to start over.
        let mut reset = self.suppress;
        let mut rotated = false;

        if len < self.offset {
            // The transcript was truncated or replaced: read it again from
            // the start. The lines that come back are history, not turns.
            self.offset = 0;
            self.clear_buffer();
            self.suppress = true;
            reset = true;
            rotated = true;
        }

        let chunk = match self.read_chunk() {
            Ok(chunk) => chunk,
            Err(error) => return TailResult::from_io_error(&error),
        };

        let bytes_read = chunk.len() as u64;
        self.offset += bytes_read;

        // Keep the buffer bounded: the cap is a high-water mark, so the
        // check happens before the chunk is appended and not after it.
        if self.buffer.len() + chunk.len() > MAX_BUFFER_BYTES {
            // Drop everything up to the last newline and resync there, so the
            // partial line that follows it is still whole.
            match self.buffer.iter().rposition(|byte| *byte == b'\n') {
                Some(index) => {
                    self.buffer.drain(..=index);
                }
                None => self.clear_buffer(),
            }
            // A single line longer than the cap cannot be resynced: there is
            // no newline left to cut at, so the rest of it goes too.
            if self.buffer.len() + chunk.len() > MAX_BUFFER_BYTES {
                self.clear_buffer();
            }
        }

        self.buffer.extend_from_slice(&chunk);
        self.high_water = self.high_water.max(self.buffer.len());

        let mut lines = Vec::new();
        if let Some(index) = self.buffer.iter().rposition(|byte| *byte == b'\n') {
            let complete: Vec<u8> = self.buffer.drain(..=index).collect();
            for raw in complete.split(|byte| *byte == b'\n') {
                let line = String::from_utf8_lossy(raw);
                if !line.trim().is_empty() {
                    lines.push(line.into_owned());
                }
            }
        }

        if bytes_read > 0 {
            self.idle_ticks = 0;
        }
        if self.buffer.is_empty() {
            self.idle_ticks = 0;
        } else if self.offset >= len {
            // The writer has gone quiet with an unterminated line in hand.
            // Once it has stayed quiet long enough, a line that parses as a
            // JSON object is complete even without its newline.
            self.idle_ticks += 1;
            // An unchanged buffer is not parsed again: the parse is the
            // expensive part, and the buffer only changes when the writer
            // writes.
            if self.idle_ticks >= IDLE_TICKS_BEFORE_FLUSH && self.buffer.len() != self.parsed_len {
                self.parsed_len = self.buffer.len();
                self.parses += 1;
                if is_json_object(&self.buffer) {
                    lines.push(String::from_utf8_lossy(&self.buffer).into_owned());
                    self.clear_buffer();
                    self.idle_ticks = 0;
                }
            }
        }

        // The reader has caught up with the end of the file: whatever is
        // written after this is a new turn again.
        if self.suppress && self.offset >= len {
            self.suppress = false;
        }

        TailResult {
            lines,
            missing: false,
            unreadable: false,
            rotated,
            reset,
        }
    }

    /// Empties the buffer and forgets that it was ever parsed.
    fn clear_buffer(&mut self) {
        self.buffer.clear();
        self.parsed_len = 0;
    }

    /// Reads at most [`MAX_READ_PER_TICK`] bytes from the current offset.
    ///
    /// The error is handed back rather than swallowed, so that the caller can
    /// tell a file that is gone from a file that cannot be opened right now.
    fn read_chunk(&mut self) -> Result<Vec<u8>, std::io::Error> {
        let mut file = std::fs::File::open(&self.path)?;
        file.seek(SeekFrom::Start(self.offset))?;

        let mut chunk = Vec::new();
        file.take(MAX_READ_PER_TICK).read_to_end(&mut chunk)?;

        Ok(chunk)
    }
}

/// Whether `bytes` parse as a JSON object.
fn is_json_object(bytes: &[u8]) -> bool {
    serde_json::from_slice::<serde_json::Value>(bytes)
        .map(|value| value.is_object())
        .unwrap_or(false)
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
    use crate::test_support::TempDir;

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

    /// A real notification from a transcript: a background agent that has
    /// finished. Taken verbatim from the corpus.
    const AGENT_NOTIFICATION: &str = r#"{"type":"queue-operation","operation":"enqueue","timestamp":"2026-12-02T01:06:10.636Z","sessionId":"e7bf25f2-dc2b-494a-b1ce-329474f6c67a","content":"<task-notification>\n<task-id>af838bf38badac474</task-id>\n<tool-use-id>call_1b9a906b40b8448d862c15dd</tool-use-id>\n<output-file>C:\\Users\\jezre\\AppData\\Local\\Temp\\claude\\4c01b49bd0250c20\\e7bf25f2-dc2b-494a-b1ce-329474f6c67a\\tasks\\af838bf38badac474.output</output-file>\n<status>completed</status>\n<summary>Agent \"Builder check on design doc\" finished</summary>\n<note>A task-notification fires each time this agent stops with no live background children of its own. The user can send it another message and resume it, so the same task-id may notify more than once.</note>\n<result>This agent's report was delivered to you as a message from \"af838bf38badac474\" (its SubagentHandback call). Read it there; it is not repeated here.\n</result>\n<usage><subagent_tokens>47998</subagent_tokens><tool_uses>11</tool_uses><duration_ms>261796</duration_ms></usage>\n</task-notification>"}"#;

    /// A real notification of a background shell command, which is not an
    /// agent. Taken verbatim from the corpus.
    const COMMAND_NOTIFICATION: &str = r#"{"type":"queue-operation","operation":"enqueue","timestamp":"2026-12-02T01:03:57.324Z","sessionId":"e7bf25f2-dc2b-494a-b1ce-329474f6c67a","content":"<task-notification>\n<task-id>bkjtf0p8o</task-id>\n<tool-use-id>call_05fb267a134e451f877e27e6</tool-use-id>\n<output-file>C:\\Users\\jezre\\AppData\\Local\\Temp\\claude\\4c01b49bd0250c20\\e7bf25f2-dc2b-494a-b1ce-329474f6c67a\\tasks\\bkjtf0p8o.output</output-file>\n<status>completed</status>\n<summary>Background command \"Run Rust + MSVC toolchain install\" completed (exit code 0)</summary>\n</task-notification>"}"#;

    /// A real queue operation that carries a hand-back message rather than a
    /// notification. Shortened: the corpus line carries the whole report of
    /// the agent.
    const HAND_BACK: &str = r#"{"type":"queue-operation","operation":"enqueue","timestamp":"2026-12-02T01:06:10.516Z","sessionId":"e7bf25f2-dc2b-494a-b1ce-329474f6c67a","content":"<agent-message from=\"af838bf38badac474\">\n[Subagent hand-back] The text below is the final report of a subagent.\n</agent-message>"}"#;

    #[test]
    fn an_agent_notification_is_a_completion() {
        let completion = agent_notification_from_line(AGENT_NOTIFICATION)
            .expect("the notification of a finished agent should complete");

        assert_eq!(completion.task_id, "af838bf38badac474");
        assert_eq!(completion.status, "completed");
        assert_eq!(completion.summary, "Agent \"Builder check on design doc\" finished");
    }

    #[test]
    fn the_removed_notification_is_not_a_completion() {
        // The same notification is queued twice: once as an enqueue and once
        // as a removal. Only the enqueue counts.
        let line = AGENT_NOTIFICATION.replace("\"operation\":\"enqueue\"", "\"operation\":\"remove\"");

        assert!(agent_notification_from_line(&line).is_none());
    }

    #[test]
    fn a_queue_operation_without_a_notification_is_not_a_completion() {
        assert!(agent_notification_from_line(HAND_BACK).is_none());
    }

    #[test]
    fn a_background_command_is_not_a_completion() {
        assert!(agent_notification_from_line(COMMAND_NOTIFICATION).is_none());
    }

    #[test]
    fn a_stopped_agent_is_a_completion() {
        let line = AGENT_NOTIFICATION.replace(
            "Agent \\\"Builder check on design doc\\\" finished",
            "Background agent \\\"Review Task 1 (spec + quality)\\\" didn't finish before the previous session ended",
        )
        .replace("<status>completed</status>", "<status>stopped</status>");

        let completion = agent_notification_from_line(&line)
            .expect("the notification of a stopped agent should complete");

        assert_eq!(completion.status, "stopped");
        assert_eq!(
            completion.summary,
            "Background agent \"Review Task 1 (spec + quality)\" didn't finish before the previous session ended"
        );
    }

    #[test]
    fn a_malformed_line_is_not_an_agent_completion() {
        assert!(agent_notification_from_line("not json").is_none());
    }

    #[test]
    fn an_assistant_line_is_not_an_agent_notification() {
        let line = end_turn_with_text("Done.");

        assert!(agent_notification_from_line(&line).is_none());
    }

    #[test]
    fn a_content_that_is_not_a_string_is_not_an_agent_notification() {
        // A shape that Claude Code has not written yet: the parser searches
        // the value as text instead of panicking, and finds no notification.
        let line = r#"{"type":"queue-operation","operation":"enqueue","content":{"text":"<task-notification>"}}"#;

        assert!(agent_notification_from_line(line).is_none());
    }

    #[test]
    fn the_description_is_the_quoted_text() {
        assert_eq!(
            agent_description("Agent \"Builder check on design doc\" finished"),
            Some("Builder check on design doc")
        );
        assert_eq!(
            agent_description("Background agent \"Review Task 1 (spec + quality)\" didn't finish"),
            Some("Review Task 1 (spec + quality)")
        );
        assert_eq!(agent_description("no quotes here"), None);
    }

    #[test]
    fn excerpt_is_truncated_and_single_line() {
        // The fixture is longer than the limit, and its second line falls
        // inside it so the collapsed whitespace is still visible.
        let text = format!("{}\nsecond line\n{}", "a".repeat(50), "b".repeat(400));

        let completion = completion_from_line(&end_turn_with_text(&text))
            .expect("end_turn with text should complete");

        // Exactly the limit, not merely at most the limit: a shorter excerpt
        // would still satisfy a `<=` assertion.
        assert_eq!(completion.excerpt.chars().count(), EXCERPT_LIMIT);
        assert!(!completion.excerpt.contains('\n'));
        // The newline between the lines collapses to a single space.
        assert!(
            completion.excerpt.contains("second line"),
            "unexpected excerpt: {}",
            completion.excerpt
        );
        assert!(
            !completion.excerpt.contains("second  line"),
            "unexpected excerpt: {}",
            completion.excerpt
        );
    }

    #[test]
    fn absent_is_sidechain_is_a_completion() {
        let line = end_turn_with_text("Done.").replace("\"isSidechain\":false,", "");

        assert!(!line.contains("isSidechain"));
        assert!(
            completion_from_line(&line).is_some(),
            "a missing isSidechain means the entry is not a sidechain"
        );
    }

    #[test]
    fn absent_model_is_a_completion() {
        let line = end_turn_with_text("Done.").replace("\"model\":\"claude-x\",", "");

        assert!(!line.contains("model"));
        assert!(
            completion_from_line(&line).is_some(),
            "a missing model is not the synthetic model"
        );
    }

    #[test]
    fn stop_sequence_with_synthetic_model_is_not_a_completion() {
        let line = assistant_line(
            "\"stop_sequence\"",
            "\"<synthetic>\"",
            r#"[{"type":"text","text":"working"}]"#,
        );

        assert!(completion_from_line(&line).is_none());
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

    /// A fresh, empty `projects` root for one test.
    ///
    /// The directory has a unique name and is removed when it is dropped, so
    /// that two checkouts never share it and nothing is left behind.
    fn temp_root(test_name: &str) -> TempDir {
        TempDir::new(test_name)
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
        let dir = temp_root("resolves_a_main_transcript");
        let root = dir.path();
        let transcript = root.join("proj").join(format!("{UUID}.jsonl"));
        write_file(&transcript, "{}\n");

        let resolved = resolve_session(&root, UUID).expect("the transcript should resolve");

        assert_eq!(resolved, transcript);
    }

    #[test]
    fn subagent_stems_are_rejected() {
        let dir = temp_root("subagent_stems_are_rejected");
        let root = dir.path();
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
        let dir = temp_root("missing_session_is_an_error");
        let root = dir.path();

        let error =
            resolve_session(&root, UUID).expect_err("an absent transcript should not resolve");

        assert!(
            error.contains("session not found"),
            "unexpected error: {error}"
        );
    }

    #[test]
    fn newest_duplicate_wins() {
        let dir = temp_root("newest_duplicate_wins");
        let root = dir.path();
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
        let dir = temp_root("latest_skips_subagent_files");
        let root = dir.path();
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
        let dir = temp_root("latest_ignores_non_uuid_stems");
        let root = dir.path();
        write_file(&root.join("proj").join("notes.jsonl"), "{}\n");

        assert!(latest_session_id(&root).is_none());
    }

    #[test]
    fn title_is_the_last_one_in_the_first_mebibyte() {
        let dir = temp_root("title_is_the_last_one_in_the_first_mebibyte");
        let root = dir.path();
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
        let dir = temp_root("title_is_none_when_absent");
        let root = dir.path();
        let transcript = root.join("proj").join(format!("{UUID}.jsonl"));
        write_file(&transcript, "{}\n");

        assert!(read_title(&transcript).is_none());
    }

    #[test]
    fn short_id_is_eight_characters() {
        assert_eq!(short_id(UUID), "e7bf25f2");
    }

    /// A transcript file for one tailer test, in a fresh temp directory.
    ///
    /// The directory comes with the path, so that it lives as long as the
    /// test does.
    fn temp_transcript(test_name: &str) -> (TempDir, PathBuf) {
        let dir = temp_root(test_name);
        let path = dir.join("transcript.jsonl");
        write_file(&path, "");
        (dir, path)
    }

    /// Appends `body` to the file at `path`.
    fn append_to(path: &Path, body: &str) {
        use std::io::Write;

        let mut file = std::fs::OpenOptions::new()
            .append(true)
            .create(true)
            .open(path)
            .expect("failed to open file for appending");
        file.write_all(body.as_bytes()).expect("failed to append");
    }

    /// A transcript line that completes a turn.
    fn completing_line() -> String {
        r#"{"type":"assistant","isSidechain":false,"message":{"stop_reason":"end_turn","model":"claude-x","content":[{"type":"text","text":"Done."}]}}"#
            .to_owned()
    }

    #[test]
    fn arming_does_not_replay_old_turns() {
        let (_dir, path) = temp_transcript("arming_does_not_replay_old_turns");
        append_to(&path, &format!("{}\n", completing_line()));

        let mut tailer = Tailer::new(path);

        let result = tailer.poll();

        assert!(result.lines.is_empty(), "old turns must not be replayed");
    }

    #[test]
    fn appended_completion_is_detected_once() {
        let (_dir, path) = temp_transcript("appended_completion_is_detected_once");
        let mut tailer = Tailer::new(path.clone());

        append_to(&path, &format!("{}\n", completing_line()));

        let result = tailer.poll();

        assert_eq!(result.lines.len(), 1);
        assert_eq!(result.lines[0], completing_line());
        assert!(!result.reset, "a line appended after arming is new activity");

        let again = tailer.poll();

        assert!(again.lines.is_empty(), "a line must not be reported twice");
    }

    #[test]
    fn transcript_appearing_later_is_not_replayed() {
        let dir = temp_root("transcript_appearing_later_is_not_replayed");
        let path = dir.join("transcript.jsonl");
        assert!(!path.exists(), "the transcript must not exist yet");

        let mut tailer = Tailer::new(path.clone());

        // The transcript shows up with history already in it.
        write_file(&path, &format!("{}\n", completing_line()));

        let first = tailer.poll();

        assert!(!first.missing, "the transcript exists now");
        assert!(first.reset, "the first poll of a new transcript resets");
        assert!(
            first.lines.is_empty(),
            "the history of a new transcript must not be replayed"
        );

        // Only what is written from now on is new activity.
        append_to(&path, &format!("{}\n", completing_line()));

        let second = tailer.poll();

        assert_eq!(second.lines.len(), 1);
        assert_eq!(second.lines[0], completing_line());
        assert!(!second.reset, "the line written after the reset is new");
    }

    #[test]
    fn arming_on_existing_transcript_reads_only_later_lines() {
        let (_dir, path) = temp_transcript("arming_on_existing_transcript_reads_only_later_lines");
        append_to(&path, &format!("{}\n", completing_line()));

        let mut tailer = Tailer::new(path.clone());

        let new_line = r#"{"type":"assistant","isSidechain":false,"message":{"stop_reason":"end_turn","model":"claude-x","content":[{"type":"text","text":"Later."}]}}"#
            .to_owned();
        append_to(&path, &format!("{new_line}\n"));

        let result = tailer.poll();

        assert_eq!(result.lines.len(), 1);
        assert_eq!(result.lines[0], new_line);
        assert!(!result.reset, "arming on an existing transcript does not reset");
    }

    #[test]
    fn partial_line_does_not_fire() {
        let (_dir, path) = temp_transcript("partial_line_does_not_fire");
        let mut tailer = Tailer::new(path.clone());

        append_to(&path, &completing_line()[..40]);

        let result = tailer.poll();

        assert!(result.lines.is_empty(), "an unterminated line is not a line");
    }

    #[test]
    fn partial_line_fires_when_the_rest_arrives() {
        let (_dir, path) = temp_transcript("partial_line_fires_when_the_rest_arrives");
        let mut tailer = Tailer::new(path.clone());
        let line = completing_line();

        append_to(&path, &line[..40]);
        assert!(tailer.poll().lines.is_empty());

        append_to(&path, &format!("{}\n", &line[40..]));
        let result = tailer.poll();

        assert_eq!(result.lines.len(), 1);
        assert_eq!(result.lines[0], line);
    }

    #[test]
    fn trailing_buffer_is_flushed_after_three_idle_ticks() {
        let (_dir, path) = temp_transcript("trailing_buffer_is_flushed_after_three_idle_ticks");
        let mut tailer = Tailer::new(path.clone());

        // A complete JSON object with no terminating newline.
        append_to(&path, &completing_line());

        assert!(tailer.poll().lines.is_empty());
        assert!(tailer.poll().lines.is_empty());

        let result = tailer.poll();

        assert_eq!(result.lines.len(), 1);
        assert_eq!(result.lines[0], completing_line());
    }

    #[test]
    fn unparseable_buffer_is_not_flushed() {
        let (_dir, path) = temp_transcript("unparseable_buffer_is_not_flushed");
        let mut tailer = Tailer::new(path.clone());

        append_to(&path, r#"{"type":"assis"#);

        for _ in 0..3 {
            assert!(tailer.poll().lines.is_empty());
        }
    }

    #[test]
    fn shrinking_file_resets_and_suppresses() {
        let (_dir, path) = temp_transcript("shrinking_file_resets_and_suppresses");
        append_to(&path, &"x".repeat(200));
        let mut tailer = Tailer::new(path.clone());

        // The transcript is replaced by a much shorter one.
        std::fs::write(&path, format!("{}\n", completing_line())).expect("failed to replace file");

        let result = tailer.poll();

        assert!(result.reset, "a shrinking file must be re-read from zero");
        assert!(result.rotated, "a shrinking file must be reported as rotated");
        assert_eq!(result.lines.len(), 1);
        assert_eq!(result.lines[0], completing_line());

        // The reader caught up with the end of the file, so the turns that
        // follow are new again.
        let after = tailer.poll();

        assert!(!after.reset, "the reader has caught up");
        assert!(!tailer.suppress, "suppression ends once the reader caught up");
    }

    #[test]
    fn a_re_read_that_spans_polls_stays_historical() {
        let (_dir, path) = temp_transcript("a_re_read_that_spans_polls_stays_historical");
        append_to(&path, &"x".repeat(8 * 1024 * 1024));
        let mut tailer = Tailer::new(path.clone());

        // The transcript is replaced by one that is shorter than what the
        // tailer had read, but longer than a single read: the re-read takes
        // several polls, and the lines of all of them are history.
        let mut body = String::new();
        for _ in 0..80 {
            body.push_str(&"x".repeat(64 * 1024));
            body.push('\n');
        }
        body.push_str(&completing_line());
        body.push('\n');
        std::fs::write(&path, body).expect("failed to replace file");

        let first = tailer.poll();

        assert!(first.reset, "the shrink must be reported");
        assert!(
            tailer.suppress,
            "the reader has not caught up with the end of the file"
        );

        let second = tailer.poll();

        assert!(
            second.reset,
            "every poll of a re-read must report the lines as historical"
        );
        assert!(
            second.lines.iter().any(|line| line == &completing_line()),
            "the re-read produced the completing line"
        );
    }

    #[test]
    fn offset_advances_by_bytes_actually_read() {
        let (_dir, path) = temp_transcript("offset_advances_by_bytes_actually_read");
        let mut tailer = Tailer::new(path.clone());

        append_to(&path, &"x".repeat(100));
        tailer.poll();

        assert_eq!(tailer.offset, 100);
    }

    #[test]
    fn missing_file_is_reported() {
        let (_dir, path) = temp_transcript("missing_file_is_reported");
        let mut tailer = Tailer::new(path.clone());

        std::fs::remove_file(&path).expect("failed to remove file");

        let result = tailer.poll();

        assert!(result.missing, "an absent transcript must be reported");
        assert!(
            !result.unreadable,
            "a file that is gone is not a file that cannot be read"
        );
        assert!(result.lines.is_empty());
    }

    /// A file that cannot be opened is not a file that is gone.
    #[cfg(windows)]
    #[test]
    fn a_file_that_cannot_be_opened_is_unreadable_rather_than_missing() {
        use std::os::windows::fs::OpenOptionsExt;

        let (_dir, path) = temp_transcript("a_file_that_cannot_be_opened_is_unreadable");
        let mut tailer = Tailer::new(path.clone());

        // The file exists, but it is locked against every other reader.
        let _lock = std::fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(&path)
            .expect("failed to lock the transcript");

        let result = tailer.poll();

        assert!(!result.missing, "the transcript is still there");
        assert!(
            result.unreadable,
            "a transcript that cannot be opened right now is unreadable"
        );
    }

    #[test]
    fn oversized_buffer_is_capped() {
        let (_dir, path) = temp_transcript("oversized_buffer_is_capped");
        let mut tailer = Tailer::new(path.clone());

        // Nine mebibytes without a newline, then a newline and a completing
        // line.
        append_to(&path, &"x".repeat(9 * 1024 * 1024));

        let mut lines = Vec::new();
        for _ in 0..4 {
            let result = tailer.poll();
            assert!(
                tailer.buffer.len() <= MAX_BUFFER_BYTES,
                "the buffer grew to {} bytes",
                tailer.buffer.len()
            );
            lines.extend(result.lines);
        }

        append_to(&path, &format!("\n{}\n", completing_line()));

        for _ in 0..4 {
            let result = tailer.poll();
            assert!(tailer.buffer.len() <= MAX_BUFFER_BYTES);
            lines.extend(result.lines);
        }

        assert!(
            lines.iter().any(|line| line == &completing_line()),
            "the completing line must still be detected after the resync"
        );
    }

    #[test]
    fn the_buffer_never_grows_past_the_cap() {
        let (_dir, path) = temp_transcript("the_buffer_never_grows_past_the_cap");
        let mut tailer = Tailer::new(path.clone());

        append_to(&path, &"x".repeat(9 * 1024 * 1024));

        for _ in 0..4 {
            tailer.poll();
        }

        assert!(
            tailer.high_water <= MAX_BUFFER_BYTES,
            "the buffer reached {} bytes",
            tailer.high_water
        );
    }

    /// The buffer cap is a high-water mark: a transcript of exactly the cap's
    /// size fills the buffer to the brim, and one byte more does not push it
    /// over.
    #[test]
    fn the_buffer_cap_is_exact() {
        let (_dir, path) = temp_transcript("the_buffer_cap_is_exact");
        let mut tailer = Tailer::new(path.clone());

        // Exactly the cap, without a newline: the buffer holds all of it.
        append_to(&path, &"x".repeat(MAX_BUFFER_BYTES));

        for _ in 0..3 {
            tailer.poll();
        }

        assert_eq!(tailer.buffer.len(), MAX_BUFFER_BYTES);
        assert_eq!(tailer.high_water, MAX_BUFFER_BYTES);

        // One byte more: the buffer is resynced and stays inside the cap.
        append_to(&path, "x");

        for _ in 0..2 {
            tailer.poll();
        }

        assert!(
            tailer.high_water <= MAX_BUFFER_BYTES,
            "the buffer reached {} bytes",
            tailer.high_water
        );
    }

    #[test]
    fn an_unchanged_buffer_is_not_parsed_again() {
        let (_dir, path) = temp_transcript("an_unchanged_buffer_is_not_parsed_again");
        let mut tailer = Tailer::new(path.clone());

        // A line that never gets its newline and never becomes a JSON
        // object: the buffer stays as it is, and parsing it again would cost
        // megabytes of JSON on every poll.
        append_to(&path, r#"{"type":"assis"#);

        for _ in 0..3 {
            assert!(tailer.poll().lines.is_empty());
        }

        let parses = tailer.parses;
        assert_eq!(parses, 1, "the stalled line is parsed once");

        for _ in 0..5 {
            assert!(tailer.poll().lines.is_empty());
        }

        assert_eq!(
            tailer.parses,
            parses,
            "an unchanged buffer must not be parsed again"
        );
    }
}
