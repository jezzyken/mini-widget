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

use std::sync::Mutex;
use std::time::{Duration, Instant};

use tauri::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, Wry};
use tauri_plugin_autostart::ManagerExt as AutostartExt;
use tauri_plugin_opener::OpenerExt;

use crate::settings::Settings;
use crate::state::{AppState, WatchState, WidgetState};

/// The id of the item that shows and hides the widget.
const TRAY_TOGGLE: &str = "toggle";
/// The id of the item that fetches the quota once.
const TRAY_REFRESH: &str = "refresh";
/// The id of the item that turns the polling on and off.
const TRAY_MONITORING: &str = "monitoring";
/// The id of the item that shows the watched session.
const TRAY_WATCHED: &str = "watched";
/// The id of the item that acknowledges the alarm.
const TRAY_STOP_ALARM: &str = "stop-alarm";
/// The id of the item that opens the MiniMax console.
const TRAY_CONSOLE: &str = "console";
/// The id of the item that starts the widget with Windows.
const TRAY_AUTOSTART: &str = "autostart";
/// The id of the item that quits the widget.
const TRAY_QUIT: &str = "quit";

/// The MiniMax console page the tray opens.
const CONSOLE_URL: &str = "https://platform.minimax.io/console/usage";

/// The live handles of the tray menu.
///
/// Only the items whose label or whose check state changes are kept: the
/// others live in the menu itself.
#[derive(Clone)]
struct TrayUi {
    toggle: MenuItem<Wry>,
    monitoring: CheckMenuItem<Wry>,
    watched: MenuItem<Wry>,
    stop_alarm: MenuItem<Wry>,
    autostart: CheckMenuItem<Wry>,
}

/// Emits the widget state to the frontend.
fn emit_view(app: &AppHandle, view: &WidgetState) {
    if let Err(error) = app.emit("widget-state", view) {
        eprintln!("widget: could not emit the widget state: {error}");
    }
}

/// Builds the current view and pushes it to the frontend.
///
/// Every command ends with this, so that the frontend always learns about a
/// change without having to ask for it. The tray menu is refreshed with it,
/// so that the menu and the card never disagree.
fn publish(app: &AppHandle) -> WidgetState {
    let view = app.state::<AppState>().build_view(Instant::now());
    emit_view(app, &view);
    refresh_tray(app, &view);
    view
}

/// The tray items, taken out of their lock.
///
/// The items are cloned so that they can be read and changed without
/// holding the lock: changing a label waits for the main thread, and
/// holding the lock across that wait could deadlock against a command that
/// runs on the main thread.
fn tray_items(app: &AppHandle) -> Option<TrayUi> {
    let tray = app.try_state::<Mutex<Option<TrayUi>>>()?;
    let guard = tray.lock().ok()?;
    guard.clone()
}

/// The label of the item that shows the watched session.
fn watched_label(view: &WidgetState) -> String {
    match (&view.watch.short_id, &view.watch.title) {
        (Some(short_id), Some(title)) => format!("Watched session: {short_id} — \"{title}\""),
        (Some(short_id), None) => format!("Watched session: {short_id}"),
        _ => "Watched session: none".to_string(),
    }
}

/// Refreshes the tray menu so that it matches the widget's state.
fn refresh_tray(app: &AppHandle, view: &WidgetState) {
    let Some(ui) = tray_items(app) else {
        return;
    };

    let visible = app
        .get_webview_window("main")
        .and_then(|window| window.is_visible().ok())
        .unwrap_or(false);

    let _ = ui.toggle.set_text(if visible { "Hide widget" } else { "Show widget" });
    let _ = ui.monitoring.set_checked(view.monitoring);
    let _ = ui.watched.set_text(watched_label(view));
    let _ = ui.watched.set_enabled(view.watch.short_id.is_some());
    let _ = ui.stop_alarm.set_enabled(view.alarm.is_some());

    // The autostart state lives in the registry, so it is read from the
    // plugin rather than from the widget's state.
    match app.autolaunch().is_enabled() {
        Ok(enabled) => {
            let _ = ui.autostart.set_checked(enabled);
        }
        Err(error) => eprintln!("widget: could not read the autostart state: {error}"),
    }
}

/// Builds the tray icon and its menu.
///
/// The items are returned so that they can be managed and refreshed later.
fn build_tray(app: &mut tauri::App) -> tauri::Result<TrayUi> {
    let monitoring_on = {
        let state = app.state::<AppState>();
        let monitor = state.monitor.lock().unwrap();
        monitor.controller.is_enabled()
    };
    let autostart_on = app.autolaunch().is_enabled().unwrap_or(false);

    let toggle = MenuItem::with_id(&*app, TRAY_TOGGLE, "Show widget", true, None::<&str>)?;
    let refresh = MenuItem::with_id(&*app, TRAY_REFRESH, "Refresh now", true, None::<&str>)?;
    let monitoring = CheckMenuItem::with_id(
        &*app,
        TRAY_MONITORING,
        "Monitoring",
        true,
        monitoring_on,
        None::<&str>,
    )?;
    let watched = MenuItem::with_id(&*app, TRAY_WATCHED, "Watched session: none", false, None::<&str>)?;
    let stop_alarm = MenuItem::with_id(&*app, TRAY_STOP_ALARM, "Stop alarm", false, None::<&str>)?;
    let console = MenuItem::with_id(&*app, TRAY_CONSOLE, "Open MiniMax console", true, None::<&str>)?;
    let autostart = CheckMenuItem::with_id(
        &*app,
        TRAY_AUTOSTART,
        "Start with Windows",
        true,
        autostart_on,
        None::<&str>,
    )?;
    let quit = MenuItem::with_id(&*app, TRAY_QUIT, "Quit", true, None::<&str>)?;

    let menu = Menu::with_items(
        &*app,
        &[
            &toggle,
            &refresh,
            &monitoring,
            &watched,
            &stop_alarm,
            &console,
            &autostart,
            &quit,
        ],
    )?;

    let mut builder = TrayIconBuilder::with_id("main")
        .menu(&menu)
        .tooltip("MiniMax usage")
        .show_menu_on_left_click(false)
        .on_menu_event(handle_menu_event)
        .on_tray_icon_event(handle_tray_icon_event);

    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }

    // The icon is kept alive by the app's resource table, so the handle
    // that is built here does not have to be stored.
    builder.build(&*app)?;

    Ok(TrayUi {
        toggle,
        monitoring,
        watched,
        stop_alarm,
        autostart,
    })
}

