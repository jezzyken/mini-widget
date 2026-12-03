//! MiniMax Usage Widget — application entry point.
//!
//! The app is a small floating widget that shows the remaining MiniMax token
//! plan and follows a Claude session. This module wires the pieces together:
//! the plugins, the eight commands the frontend calls, and the three
//! background loops (polling, transcript watching and the alarm) that keep
//! the widget state fresh.
//!
//! The app emits exactly one event, `"widget-state"`, whose payload is a
//! [`state::WidgetState`]. Every command emits it as well as returning it, so
//! the frontend never has to merge partial updates.

pub mod alarm;
pub mod key;
pub mod quota;
pub mod session;
pub mod settings;
pub mod state;

use std::time::{Duration, Instant};

use tauri::{AppHandle, Emitter, Manager};

use crate::settings::Settings;
use crate::state::{AppState, WatchState, WidgetState};

/// Emits the widget state to the frontend.
fn emit_view(app: &AppHandle, view: &WidgetState) {
    if let Err(error) = app.emit("widget-state", view) {
        eprintln!("widget: could not emit the widget state: {error}");
    }
}

/// Builds the current view and pushes it to the frontend.
///
/// Every command ends with this, so that the frontend always learns about a
/// change without having to ask for it.
fn publish(app: &AppHandle) -> WidgetState {
    let view = app.state::<AppState>().build_view(Instant::now());
    emit_view(app, &view);
    view
}

/// Starts watching a session.
///
/// The transcript is resolved first: when it cannot be found the existing
/// watch is left exactly as it was. The tailer arms at the end of the
/// transcript, so the turns that finished before the watch started are never
/// replayed.
fn start_watch(state: &AppState, session_id: &str) -> Result<(), String> {
    let id = session_id.trim();
    if id.is_empty() {
        return Err("no session id given".to_string());
    }

    let path = session::resolve_session(&session::projects_root(), id)?;
    let title = session::read_title(&path);

    {
        let mut watch = state.watch.lock().unwrap();
        watch.session_id = Some(id.to_string());
        watch.path = Some(path.clone());
        watch.tailer = Some(session::Tailer::new(path));
        watch.title = title;
        watch.state = WatchState::Watching;
    }

    {
        let mut settings = state.settings.lock().unwrap();
        settings.watched_session_id = Some(id.to_string());
        if let Err(error) = settings.save() {
            eprintln!("widget: could not save the settings: {error}");
        }
    }

    Ok(())
}

/// Polls the MiniMax quota.
fn spawn_poll_loop(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        // The interval is created once, which anchors the ticks to the moment
        // the app started.
        let mut ticker = tokio::time::interval(crate::state::POLL_INTERVAL);
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);

        // When a poll fails, no further poll happens before this deadline.
        let mut backoff_until: Option<Instant> = None;

        loop {
            ticker.tick().await;

            let state = app.state::<AppState>();
            let now = Instant::now();

            // The monitoring flag and the ladder are read under one lock, so
            // a pause that lands between the two reads cannot let a request
            // out after the user paused.
            let (enabled, failures) = {
                let monitor = state.monitor.lock().unwrap();
                (
                    monitor.controller.is_enabled(),
                    monitor.controller.failures(),
                )
            };
            if !enabled {
                // Paused: no request, and the backoff ladder is left alone.
                continue;
            }

            // The ladder was reset — the user turned the monitoring back on,
            // or a refresh succeeded — so a pending backoff no longer
            // applies.
            if failures == 0 {
                backoff_until = None;
            }

            if let Some(deadline) = backoff_until && now < deadline {
                continue;
            }

            let key = state.key.lock().unwrap().clone();
            let Some(key) = key else {
                // No key: tell the frontend, but do not count a failure.
                emit_view(&app, &state.build_view(now));
                continue;
            };

            match quota::fetch(&key).await {
                Ok(quota) => {
                    *state.quota.lock().unwrap() = Some(quota);
                    {
                        let mut monitor = state.monitor.lock().unwrap();
                        monitor.last_ok = Some(now);
                        monitor.last_error = None;
                        monitor.controller.record_success();
                    }
                    backoff_until = None;
                    emit_view(&app, &state.build_view(now));
                }
                Err(error) => {
                    let delay = {
                        let mut monitor = state.monitor.lock().unwrap();
                        monitor.last_error = Some(error);
                        // A failed poll means the value on screen is no longer
                        // live, even if the last good poll was recent.
                        monitor.last_ok = None;
                        monitor.controller.record_failure()
                    };
                    backoff_until = Some(now + delay);
                    emit_view(&app, &state.build_view(now));
                }
            }
        }
    });
}

