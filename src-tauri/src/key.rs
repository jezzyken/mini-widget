//! Where the MiniMax API key comes from.
//!
//! Three sources, in order: an explicit environment variable, the key saved in
//! the widget's own config, and the token in the user's Claude settings.
//! Resolution never panics and never yields an empty string.

use std::path::{Path, PathBuf};

use crate::settings::Settings;

/// Name of the environment variable that overrides every other source.
const ENV_KEY_VAR: &str = "MINIMAX_WIDGET_KEY";

/// Name of the Claude settings file, relative to the user's home directory.
const CLAUDE_DIR_NAME: &str = ".claude";
/// File name of the Claude settings file.
const CLAUDE_SETTINGS_FILE_NAME: &str = "settings.json";

/// Resolves the API key from the three known sources, in order.
///
/// `env_key` wins if it is not empty; otherwise the key saved in `config` is
/// used; otherwise the token found in the Claude settings file at
/// `claude_settings` is used. Empty values are treated as absent, so the
/// result is never an empty string.
pub fn resolve(env_key: Option<&str>, config: &Settings, claude_settings: &Path) -> Option<String> {
    if let Some(key) = non_empty(env_key) {
        return Some(key.to_string());
    }
    if let Some(key) = non_empty(config.api_key.as_deref()) {
        return Some(key.to_string());
    }
    claude_token(claude_settings)
}

/// Resolves the API key from the default sources.
///
/// Uses the `MINIMAX_WIDGET_KEY` environment variable, the saved widget
/// settings, and the user's Claude settings file.
pub fn resolve_default() -> Option<String> {
    let env_key = std::env::var(ENV_KEY_VAR).ok();
    let config = Settings::load();
    resolve(env_key.as_deref(), &config, &claude_settings_path())
}

/// The path of the user's Claude settings file: `%USERPROFILE%\.claude\settings.json`.
///
/// Falls back to the system temp directory when `USERPROFILE` is not set.
pub fn claude_settings_path() -> PathBuf {
    std::env::var_os("USERPROFILE")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join(CLAUDE_DIR_NAME)
        .join(CLAUDE_SETTINGS_FILE_NAME)
}

/// Reads `env.ANTHROPIC_AUTH_TOKEN` from the Claude settings file.
///
/// The file is parsed as a generic JSON value rather than a typed struct, so
/// one unexpected value elsewhere in the file cannot discard the whole
/// object. A missing, unreadable or malformed file yields no token.
fn claude_token(claude_settings: &Path) -> Option<String> {
    let raw = std::fs::read_to_string(claude_settings).ok()?;
    let value: serde_json::Value = serde_json::from_str(&raw).ok()?;
    let token = value.get("env")?.get("ANTHROPIC_AUTH_TOKEN")?.as_str()?;
    non_empty(Some(token)).map(str::to_string)
}

