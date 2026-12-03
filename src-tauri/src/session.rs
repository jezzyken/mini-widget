//! Detecting when a watched Claude Code session has finished a turn.
//!
//! Claude Code appends one JSON object per line to
//! `~/.claude/projects/<encoded-cwd>/<session-id>.jsonl`. There is no
//! "result" entry type: the signal that the agent has answered lives in
//! `message.stop_reason`, and only the `end_turn` entries that also carry a
//! *text* block hold the agent's final answer. A `end_turn` entry with only
//! a thinking block is an intermediate step, not a finish.

/// The maximum length of an excerpt, in characters.
pub const EXCERPT_LIMIT: usize = 140;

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
}