/// Follows the watched transcript and fires the alarm when a turn finishes.
fn spawn_watch_loop(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let mut ticker = tokio::time::interval(Duration::from_secs(2));

        loop {
            ticker.tick().await;

            let state = app.state::<AppState>();
            let now = Instant::now();

            let mut changed = false;
            // The completions are collected while the watch lock is held and
            // fired after it is released, so the alarm lock is never taken
            // while the watch lock is.
            let mut completions: Vec<(Option<String>, String)> = Vec::new();

            {
                // The runtime stays inside the mutex for the whole tick and
                // is mutated in place. A `watch_session` that arrives while
                // the transcript is being read waits for the lock and then
                // writes its watch, instead of having it overwritten by a
                // stale runtime.
                let mut watch = state.watch.lock().unwrap();

                // Nothing is being watched: the runtime is left alone.
                let polled = watch.tailer.as_mut().map(|tailer| tailer.poll());

                if let Some(result) = polled {
                    if result.missing {
                        // The transcript is gone: the session ended. The
                        // tailer stays in place and the alarm is untouched.
                        if watch.state != WatchState::Ended {
                            watch.state = WatchState::Ended;
                            changed = true;
                        }
                    } else if !result.reset {
                        // `reset` marks the lines of a poll as history: they
                        // are ignored for this poll only, and the next poll
                        // is processed normally.
                        for line in &result.lines {
                            if let Some(title) = session::title_from_line(line) {
                                watch.title = Some(title);
                                changed = true;
                            }

                            if let Some(completion) = session::completion_from_line(line) {
                                completions.push((watch.title.clone(), completion.excerpt));
                                changed = true;
                            }
                        }
                    }
                }
            }

            // The watch lock is released here: the alarm is fired without it.
            let mut new_episode: Option<String> = None;

            for (title, excerpt) in completions {
                let fired = {
                    let mut alarm = state.alarm.lock().unwrap();
                    let fired = alarm.fire(title, excerpt.clone(), now);
                    if fired {
                        // The chime played below is this episode's first
                        // chime, so the thirty second grid starts here
                        // rather than with the alarm loop's next tick.
                        alarm.mark_chimed(now);
                    }
                    fired
                };
                if fired {
                    new_episode = Some(excerpt);
                }
            }

            if let Some(excerpt) = new_episode {
                let _ = alarm::play_chime(&alarm::chime_path());
                // A toast that cannot be shown is the difference between
                // "the user was told" and silence, so it is logged.
                if let Err(error) = alarm::show_toast("Claude session finished", &excerpt) {
                    eprintln!("widget: could not show the toast: {error}");
                }
            }

            if changed {
                emit_view(&app, &state.build_view(now));
            }
        }
    });
}

/// Repeats the alarm chime while an episode is ringing.
fn spawn_alarm_loop(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let mut ticker = tokio::time::interval(Duration::from_secs(1));

        loop {
            ticker.tick().await;

            let state = app.state::<AppState>();
            let now = Instant::now();

            let due = {
                let mut alarm = state.alarm.lock().unwrap();
                if alarm.due(now) {
                    alarm.mark_chimed(now);
                    true
                } else {
                    false
                }
            };

            if due {
                // A failure to play is not fatal: the alarm still shows on
                // the card.
                let _ = alarm::play_chime(&alarm::chime_path());
            }
        }
    });
}

/// Returns the current state of the widget.
#[tauri::command]
fn get_state(app: AppHandle) -> WidgetState {
    publish(&app)
}

/// Stores the MiniMax API key.
///
/// Saving a key does not turn the monitoring on: the user decides that.
#[tauri::command]
fn save_key(app: AppHandle, key: String) -> Result<WidgetState, String> {
    let trimmed = key.trim();
    let stored = if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    };

    {
        let state = app.state::<AppState>();
        let mut settings = state.settings.lock().unwrap();
        let previous = settings.api_key.clone();
        settings.api_key = stored.clone();
        if let Err(error) = settings.save() {
            // The key was not written, so it is not taken into use either.
            settings.api_key = previous;
            return Err(error);
        }
    }

    {
        let state = app.state::<AppState>();
        *state.key.lock().unwrap() = stored;
    }

    Ok(publish(&app))
}

