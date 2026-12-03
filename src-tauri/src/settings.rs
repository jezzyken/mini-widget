//! The widget's own persisted configuration.
//!
//! One file, one responsibility: where the config lives, what shape it has,
//! and how it is read and written. Nothing here knows what an API key or a
//! session id means, nor anything about polling — that is other modules'
//! business.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// Directory name under `%APPDATA%`, matching the Tauri bundle identifier.
const APP_DIR_NAME: &str = "com.minimaxusage.widget";

/// File name of the config inside [`APP_DIR_NAME`].
const CONFIG_FILE_NAME: &str = "config.json";

/// Serde default for [`Settings::monitoring_enabled`].
///
/// Monitoring is on unless the user explicitly turns it off.
fn default_true() -> bool {
    true
}

/// The widget's persisted settings.
///
/// `Default` is implemented by hand rather than derived: a derived `Default`
/// would set `monitoring_enabled` to `false`, but the widget starts with
/// monitoring enabled.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Settings {
    /// MiniMax API key, if the user has configured one.
    #[serde(default)]
    pub api_key: Option<String>,
    /// Whether the widget is currently polling for usage.
    #[serde(default = "default_true")]
    pub monitoring_enabled: bool,
    /// Claude session id whose usage the widget follows, if any.
    #[serde(default)]
    pub watched_session_id: Option<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            api_key: None,
            monitoring_enabled: true,
            watched_session_id: None,
        }
    }
}

impl Settings {
    /// The directory holding the widget's config: `%APPDATA%\com.minimaxusage.widget`.
    ///
    /// Falls back to the system temp directory when `APPDATA` is not set.
    pub fn config_dir() -> PathBuf {
        std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir)
            .join(APP_DIR_NAME)
    }

    /// The full path of the config file.
    pub fn config_path() -> PathBuf {
        Self::config_dir().join(CONFIG_FILE_NAME)
    }

    /// Loads the settings from the default config path.
    pub fn load() -> Settings {
        Self::load_from(&Self::config_path())
    }

    /// Loads the settings from `path`.
    ///
    /// Never panics and never fails: a missing, unreadable or malformed file
    /// yields the defaults.
    pub fn load_from(path: &Path) -> Settings {
        match std::fs::read_to_string(path) {
            Ok(raw) => serde_json::from_str(&raw).unwrap_or_default(),
            Err(_) => Settings::default(),
        }
    }

    /// Saves the settings to the default config path.
    pub fn save(&self) -> Result<(), String> {
        self.save_to(&Self::config_path())
    }

    /// Saves the settings to `path`, creating the parent directory if needed.
    pub fn save_to(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("failed to create {}: {e}", parent.display()))?;
        }
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| format!("failed to serialize settings: {e}"))?;
        std::fs::write(path, json).map_err(|e| format!("failed to write {}: {e}", path.display()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fresh, empty directory for one test, named after the test so that
    /// tests never share state and a leftover directory from an earlier run
    /// cannot influence the result.
    fn temp_dir_for(test_name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("minimax_usage_widget_settings_{test_name}"));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("failed to create temp dir");
        dir
    }

    #[test]
    fn missing_file_yields_defaults() {
        let dir = temp_dir_for("missing_file_yields_defaults");
        let path = dir.join("config.json");

        let settings = Settings::load_from(&path);

        assert!(settings.monitoring_enabled);
        assert!(settings.api_key.is_none());
        assert!(settings.watched_session_id.is_none());
    }

    #[test]
    fn existing_file_is_read() {
        let dir = temp_dir_for("existing_file_is_read");
        let path = dir.join("config.json");
        std::fs::write(
            &path,
            r#"{"api_key":"sk-cp-x","monitoring_enabled":false,"watched_session_id":"e7bf25f2-dc2b-494a-b1ce-329474f6c67a"}"#,
        )
        .expect("failed to write config");

        let settings = Settings::load_from(&path);

        assert_eq!(settings.api_key.as_deref(), Some("sk-cp-x"));
        assert!(!settings.monitoring_enabled);
        assert_eq!(
            settings.watched_session_id.as_deref(),
            Some("e7bf25f2-dc2b-494a-b1ce-329474f6c67a")
        );
    }

    #[test]
    fn absent_monitoring_field_defaults_to_true() {
        let dir = temp_dir_for("absent_monitoring_field_defaults_to_true");
        let path = dir.join("config.json");
        std::fs::write(&path, r#"{"api_key":"sk-cp-x"}"#).expect("failed to write config");

        let settings = Settings::load_from(&path);

        assert!(settings.monitoring_enabled);
        assert_eq!(settings.api_key.as_deref(), Some("sk-cp-x"));
    }

    #[test]
    fn malformed_json_yields_defaults() {
        let dir = temp_dir_for("malformed_json_yields_defaults");
        let path = dir.join("config.json");
        std::fs::write(&path, "not json").expect("failed to write config");

        let settings = Settings::load_from(&path);

        assert!(settings.monitoring_enabled);
        assert!(settings.api_key.is_none());
        assert!(settings.watched_session_id.is_none());
    }

    #[test]
    fn round_trip_preserves_all_fields() {
        let dir = temp_dir_for("round_trip_preserves_all_fields");
        let path = dir.join("config.json");
        let settings = Settings {
            api_key: Some("sk-cp-y".to_string()),
            monitoring_enabled: false,
            watched_session_id: Some("e7bf25f2-dc2b-494a-b1ce-329474f6c67a".to_string()),
        };

        settings.save_to(&path).expect("save_to failed");
        let loaded = Settings::load_from(&path);

        assert_eq!(settings, loaded);
    }

    #[test]
    fn save_to_creates_parent_directory() {
        let dir = temp_dir_for("save_to_creates_parent_directory");
        let path = dir.join("nested").join("dir").join("config.json");

        let settings = Settings {
            api_key: None,
            monitoring_enabled: true,
            watched_session_id: None,
        };
        settings.save_to(&path).expect("save_to failed");

        assert!(path.exists());
    }
}