/// Returns the value when it is present and not empty, `None` otherwise.
fn non_empty(value: Option<&str>) -> Option<&str> {
    value.filter(|v| !v.trim().is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Settings;

    /// A fresh, empty directory for one test, named after the test so that
    /// tests never share state and a leftover directory from an earlier run
    /// cannot influence the result.
    fn temp_dir_for(test_name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("minimax_usage_widget_key_{test_name}"));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("failed to create temp dir");
        dir
    }

    /// Writes `body` to a `settings.json` in a fresh directory and returns the
    /// path to it.
    fn claude_settings_with(test_name: &str, body: &str) -> PathBuf {
        let dir = temp_dir_for(test_name);
        let path = dir.join("settings.json");
        std::fs::write(&path, body).expect("failed to write claude settings");
        path
    }

    /// A config that already carries a key.
    fn config_with_key() -> Settings {
        Settings {
            api_key: Some("sk-cp-config".to_string()),
            ..Settings::default()
        }
    }

    /// A config with no key at all.
    fn config_without_key() -> Settings {
        Settings {
            api_key: None,
            ..Settings::default()
        }
    }

    #[test]
    fn env_key_wins() {
        let claude = claude_settings_with(
            "env_key_wins",
            r#"{"env":{"ANTHROPIC_AUTH_TOKEN":"sk-cp-claude"}}"#,
        );

        let key = resolve(Some("sk-cp-env"), &config_with_key(), &claude);

        assert_eq!(key.as_deref(), Some("sk-cp-env"));
    }

    #[test]
    fn config_key_beats_claude() {
        let claude = claude_settings_with(
            "config_key_beats_claude",
            r#"{"env":{"ANTHROPIC_AUTH_TOKEN":"sk-cp-claude"}}"#,
        );

        let key = resolve(None, &config_with_key(), &claude);

        assert_eq!(key.as_deref(), Some("sk-cp-config"));
    }

    #[test]
    fn claude_token_used_last() {
        let claude = claude_settings_with(
            "claude_token_used_last",
            r#"{"env":{"ANTHROPIC_AUTH_TOKEN":"sk-cp-claude"}}"#,
        );

        let key = resolve(None, &config_without_key(), &claude);

        assert_eq!(key.as_deref(), Some("sk-cp-claude"));
    }

    #[test]
    fn missing_claude_file_returns_none() {
        let dir = temp_dir_for("missing_claude_file_returns_none");
        let missing = dir.join("does-not-exist.json");

        let key = resolve(None, &config_without_key(), &missing);

        assert!(key.is_none());
    }

    #[test]
    fn claude_file_without_env_returns_none() {
        let claude = claude_settings_with("claude_file_without_env_returns_none", r#"{"other":1}"#);

        let key = resolve(None, &config_without_key(), &claude);

        assert!(key.is_none());
    }

    #[test]
    fn claude_file_without_token_returns_none() {
        let claude = claude_settings_with(
            "claude_file_without_token_returns_none",
            r#"{"env":{"FOO":"bar"}}"#,
        );

        let key = resolve(None, &config_without_key(), &claude);

        assert!(key.is_none());
    }

    #[test]
    fn non_string_token_is_ignored() {
        let claude = claude_settings_with(
            "non_string_token_is_ignored",
            r#"{"env":{"ANTHROPIC_AUTH_TOKEN":123}}"#,
        );

        let key = resolve(None, &config_without_key(), &claude);

        assert!(key.is_none());
    }

    /// A non-string value sitting next to the token inside `env` must not
    /// cost us the token.
    ///
    /// This is the case that tells the two possible implementations apart. If
    /// the file were deserialized into a typed struct (for example
    /// `env: HashMap<String, String>` or `env: Env { ANTHROPIC_AUTH_TOKEN:
    /// String }`), the `123` would make deserialization fail and the whole
    /// file — and with it the token — would be lost. Parsing into
    /// `serde_json::Value` simply never looks at the neighbouring value, so
    /// the token survives.
    #[test]
    fn non_string_sibling_in_env_does_not_poison_the_token() {
        let claude = claude_settings_with(
            "non_string_sibling_in_env_does_not_poison_the_token",
            r#"{"env":{"ANTHROPIC_AUTH_TOKEN":"sk-cp-claude","OTHER":123}}"#,
        );

        let key = resolve(None, &config_without_key(), &claude);

        assert_eq!(key.as_deref(), Some("sk-cp-claude"));
    }

    /// The same property for a non-string value next to `env` at the top
    /// level of the file.
    ///
    /// This case is weaker than the one above — serde ignores unknown fields
    /// by default, so a typed struct would also pass it — but it pins the
    /// documented behaviour that a bad value elsewhere in the file never
    /// costs us the key.
    #[test]
    fn non_string_sibling_beside_env_does_not_poison_the_token() {
        let claude = claude_settings_with(
            "non_string_sibling_beside_env_does_not_poison_the_token",
            r#"{"env":{"ANTHROPIC_AUTH_TOKEN":"sk-cp-claude"},"other":123}"#,
        );

        let key = resolve(None, &config_without_key(), &claude);

        assert_eq!(key.as_deref(), Some("sk-cp-claude"));
    }

    #[test]
    fn empty_env_key_is_skipped() {
        let claude = claude_settings_with(
            "empty_env_key_is_skipped",
            r#"{"env":{"ANTHROPIC_AUTH_TOKEN":"sk-cp-claude"}}"#,
        );

        let key = resolve(Some(""), &config_with_key(), &claude);

        assert_eq!(key.as_deref(), Some("sk-cp-config"));
    }
}
