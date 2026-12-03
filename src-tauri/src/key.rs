//! Where the MiniMax API key comes from.
//!
//! Three sources, in order: an explicit environment variable, the key saved in
//! the widget's own config, and the token in the user's Claude settings.
//! Resolution never panics and never yields an empty string.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use crate::settings::Settings;

/// Name of the environment variable that overrides every other source.
const ENV_KEY_VAR: &str = "MINIMAX_WIDGET_KEY";

/// Name of the Claude settings file, relative to the user's home directory.
const CLAUDE_DIR_NAME: &str = ".claude";
/// File name of the Claude settings file.
const CLAUDE_SETTINGS_FILE_NAME: &str = "settings.json";

/// Where the API key in use came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// The `MINIMAX_WIDGET_KEY` environment variable.
    Environment,
    /// The key saved in the widget's own settings.
    Config,
    /// The token in the user's Claude settings file.
    Claude,
}

impl Source {
    /// The name the widget shows for this source.
    pub fn as_str(self) -> &'static str {
        match self {
            Source::Environment => "environment",
            Source::Config => "config",
            Source::Claude => "claude",
        }
    }
}

/// The API key in use, and where it came from.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Resolution {
    /// The key, if one was found.
    pub key: Option<String>,
    /// Where the key came from, if there is a key.
    pub source: Option<Source>,
}

/// Resolves the API key from the three known sources, in order.
///
/// `env_key` wins if it is not empty; otherwise the key saved in the widget's
/// own settings is used; otherwise the token found in the Claude settings
/// file at `claude_settings` is used. Empty values are treated as absent, so
/// the result is never an empty string.
pub fn resolve(
    env_key: Option<&str>,
    saved_key: Option<&str>,
    claude_settings: &Path,
) -> Option<String> {
    resolve_all(env_key, saved_key, claude_settings).key
}

/// Resolves the API key and the source it came from.
///
/// The source is what the card names, so that a key saved in the settings is
/// not silently overridden by the environment variable.
pub fn resolve_all(
    env_key: Option<&str>,
    saved_key: Option<&str>,
    claude_settings: &Path,
) -> Resolution {
    if let Some(key) = non_empty(env_key) {
        return Resolution {
            key: Some(key.to_string()),
            source: Some(Source::Environment),
        };
    }

    if let Some(key) = non_empty(saved_key) {
        return Resolution {
            key: Some(key.to_string()),
            source: Some(Source::Config),
        };
    }

    match claude_token(claude_settings) {
        Some(token) => Resolution {
            key: Some(token),
            source: Some(Source::Claude),
        },
        None => Resolution::default(),
    }
}

/// Resolves the API key from the default sources.
///
/// Uses the `MINIMAX_WIDGET_KEY` environment variable, the saved widget
/// settings, and the user's Claude settings file.
pub fn resolve_default() -> Option<String> {
    resolve_default_from(&Settings::load())
}

/// Resolves the API key from the default sources, using settings that were
/// already loaded.
///
/// The caller loads the settings once, so that the config file is not read
/// twice at startup.
pub fn resolve_default_from(settings: &Settings) -> Option<String> {
    resolve(
        env_key().as_deref(),
        settings.api_key.as_deref(),
        &claude_settings_path(),
    )
}

/// The value of the `MINIMAX_WIDGET_KEY` environment variable.
///
/// The variable is read as an OS string, like every other environment
/// variable the widget reads; a value that is not valid UTF-8 is ignored.
pub fn env_key() -> Option<String> {
    std::env::var_os(ENV_KEY_VAR).and_then(|value| value.into_string().ok())
}

/// The path of the user's Claude settings file: `%USERPROFILE%\.claude\settings.json`.
///
/// Falls back to the system temp directory when `USERPROFILE` is not set.
pub fn claude_settings_path() -> PathBuf {
    path_from(std::env::var_os("USERPROFILE").as_deref())
}

