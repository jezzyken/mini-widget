//! The widget's own log file.
//!
//! A release build has no console window, so `eprintln!` goes nowhere. Every
//! message the widget wants to say is therefore written to a file under
//! `%LOCALAPPDATA%` as well, where the user can find it.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// Directory name under `%LOCALAPPDATA%`, matching the Tauri bundle
/// identifier.
const APP_DIR_NAME: &str = "com.minimaxusage.widget";

/// File name of the log inside [`APP_DIR_NAME`].
const LOG_FILE_NAME: &str = "widget.log";

/// The directory the log lives in: `%LOCALAPPDATA%\com.minimaxusage.widget`.
///
/// Falls back to the system temp directory when `LOCALAPPDATA` is not set.
pub fn log_dir() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join(APP_DIR_NAME)
}

/// The path of the log file.
pub fn log_path() -> PathBuf {
    log_dir().join(LOG_FILE_NAME)
}

/// Writes a message to the log file and to stderr.
///
/// A log file that cannot be written is not worth an error of its own: the
/// message is still on stderr, and the failure is reported there too.
pub fn log(message: &str) {
    eprintln!("widget: {message}");

    let dir = log_dir();
    if let Err(error) = std::fs::create_dir_all(&dir) {
        eprintln!("widget: could not create {}: {error}", dir.display());
        return;
    }

    if let Err(error) = write_line(&log_path(), message) {
        eprintln!("widget: could not write the log file: {error}");
    }
}

/// Appends one timestamped line to the log file at `path`.
fn write_line(path: &Path, message: &str) -> Result<(), String> {
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .map_err(|e| format!("failed to open {}: {e}", path.display()))?;

    writeln!(file, "[{}] {message}", timestamp())
        .map_err(|e| format!("failed to write {}: {e}", path.display()))
}

/// The current time, in seconds since the epoch.
fn timestamp() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|since| since.as_secs())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::TempDir;

    #[test]
    fn a_message_lands_in_the_log_file() {
        let dir = TempDir::new("a_message_lands_in_the_log_file");
        let path = dir.join("widget.log");

        write_line(&path, "the widget said something").expect("write_line failed");

        let contents = std::fs::read_to_string(&path).expect("failed to read the log");
        assert!(contents.contains("the widget said something"));
    }

    #[test]
    fn the_log_is_appended_to_and_never_truncated() {
        let dir = TempDir::new("the_log_is_appended_to_and_never_truncated");
        let path = dir.join("widget.log");

        write_line(&path, "first").expect("write_line failed");
        write_line(&path, "second").expect("write_line failed");

        let contents = std::fs::read_to_string(&path).expect("failed to read the log");
        assert!(contents.contains("first"));
        assert!(contents.contains("second"));
    }

    #[test]
    fn the_log_path_is_pinned() {
        let path = log_path();

        assert_eq!(path.file_name().and_then(|n| n.to_str()), Some("widget.log"));
        assert_eq!(
            path.parent().and_then(|p| p.file_name()).and_then(|n| n.to_str()),
            Some("com.minimaxusage.widget")
        );
    }
}