/// Turns the polling on or off.
#[tauri::command]
fn set_monitoring(app: AppHandle, enabled: bool) -> WidgetState {
    {
        let state = app.state::<AppState>();
        let mut monitor = state.monitor.lock().unwrap();
        monitor.controller.set_enabled(enabled);
    }

    {
        let state = app.state::<AppState>();
        let mut settings = state.settings.lock().unwrap();
        settings.monitoring_enabled = enabled;
        if let Err(error) = settings.save() {
            eprintln!("widget: could not save the settings: {error}");
        }
    }

    publish(&app)
}

/// Starts watching a Claude session.
///
/// The command is marked `async` so that the directory scan and the read of
/// the transcript happen off the main thread.
#[tauri::command(async)]
fn watch_session(app: AppHandle, session_id: String) -> Result<WidgetState, String> {
    {
        let state = app.state::<AppState>();
        start_watch(&state, &session_id)?;
    }

    Ok(publish(&app))
}

/// Stops watching a session and acknowledges the alarm.
#[tauri::command]
fn unwatch_session(app: AppHandle) -> WidgetState {
    {
        let state = app.state::<AppState>();
        let mut watch = state.watch.lock().unwrap();
        watch.session_id = None;
        watch.path = None;
        watch.tailer = None;
        watch.title = None;
        watch.state = WatchState::NotWatched;
    }

    {
        let state = app.state::<AppState>();
        state.alarm.lock().unwrap().acknowledge();
    }

    {
        let state = app.state::<AppState>();
        let mut settings = state.settings.lock().unwrap();
        settings.watched_session_id = None;
        if let Err(error) = settings.save() {
            eprintln!("widget: could not save the settings: {error}");
        }
    }

    publish(&app)
}

/// Acknowledges the alarm.
#[tauri::command]
fn ack_alarm(app: AppHandle) -> WidgetState {
    {
        let state = app.state::<AppState>();
        state.alarm.lock().unwrap().acknowledge();
    }

    publish(&app)
}

/// The id of the most recent Claude session.
///
/// The command is marked `async` so that the directory scan happens off the
/// main thread.
#[tauri::command(async)]
fn latest_session_id(_app: AppHandle) -> Option<String> {
    session::latest_session_id(&session::projects_root())
}

/// Fetches the quota once, right now.
///
/// The monitoring flag is left alone: a manual refresh while the widget is
/// paused does not turn the polling on.
#[tauri::command]
async fn refresh_now(app: AppHandle) -> Result<(), String> {
    let state = app.state::<AppState>();

    let key = state
        .key
        .lock()
        .unwrap()
        .clone()
        .ok_or_else(|| "no MiniMax API key is configured".to_string())?;

    let quota = match quota::fetch(&key).await {
        Ok(quota) => quota,
        Err(error) => {
            // A failed refresh means the value on screen is no longer live,
            // exactly as a failed poll does.
            {
                let mut monitor = state.monitor.lock().unwrap();
                monitor.last_error = Some(error.clone());
                monitor.last_ok = None;
            }
            return Err(error);
        }
    };

    let now = Instant::now();
    {
        *state.quota.lock().unwrap() = Some(quota);
    }
    {
        let mut monitor = state.monitor.lock().unwrap();
        monitor.last_ok = Some(now);
        monitor.last_error = None;
        monitor.controller.record_success();
    }

    emit_view(&app, &state.build_view(now));
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.show();
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_window_state::Builder::default().build())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            None,
        ))
        .manage(AppState::new(Settings::load(), key::resolve_default()))
        .setup(|app| {
            // The chime file is written once, at startup: the alarm plays
            // it when a turn finishes.
            if let Err(error) = alarm::write_chime(&alarm::chime_path()) {
                eprintln!("widget: could not write the chime file: {error}");
            }

            // Branding the toast as the widget rather than as the shell.
            if let Err(error) = alarm::ensure_app_id() {
                eprintln!("widget: could not brand the toast: {error}");
            }

            // A watch restored from the settings goes through the same path
            // as a manual one, so its tailer arms at the end of the
            // transcript too.
            {
                let state = app.state::<AppState>();
                let watched = state.settings.lock().unwrap().watched_session_id.clone();
                if let Some(id) = watched
                    && let Err(error) = start_watch(&state, &id)
                {
                    eprintln!("widget: could not restore the watched session: {error}");
                }
            }

            let handle = app.handle().clone();
            spawn_poll_loop(handle.clone());
            spawn_watch_loop(handle.clone());
            spawn_alarm_loop(handle);

            let view = app.state::<AppState>().build_view(Instant::now());
            emit_view(app.handle(), &view);

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_state,
            save_key,
            set_monitoring,
            watch_session,
            unwatch_session,
            ack_alarm,
            latest_session_id,
            refresh_now
        ])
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
