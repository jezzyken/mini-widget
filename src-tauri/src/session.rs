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
//! A background agent that finishes writes into the same transcript, but it
//! is not the session's own turn, and it must never ring the alarm.
//!
//! A turn does not end where the answer ends: Claude Code writes a `system`
//! record with the subtype `turn_duration` right after a turn is over. That
//! record carries `pendingBackgroundAgentCount`, the number of background
//! subagents that were still running when the turn ended. The harness omits
//! the field entirely when nothing is pending — it never writes a `0` — so an
//! absent field is what says that the session is idle.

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

/// Whether a record belongs to a background agent rather than to the
/// watched session.
///
/// The field is absent from the session's own records — a real turn-end
/// record does not carry it — so an absent field is not a sidechain. A field
/// that is present but is not an explicit `false` counts as a sidechain: a
/// value that cannot be read as a boolean is never read as "not a
/// sidechain", so a malformed record fails safe and never ends the
/// session's turn or rings the alarm.
fn is_sidechain(value: &serde_json::Value) -> bool {
    match value.get("isSidechain") {
        Some(field) => field != &serde_json::Value::Bool(false),
        None => false,
    }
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

    if is_sidechain(&value) {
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

/// What Claude Code recorded when a turn ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TurnEnd {
    /// The turn ended and no background subagent was still running.
    Idle,
    /// The turn ended with this many background subagents still running.
    SubagentsPending(u32),
}

/// Decides whether a transcript line records the end of a turn.
///
/// Claude Code writes a `system` record with the subtype `turn_duration`
/// right after a turn is over. The record carries the number of background
/// subagents that were still running at that moment, and the harness omits
/// the field entirely when nothing was pending.
///
/// A record of a sidechain is not a turn end: it belongs to a background
/// agent, not to the watched session.
///
/// The count is read as a number and rounded, so a count written as `2.0` is
/// the number it says it is.
///
/// A count that cannot be read is never read as "idle": a malformed count is
/// treated as one pending subagent, so the alarm waits rather than ringing
/// on work that is still going on.
pub fn turn_end_from_line(line: &str) -> Option<TurnEnd> {
    let value: serde_json::Value = serde_json::from_str(line).ok()?;

    if value.get("type").and_then(serde_json::Value::as_str) != Some("system") {
        return None;
    }

    if value.get("subtype").and_then(serde_json::Value::as_str) != Some("turn_duration") {
        return None;
    }

    if is_sidechain(&value) {
        return None;
    }

    let count = match value.get("pendingBackgroundAgentCount") {
        // The harness leaves the field out when nothing is pending.
        None => return Some(TurnEnd::Idle),
        Some(count) => count,
    };

    match count.as_f64() {
        // A count of zero says the same thing as an absent count.
        Some(pending) if pending == 0.0 => Some(TurnEnd::Idle),
        Some(pending) if pending > 0.0 => {
            let pending = pending.round().max(1.0);
            Some(TurnEnd::SubagentsPending(pending.min(u32::MAX as f64) as u32))
        }
        // A count that cannot be read, or that is negative, is never read as
        // idle: it is one pending subagent, so the alarm waits.
        _ => Some(TurnEnd::SubagentsPending(1)),
    }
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

    /// A queue operation that announces a finished background agent.
    ///
    /// The shape is taken from the corpus, but the body is shortened: the
    /// point of the fixture is the envelope, not the report the agent
    /// carried.
    const TASK_NOTIFICATION: &str = r#"{"type":"queue-operation","operation":"enqueue","sessionId":"e7bf25f2-dc2b-494a-b1ce-329474f6c67a","content":"<task-notification>\n<task-id>af838bf38badac474</task-id>\n<status>completed</status>\n<summary>Agent \"Builder check on design doc\" finished</summary>\n</task-notification>"}"#;

    #[test]
    fn only_the_end_of_the_session_turn_completes() {
        // The alarm rings for the session's own turn ending, and for
        // nothing else. The notification of a background agent that has
        // finished lives in the same transcript, and it must not complete
        // anything.
        assert!(completion_from_line(TASK_NOTIFICATION).is_none());

        // The one trigger that stays: an assistant turn that ends with a
        // text block.
        let completion = completion_from_line(&end_turn_with_text("The work is done."))
            .expect("end_turn with text should complete");
        assert_eq!(completion.excerpt, "The work is done.");

        // The parser of the agent notification must not come back. The
        // needles are assembled from pieces, so that this test does not
        // mention the names it looks for.
        let parser = ["agent", "_notification_from_line"].concat();
        let kind = ["Agent", "Completion"].concat();

        let session_source = include_str!("session.rs");
        let lib_source = include_str!("lib.rs");

        assert!(
            !session_source.contains(&parser),
            "the session module still parses agent notifications"
        );
        assert!(
            !session_source.contains(&kind),
            "the session module still knows the agent completion kind"
        );
        assert!(
            !lib_source.contains(&parser),
            "the watch loop still listens for agent notifications"
        );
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

    /// Builds a `system` / `turn_duration` line.
    ///
    /// The pending-count field is left out entirely when `count` is `None`,
    /// which is how the harness writes the record when nothing is pending.
    fn turn_end_line(count: Option<&str>) -> String {
        match count {
            Some(count) => format!(
                r#"{{"type":"system","subtype":"turn_duration","durationMs":12345,"messageCount":7,"pendingBackgroundAgentCount":{count}}}"#
            ),
            None => {
                r#"{"type":"system","subtype":"turn_duration","durationMs":12345,"messageCount":7}"#
                    .to_string()
            }
        }
    }

    #[test]
    fn turn_end_reports_the_pending_subagent_count() {
        let line = turn_end_line(Some("2"));

        let end = turn_end_from_line(&line).expect("a turn_duration record is a turn end");

        assert_eq!(end, TurnEnd::SubagentsPending(2));
    }

    #[test]
    fn an_absent_count_means_the_session_is_idle() {
        let line = turn_end_line(None);

        let end = turn_end_from_line(&line).expect("a turn_duration record is a turn end");

        assert_eq!(end, TurnEnd::Idle);
    }

    #[test]
    fn a_zero_count_means_the_session_is_idle() {
        let line = turn_end_line(Some("0"));

        let end = turn_end_from_line(&line).expect("a turn_duration record is a turn end");

        assert_eq!(end, TurnEnd::Idle);
    }

    #[test]
    fn a_malformed_count_is_not_idle() {
        let line = turn_end_line(Some("\"two\""));

        let end = turn_end_from_line(&line).expect("a turn_duration record is a turn end");

        assert_eq!(
            end,
            TurnEnd::SubagentsPending(1),
            "a count that cannot be read must never be read as idle"
        );
    }

    #[test]
    fn an_assistant_line_is_not_a_turn_end() {
        let line = end_turn_with_text("Done.");

        assert!(turn_end_from_line(&line).is_none());
    }

    #[test]
    fn a_system_line_that_is_not_a_turn_duration_is_not_a_turn_end() {
        let line = r#"{"type":"system","subtype":"compact_boundary","durationMs":1}"#.to_string();

        assert!(turn_end_from_line(&line).is_none());
    }

    #[test]
    fn a_malformed_line_is_not_a_turn_end() {
        assert!(turn_end_from_line("not json at all").is_none());
    }

    /// A count written as a float is the number it says it is.
    #[test]
    fn a_float_count_is_read_as_the_number_it_is() {
        let line = turn_end_line(Some("2.0"));

        let end = turn_end_from_line(&line).expect("a turn_duration record is a turn end");

        assert_eq!(end, TurnEnd::SubagentsPending(2));
    }

    /// A sidechain record belongs to a background agent, not to the session.
    #[test]
    fn a_sidechain_turn_end_is_not_a_turn_end() {
        let line = r#"{"type":"system","subtype":"turn_duration","isSidechain":true,"durationMs":12345,"messageCount":7}"#.to_string();

        assert!(
            turn_end_from_line(&line).is_none(),
            "a sidechain record must never end the session's turn"
        );
    }

    /// A turn-end record that carries the given `isSidechain` value.
    fn turn_end_line_with_sidechain(sidechain: &str) -> String {
        format!(
            r#"{{"type":"system","subtype":"turn_duration","isSidechain":{sidechain},"durationMs":12345,"messageCount":7}}"#
        )
    }

    /// An assistant line that ends its turn with a text block and carries the
    /// given `isSidechain` value.
    fn end_turn_with_text_and_sidechain(text: &str, sidechain: &str) -> String {
        format!(
            r#"{{"type":"assistant","isSidechain":{sidechain},"message":{{"stop_reason":"end_turn","model":"claude-x","content":[{{"type":"text","text":{}}}]}}}}"#,
            quoted(text)
        )
    }

    #[test]
    fn an_absent_sidechain_field_is_the_session_own_turn_end() {
        let line = turn_end_line(None);

        assert!(!line.contains("isSidechain"));
        assert_eq!(
            turn_end_from_line(&line),
            Some(TurnEnd::Idle),
            "a missing isSidechain means the record is the session's own turn end"
        );
    }

    #[test]
    fn a_false_sidechain_field_is_the_session_own_turn_end() {
        let line = turn_end_line_with_sidechain("false");

        assert_eq!(
            turn_end_from_line(&line),
            Some(TurnEnd::Idle),
            "an explicit false means the record is the session's own turn end"
        );
    }

    #[test]
    fn a_true_sidechain_field_is_not_a_turn_end() {
        let line = turn_end_line_with_sidechain("true");

        assert!(
            turn_end_from_line(&line).is_none(),
            "a sidechain record must never end the session's turn"
        );
    }

    #[test]
    fn a_non_boolean_sidechain_field_is_not_a_turn_end() {
        for value in ["\"true\"", "1", "null"] {
            let line = turn_end_line_with_sidechain(value);

            assert!(
                turn_end_from_line(&line).is_none(),
                "a sidechain field that cannot be read as a boolean must never end the session's turn: {value}"
            );
        }
    }

    #[test]
    fn a_false_sidechain_field_is_a_completion() {
        let line = end_turn_with_text_and_sidechain("Done.", "false");

        assert!(
            completion_from_line(&line).is_some(),
            "an explicit false means the entry is not a sidechain"
        );
    }

    #[test]
    fn a_non_boolean_sidechain_field_is_not_a_completion() {
        for value in ["\"true\"", "1", "null"] {
            let line = end_turn_with_text_and_sidechain("Done.", value);

            assert!(
                completion_from_line(&line).is_none(),
                "a sidechain field that cannot be read as a boolean must never be a completion: {value}"
            );
        }
    }
}