/// Acknowledges a ringing alarm.
fn acknowledge_alarm(app: &AppHandle) {
    let state = app.state::<AppState>();
    state.alarm.lock().unwrap().acknowledge();
}

/// Shows the widget and acknowledges a ringing alarm.
///
/// The card is where the alarm is shown, so showing it is an
/// acknowledgement of the alarm.
fn show_widget(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }

    acknowledge_alarm(app);
}

/// Shows or hides the widget.
fn toggle_window(app: &AppHandle) {
    let Some(window) = app.get_webview_window("main") else {
        return;
    };

    if window.is_visible().unwrap_or(false) {
        let _ = window.hide();
    } else {
        show_widget(app);
    }

    publish(app);
}

/// Turns the polling on or off and remembers the choice.
fn apply_monitoring(app: &AppHandle, enabled: bool) {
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
}

/// Handles a click on a tray menu item.
fn handle_menu_event(app: &AppHandle, event: MenuEvent) {
    match event.id().as_ref() {
        TRAY_TOGGLE => toggle_window(app),
        TRAY_REFRESH => {
            let app = app.clone();
            tauri::async_runtime::spawn(async move {
                if let Err(error) = refresh_quota(app).await {
                    eprintln!("widget: the manual refresh failed: {error}");
                }
            });
        }
        TRAY_MONITORING => {
            // The menu item carries the state the user just chose.
            let enabled = tray_items(app)
                .and_then(|ui| ui.monitoring.is_checked().ok())
                .unwrap_or(false);
            apply_monitoring(app, enabled);
            publish(app);
        }
        TRAY_WATCHED => {
            show_widget(app);
            publish(app);
        }
        TRAY_STOP_ALARM => {
            acknowledge_alarm(app);
            publish(app);
        }
        TRAY_CONSOLE => {
            if let Err(error) = app.opener().open_url(CONSOLE_URL, None::<&str>) {
                eprintln!("widget: could not open the MiniMax console: {error}");
            }
        }
        TRAY_AUTOSTART => {
            let wanted = tray_items(app)
                .and_then(|ui| ui.autostart.is_checked().ok())
                .unwrap_or(false);
            let result = if wanted {
                app.autolaunch().enable()
            } else {
                app.autolaunch().disable()
            };
            if let Err(error) = result {
                eprintln!("widget: could not change the autostart state: {error}");
            }
            // The check state is put back where the plugin says it belongs.
            publish(app);
        }
        TRAY_QUIT => app.exit(0),
        _ => {}
    }
}

/// Shows or hides the widget when the tray icon is clicked.
fn handle_tray_icon_event(tray: &TrayIcon<Wry>, event: TrayIconEvent) {
    if let TrayIconEvent::Click {
        button,
        button_state,
        ..
    } = event
        && button == MouseButton::Left
        && button_state == MouseButtonState::Up
    {
        toggle_window(tray.app_handle());
    }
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
                publish(&app);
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
                    publish(&app);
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
                    publish(&app);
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
            // The session the completions belong to. It is read while the
            // watch lock is held, so the alarm can be told which session it
            // is firing for.
            let watched_session: Option<String> = {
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

                // The session the completions were collected for.
                watch.session_id.clone()
            };

            // The watch lock is released here: the alarm is fired without it.
            let mut new_episode: Option<String> = None;

            for (title, excerpt) in completions {
                // The watch is checked again under the alarm lock: a session
                // that the user un-watched while the completions were
                // collected is not fired for.
                let fired = state.fire_alarm(
                    watched_session.as_deref(),
                    title,
                    excerpt.clone(),
                    now,
                );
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
                publish(&app);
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
    apply_monitoring(&app, enabled);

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

    acknowledge_alarm(&app);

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
    acknowledge_alarm(&app);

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
    refresh_quota(app).await
}

/// Fetches the quota once and publishes the result.
///
/// A failed refresh is published as well: the card has to show that the
/// value on screen is no longer live, instead of keeping the old one until
/// the next poll.
async fn refresh_quota(app: AppHandle) -> Result<(), String> {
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
            publish(&app);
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

    publish(&app);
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

            // The tray icon lives in its own managed state, so that the
            // widget's state stays as it was.
            let tray = build_tray(app)?;
            app.manage(Mutex::new(Some(tray)));

            let handle = app.handle().clone();
            spawn_poll_loop(handle.clone());
            spawn_watch_loop(handle.clone());
            spawn_alarm_loop(handle);

            publish(app.handle());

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
