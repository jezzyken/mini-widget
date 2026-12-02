//! MiniMax Usage Widget — application entry point.
//!
//! The scaffold build: the Tauri app starts, the widget window is created
//! from `tauri.conf.json`, and the opener plugin is registered so the
//! `opener:default` capability is backed by a live plugin. The widget's own
//! state, commands and background loops are added in later tasks.

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[cfg(test)]
mod tests {
    #[test]
    fn scaffold_builds() {
        assert!(true);
    }
}