/// The Claude settings path for the given home directory.
///
/// The home directory is a parameter rather than an environment lookup, so
/// that the path can be tested without mutating the process's environment.
pub fn path_from(userprofile: Option<&OsStr>) -> PathBuf {
    userprofile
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

/// Returns the value when it is present and not empty, trimmed.
///
/// A key is copied out of a file or an environment variable, so it can carry
/// whitespace that the API would reject.
fn non_empty(value: Option<&str>) -> Option<&str> {
    value.map(str::trim).filter(|trimmed| !trimmed.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::TempDir;

    /// Writes `body` to a `settings.json` in a fresh directory and returns
    /// the path to it.
    fn claude_settings_with(test_name: &str, body: &str) -> (TempDir, PathBuf) {
        let dir = TempDir::new(test_name);
        let path = dir.join("settings.json");
        std::fs::write(&path, body).expect("failed to write claude settings");
        (dir, path)
    }

    #[test]
    fn env_key_wins() {
        let (_dir, claude) = claude_settings_with(
            "env_key_wins",
            r#"{"env":{"ANTHROPIC_AUTH_TOKEN":"sk-cp-claude"}}"#,
        );

        let key = resolve(Some("sk-cp-env"), Some("sk-cp-config"), &claude);

        assert_eq!(key.as_deref(), Some("sk-cp-env"));
    }

    #[test]
    fn config_key_beats_claude() {
        let (_dir, claude) = claude_settings_with(
            "config_key_beats_claude",
            r#"{"env":{"ANTHROPIC_AUTH_TOKEN":"sk-cp-claude"}}"#,
        );

        let key = resolve(None, Some("sk-cp-config"), &claude);

        assert_eq!(key.as_deref(), Some("sk-cp-config"));
    }

    #[test]
    fn claude_token_used_last() {
        let (_dir, claude) = claude_settings_with(
            "claude_token_used_last",
            r#"{"env":{"ANTHROPIC_AUTH_TOKEN":"sk-cp-claude"}}"#,
        );

        let key = resolve(None, None, &claude);

        assert_eq!(key.as_deref(), Some("sk-cp-claude"));
    }

    #[test]
    fn missing_claude_file_returns_none() {
        let dir = TempDir::new("missing_claude_file_returns_none");
        let missing = dir.join("does-not-exist.json");

        let key = resolve(None, None, &missing);

        assert!(key.is_none());
    }

    #[test]
    fn claude_file_without_env_returns_none() {
        let (_dir, claude) =
            claude_settings_with("claude_file_without_env_returns_none", r#"{"other":1}"#);

        let key = resolve(None, None, &claude);

        assert!(key.is_none());
    }

    #[test]
    fn claude_file_without_token_returns_none() {
        let (_dir, claude) = claude_settings_with(
            "claude_file_without_token_returns_none",
            r#"{"env":{"FOO":"bar"}}"#,
        );

        let key = resolve(None, None, &claude);

        assert!(key.is_none());
    }

    #[test]
    fn non_string_token_is_ignored() {
        let (_dir, claude) = claude_settings_with(
            "non_string_token_is_ignored",
            r#"{"env":{"ANTHROPIC_AUTH_TOKEN":123}}"#,
        );

        let key = resolve(None, None, &claude);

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
        let (_dir, claude) = claude_settings_with(
            "non_string_sibling_in_env_does_not_poison_the_token",
            r#"{"env":{"ANTHROPIC_AUTH_TOKEN":"sk-cp-claude","OTHER":123}}"#,
        );

        let key = resolve(None, None, &claude);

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
        let (_dir, claude) = claude_settings_with(
            "non_string_sibling_beside_env_does_not_poison_the_token",
            r#"{"env":{"ANTHROPIC_AUTH_TOKEN":"sk-cp-claude"},"other":123}"#,
        );

        let key = resolve(None, None, &claude);

        assert_eq!(key.as_deref(), Some("sk-cp-claude"));
    }

    #[test]
    fn empty_env_key_is_skipped() {
        let (_dir, claude) = claude_settings_with(
            "empty_env_key_is_skipped",
            r#"{"env":{"ANTHROPIC_AUTH_TOKEN":"sk-cp-claude"}}"#,
        );

        let key = resolve(Some(""), Some("sk-cp-config"), &claude);

        assert_eq!(key.as_deref(), Some("sk-cp-config"));
    }

    /// A key that carries whitespace is trimmed before it is used.
    ///
    /// The key is copied out of a file or an environment variable, so it can
    /// arrive with a stray newline or a space around it.
    #[test]
    fn a_key_is_trimmed() {
        let (_dir, claude) = claude_settings_with(
            "a_key_is_trimmed",
            r#"{"env":{"ANTHROPIC_AUTH_TOKEN":"  sk-cp-claude\n"}}"#,
        );

        assert_eq!(
            resolve(Some("  sk-cp-env  "), None, &claude).as_deref(),
            Some("sk-cp-env")
        );
        assert_eq!(
            resolve(None, Some("\tsk-cp-config "), &claude).as_deref(),
            Some("sk-cp-config")
        );
        assert_eq!(
            resolve(None, None, &claude).as_deref(),
            Some("sk-cp-claude")
        );
    }

    /// A key that is only whitespace is no key at all.
    #[test]
    fn a_blank_key_is_skipped() {
        let (_dir, claude) = claude_settings_with(
            "a_blank_key_is_skipped",
            r#"{"env":{"ANTHROPIC_AUTH_TOKEN":"sk-cp-claude"}}"#,
        );

        let key = resolve(Some("   "), Some("  "), &claude);

        assert_eq!(key.as_deref(), Some("sk-cp-claude"));
    }

    #[test]
    fn the_source_of_the_key_is_reported() {
        let (_dir, claude) = claude_settings_with(
            "the_source_of_the_key_is_reported",
            r#"{"env":{"ANTHROPIC_AUTH_TOKEN":"sk-cp-claude"}}"#,
        );

        assert_eq!(
            resolve_all(Some("sk-cp-env"), None, &claude).source,
            Some(Source::Environment)
        );
        assert_eq!(
            resolve_all(None, Some("sk-cp-config"), &claude).source,
            Some(Source::Config)
        );
        assert_eq!(
            resolve_all(None, None, &claude).source,
            Some(Source::Claude)
        );
        assert_eq!(resolve_all(None, None, &claude).key.as_deref(), Some("sk-cp-claude"));
    }

    /// The Claude settings path is built from the home directory.
    #[test]
    fn the_claude_settings_path_is_built_from_the_home_directory() {
        let path = path_from(Some(OsStr::new("/home/tester")));

        assert_eq!(
            path,
            PathBuf::from("/home/tester")
                .join(".claude")
                .join("settings.json")
        );
    }

    /// Without a home directory the path falls back to the temp directory.
    #[test]
    fn the_claude_settings_path_falls_back_to_the_temp_directory() {
        let path = path_from(None);

        assert_eq!(path.parent().unwrap(), std::env::temp_dir().join(".claude"));
        assert_eq!(path.file_name().unwrap(), "settings.json");
    }

    /// The real path ends in the Claude settings file.
    #[test]
    fn the_claude_settings_path_is_pinned() {
        let path = claude_settings_path();

        assert_eq!(path.file_name().unwrap(), "settings.json");
        assert_eq!(
            path.parent().unwrap().file_name().unwrap(),
            ".claude"
        );
    }

    /// The default resolution uses the settings it is given.
    #[test]
    fn the_default_resolution_uses_the_settings_it_is_given() {
        let settings = Settings {
            api_key: Some("sk-cp-config".to_string()),
            ..Settings::default()
        };

        let key = resolve_default_from(&settings);

        // The environment variable of the machine running the test may be
        // set, and it then wins over the settings.
        match env_key() {
            Some(env) => assert_eq!(key.as_deref(), Some(env.trim())),
            None => assert_eq!(key.as_deref(), Some("sk-cp-config")),
        }
    }
}
