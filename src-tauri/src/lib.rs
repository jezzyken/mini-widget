//! MiniMax Usage Widget — application entry point.
//!
//! The scaffold build: the Tauri app starts, the widget window is created
//! from `tauri.conf.json`, and the opener plugin is registered so the
//! `opener:default` capability is backed by a live plugin. The widget's own
//! state, commands and background loops are added in later tasks.

pub mod alarm;
pub mod key;
pub mod quota;
pub mod session;
pub mod settings;
pub mod state;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[cfg(test)]
mod tests {
    /// Guards the configuration the later tasks build on: the widget's bundle
    /// identifier and its window geometry must not drift silently.
    ///
    /// The config is read straight from `tauri.conf.json` rather than through
    /// `tauri::generate_context!()` because the macro requires `dist/` to exist
    /// at compile time and `dist/` is gitignored, so `cargo test` would fail on
    /// a clean checkout.
    #[test]
    fn scaffold_builds() {
        let config_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tauri.conf.json");
        let raw = std::fs::read_to_string(&config_path)
            .unwrap_or_else(|e| panic!("failed to read {}: {e}", config_path.display()));

        let conf: serde_json::Value =
            serde_json::from_str(&raw).expect("tauri.conf.json is not valid JSON");

        assert_eq!(conf["identifier"], "com.minimaxusage.widget");

        let window = &conf["app"]["windows"][0];
        assert_eq!(window["width"], 300);
        assert_eq!(window["height"], 224);
        assert_eq!(window["decorations"], false);
    }
}
