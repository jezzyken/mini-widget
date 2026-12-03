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
pub mod diagnostics;
pub mod key;
pub mod quota;
pub mod session;
pub mod settings;
pub mod state;

#[cfg(test)]
pub mod test_support;

use std::sync::Mutex;
use std::time::{Duration, Instant};

use tauri::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use tauri::{
    AppHandle, Emitter, Manager, PhysicalPosition, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder, WindowEvent, Wry,
};
use tauri_plugin_autostart::ManagerExt as AutostartExt;
use tauri_plugin_opener::OpenerExt;

use crate::settings::Settings;
use crate::state::{AppState, WatchState, WidgetState, MISSING_POLLS_BEFORE_ENDED};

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

/// The label of the widget's window.
const WINDOW_LABEL: &str = "main";

/// The title the widget's window carries while nothing is wrong.
const WINDOW_TITLE: &str = "MiniMax Usage";

/// The width of the widget's window, in logical pixels.
const WINDOW_WIDTH: f64 = 300.0;

/// The height of the widget's window, in logical pixels.
const WINDOW_HEIGHT: f64 = 224.0;

/// Whether the widget's window has decorations: it is frameless.
const WINDOW_DECORATIONS: bool = false;

/// The gap between the widget and the edge of the work area, in logical
/// pixels.
const WINDOW_INSET: f64 = 24.0;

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
        diagnostics::log(&format!("could not emit the widget state: {error}"));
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
    set_window_title(app, &view);
    view
}

/// Keeps the window's title in step with the card.
///
/// The title is what the operating system shows as the tooltip, so the error
/// is visible even when the card is hidden behind other windows.
fn set_window_title(app: &AppHandle, view: &WidgetState) {
    let Some(window) = app.get_webview_window(WINDOW_LABEL) else {
        return;
    };

    let title = match &view.error {
        Some(error) => format!("{WINDOW_TITLE}: {error}"),
        None => WINDOW_TITLE.to_string(),
    };

    if let Err(error) = window.set_title(&title) {
        diagnostics::log(&format!("could not set the window title: {error}"));
    }
}

/// The tray items, taken out of their lock.
///
/// The items are cloned so that they can be read and changed without
/// holding the lock: changing a label waits for the main thread, and
/// holding the lock across that wait could deadlock against a command that
/// runs on the main thread.
fn tray_items(app: &AppHandle) -> Option<TrayUi> {
    let tray = app.try_state::<Mutex<TrayUi>>()?;
    let guard = tray.lock().ok()?;
    Some(guard.clone())
}

/// The check state of the tray's monitoring item.
///
/// The item is read under the lock rather than through a clone of the whole
/// tray: only one field is needed, and cloning every item to read it is
/// wasteful.
fn monitoring_checked(app: &AppHandle) -> Option<bool> {
    let tray = app.try_state::<Mutex<TrayUi>>()?;
    let guard = tray.lock().ok()?;
    guard.monitoring.is_checked().ok()
}

/// The check state of the tray's autostart item.
fn autostart_checked(app: &AppHandle) -> Option<bool> {
    let tray = app.try_state::<Mutex<TrayUi>>()?;
    let guard = tray.lock().ok()?;
    guard.autostart.is_checked().ok()
}

/// The label of the item that shows the watched session.
fn watched_label(view: &WidgetState) -> String {
    match (&view.watch.short_id, &view.watch.title) {
        (Some(short_id), Some(title)) => format!("Watched session: {short_id} — \"{title}\""),
        (Some(short_id), None) => format!("Watched session: {short_id} — no title yet"),
        _ => "Watched session: none".to_string(),
    }
}

/// Refreshes the tray menu so that it matches the widget's state.
fn refresh_tray(app: &AppHandle, view: &WidgetState) {
    let Some(ui) = tray_items(app) else {
        return;
    };

    let visible = app
        .get_webview_window(WINDOW_LABEL)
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
        Err(error) => diagnostics::log(&format!("could not read the autostart state: {error}")),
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
    } else {
        // A tray without an icon is invisible, and the user would have no
        // way of reaching the widget at all.
        diagnostics::log("the tray has no icon: the app's default window icon is missing");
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
    if let Some(window) = app.get_webview_window(WINDOW_LABEL) {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }

    acknowledge_alarm(app);
}

/// Acknowledges the alarm when the widget takes the focus.
///
/// The alarm is shown on the card, so looking at the widget is an
/// acknowledgement of it.
fn acknowledge_on_focus(window: &WebviewWindow) {
    let app = window.app_handle().clone();

    window.on_window_event(move |event| {
        if let WindowEvent::Focused(true) = event {
            acknowledge_alarm(&app);
            publish(&app);
        }
    });
}

/// Shows or hides the widget.
fn toggle_window(app: &AppHandle) {
    let Some(window) = app.get_webview_window(WINDOW_LABEL) else {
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
            diagnostics::log(&format!("could not save the settings: {error}"));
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
                    diagnostics::log(&format!("the manual refresh failed: {error}"));
                }
            });
        }
        TRAY_MONITORING => {
            // The menu item carries the state the user just chose.
            let enabled = monitoring_checked(app).unwrap_or(false);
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
                diagnostics::log(&format!("could not open the MiniMax console: {error}"));
            }
        }
        TRAY_AUTOSTART => {
            let wanted = autostart_checked(app).unwrap_or(false);
            let result = if wanted {
                app.autolaunch().enable()
            } else {
                app.autolaunch().disable()
            };
            if let Err(error) = result {
                diagnostics::log(&format!("could not change the autostart state: {error}"));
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
        watch.tailer = Some(session::Tailer::new(path));
        watch.title = title;
        watch.state = WatchState::Watching;
        // The watch is armed: a completion of this session rings the alarm.
        watch.armed = true;
        watch.missing_polls = 0;
    }

    {
        let mut settings = state.settings.lock().unwrap();
        settings.watched_session_id = Some(id.to_string());
        if let Err(error) = settings.save() {
            diagnostics::log(&format!("could not save the settings: {error}"));
        }
    }

    Ok(())
}

/// Why a quota fetch did not produce a quota.
enum FetchError {
    /// No API key is configured, so there was nothing to fetch with.
    NoKey,
    /// The request itself failed.
    Request(String),
}

/// Fetches the quota once and stores it.
///
/// The monitor's timestamp and error are updated either way. A failed fetch
/// leaves the last success where it was, so the countdown keeps running and
/// the indicator goes stale because of the error rather than because the
/// clock was cleared.
async fn fetch_and_store(state: &AppState) -> Result<(), FetchError> {
    let Some(key) = state.resolve_key() else {
        return Err(FetchError::NoKey);
    };

    let now = Instant::now();

    match quota::fetch(&key).await {
        Ok(quota) => {
            *state.quota.lock().unwrap() = Some(quota);
            {
                let mut monitor = state.monitor.lock().unwrap();
                monitor.last_ok = Some(now);
                monitor.last_error = None;
                monitor.controller.record_success();
            }
            Ok(())
        }
        Err(error) => {
            state.monitor.lock().unwrap().last_error = Some(error.clone());
            Err(FetchError::Request(error))
        }
    }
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

            match fetch_and_store(&state).await {
                Ok(()) => {
                    backoff_until = None;
                    publish(&app);
                }
                Err(FetchError::NoKey) => {
                    // No key: tell the frontend, but do not count a failure.
                    publish(&app);
                }
                Err(FetchError::Request(error)) => {
                    let delay = {
                        let mut monitor = state.monitor.lock().unwrap();
                        monitor.controller.record_failure()
                    };
                    diagnostics::log(&format!("the poll failed: {error}"));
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
                    if result.rotated {
                        // The transcript was rotated: it is a different
                        // transcript, so the session it belonged to is over.
                        if watch.state != WatchState::Ended {
                            watch.state = WatchState::Ended;
                            watch.armed = false;
                            changed = true;
                        }
                    } else if result.unreadable {
                        // The transcript could not be read right now. A file
                        // that cannot be opened is not a file that is gone,
                        // so nothing changes and the alarm stays armed.
                    } else if result.missing {
                        // The transcript is gone. The watch survives a few
                        // misses before it gives up, so that a momentary
                        // hiccup does not disarm the alarm for good.
                        watch.missing_polls += 1;
                        if watch.missing_polls >= MISSING_POLLS_BEFORE_ENDED
                            && watch.state != WatchState::Ended
                        {
                            watch.state = WatchState::Ended;
                            watch.armed = false;
                            changed = true;
                        }
                    } else {
                        watch.missing_polls = 0;
                        if !result.reset {
                            // `reset` marks the lines of a poll as history:
                            // they are ignored for this poll only, and the
                            // next poll is processed normally.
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
                if let Err(error) = alarm::play_chime(&alarm::chime_path()) {
                    diagnostics::log(&format!("the chime could not be played: {error}"));
                }
                // A toast that cannot be shown is the difference between
                // "the user was told" and silence, so it is logged.
                if let Err(error) = alarm::show_toast("Claude session finished", &excerpt) {
                    diagnostics::log(&format!("could not show the toast: {error}"));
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
                if let Err(error) = alarm::play_chime(&alarm::chime_path()) {
                    diagnostics::log(&format!("the chime could not be played: {error}"));
                }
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
        // The key is resolved again, so that the environment variable still
        // wins over the key that was just saved — and the card says which
        // one is in use.
        let state = app.state::<AppState>();
        state.resolve_key();
    }

    Ok(publish(&app))
}

/// Turns the polling on or off.
#[tauri::command]
fn set_monitoring(app: AppHandle, enabled: bool) -> Result<WidgetState, String> {
    apply_monitoring(&app, enabled);

    Ok(publish(&app))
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
fn unwatch_session(app: AppHandle) -> Result<WidgetState, String> {
    {
        let state = app.state::<AppState>();
        let mut watch = state.watch.lock().unwrap();
        watch.session_id = None;
        watch.tailer = None;
        watch.title = None;
        watch.state = WatchState::NotWatched;
        // The watch is not armed any more, so a completion that is still on
        // its way does not ring the alarm.
        watch.armed = false;
        watch.missing_polls = 0;
    }

    acknowledge_alarm(&app);

    {
        let state = app.state::<AppState>();
        let mut settings = state.settings.lock().unwrap();
        settings.watched_session_id = None;
        if let Err(error) = settings.save() {
            diagnostics::log(&format!("could not save the settings: {error}"));
        }
    }

    Ok(publish(&app))
}

/// Acknowledges the alarm.
#[tauri::command]
fn ack_alarm(app: AppHandle) -> Result<WidgetState, String> {
    acknowledge_alarm(&app);

    Ok(publish(&app))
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
async fn refresh_now(app: AppHandle) -> Result<WidgetState, String> {
    refresh_quota(app).await
}

/// Fetches the quota once and publishes the result.
///
/// A failed refresh is published as well: the card has to show that the
/// value on screen is no longer live, instead of keeping the old one until
/// the next poll. The view is published before the error is returned, so the
/// card is never a step behind the error it shows.
async fn refresh_quota(app: AppHandle) -> Result<WidgetState, String> {
    let state = app.state::<AppState>();

    let outcome = fetch_and_store(&state).await;
    let view = publish(&app);

    match outcome {
        Ok(()) => Ok(view),
        Err(FetchError::NoKey) => Err("no MiniMax API key is configured".to_string()),
        Err(FetchError::Request(error)) => Err(error),
    }
}

/// Creates the widget's window and places it on the screen.
///
/// The window is created here rather than by the configuration, because
/// transparency can only be chosen when a window is created: the
/// configuration's window did not come out transparent.
fn create_window(app: &tauri::App) -> tauri::Result<WebviewWindow> {
    let window = WebviewWindowBuilder::new(
        app,
        WINDOW_LABEL,
        WebviewUrl::App("index.html".into()),
    )
    .title(WINDOW_TITLE)
    .inner_size(WINDOW_WIDTH, WINDOW_HEIGHT)
    .decorations(WINDOW_DECORATIONS)
    .transparent(true)
    .always_on_top(true)
    .skip_taskbar(true)
    .resizable(false)
    .shadow(false)
    .visible(true)
    .build()?;

    // The widget is only placed while the user has not dragged it yet: the
    // window-state plugin restores the position it saved on later launches.
    if !has_saved_window_state(app) {
        place_window_top_right(&window);
    }

    Ok(window)
}

/// Whether the widget has a saved window position.
fn has_saved_window_state(app: &tauri::App) -> bool {
    let Ok(config_dir) = app.path().app_config_dir() else {
        return false;
    };

    config_dir
        .join(tauri_plugin_window_state::DEFAULT_FILENAME)
        .exists()
}

/// Places the widget at the top right of the primary work area.
///
/// The position is physical, so that it is right on a scaled display: the
/// window's own size and the monitor's scale factor are both in physical
/// pixels.
fn place_window_top_right(window: &WebviewWindow) {
    let Ok(Some(monitor)) = window.primary_monitor() else {
        diagnostics::log("no primary monitor: the widget was not placed");
        return;
    };

    let Ok(size) = window.inner_size() else {
        diagnostics::log("the widget's size is unknown: it was not placed");
        return;
    };

    let work_area = monitor.work_area();
    let inset = (WINDOW_INSET * monitor.scale_factor()).round() as i32;

    let x = work_area.position.x + work_area.size.width as i32 - size.width as i32 - inset;
    let y = work_area.position.y + inset;

    if let Err(error) = window.set_position(PhysicalPosition::new(x, y)) {
        diagnostics::log(&format!("could not place the widget: {error}"));
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // The settings are read once here: the key is resolved from them, and
    // the app state keeps them.
    let settings = Settings::load();
    let resolution = key::resolve_all(
        key::env_key().as_deref(),
        settings.api_key.as_deref(),
        &key::claude_settings_path(),
    );

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            // The widget is shown and the alarm it may be ringing is
            // acknowledged: the user is looking at it.
            show_widget(app);
            publish(app);
        }))
        .plugin(tauri_plugin_window_state::Builder::default().build())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            None,
        ))
        .manage(AppState::new(settings, resolution))
        .setup(|app| {
            // The widget's window is created here, so that it can be
            // transparent, frameless and without a taskbar button.
            let window = create_window(&*app)?;
            acknowledge_on_focus(&window);

            // The chime file is written once, at startup: the alarm plays
            // it when a turn finishes.
            if let Err(error) = alarm::write_chime(&alarm::chime_path()) {
                diagnostics::log(&format!("could not write the chime file: {error}"));
            }

            // Branding the toast as the widget rather than as the shell.
            if let Err(error) = alarm::ensure_app_id() {
                diagnostics::log(&format!("could not brand the toast: {error}"));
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
                    diagnostics::log(&format!("could not restore the watched session: {error}"));
                }
            }

            // The tray icon lives in its own managed state, so that the
            // widget's state stays as it was.
            let tray = build_tray(app)?;
            app.manage(Mutex::new(tray));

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
    use super::{
        watched_label, WINDOW_DECORATIONS, WINDOW_HEIGHT, WINDOW_LABEL, WINDOW_WIDTH,
    };
    use crate::state::{Indicator, WatchState, WatchView, WidgetState};

    /// A widget state that watches the given session.
    fn view_with_watch(short_id: Option<&str>, title: Option<&str>) -> WidgetState {
        WidgetState {
            indicator: Indicator::Live,
            interval: None,
            weekly: None,
            watch: WatchView {
                state: WatchState::Watching,
                short_id: short_id.map(str::to_string),
                title: title.map(str::to_string),
                turns: 0,
            },
            alarm: None,
            has_key: true,
            monitoring: true,
            error: None,
            key_source: None,
        }
    }

    /// The tray names the watched session and its title.
    #[test]
    fn the_watched_session_label_names_the_session_and_its_title() {
        let view = view_with_watch(Some("e7bf25f2"), Some("Fix the build"));

        assert_eq!(
            watched_label(&view),
            "Watched session: e7bf25f2 — \"Fix the build\""
        );
    }

    /// A watched session whose title is not known yet says so, rather than
    /// showing a bare session id.
    #[test]
    fn a_watched_session_without_a_title_says_so() {
        let view = view_with_watch(Some("e7bf25f2"), None);

        assert_eq!(
            watched_label(&view),
            "Watched session: e7bf25f2 — no title yet"
        );
    }

    /// Nothing is watched.
    #[test]
    fn no_watched_session_is_reported_as_none() {
        let view = view_with_watch(None, None);

        assert_eq!(watched_label(&view), "Watched session: none");
    }

    /// Guards the configuration the later tasks build on: the widget's bundle
    /// identifier and its window geometry must not drift silently.
    ///
    /// The config is read straight from `tauri.conf.json` rather than through
    /// `tauri::generate_context!()` because the macro requires `dist/` to exist
    /// at compile time and `dist/` is gitignored, so `cargo test` would fail on
    /// a clean checkout.
    ///
    /// The window itself is created in Rust — transparency can only be
    /// chosen when a window is created — so the geometry is pinned where the
    /// builder reads it from.
    #[test]
    fn scaffold_builds() {
        let config_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tauri.conf.json");
        let raw = std::fs::read_to_string(&config_path)
            .unwrap_or_else(|e| panic!("failed to read {}: {e}", config_path.display()));

        let conf: serde_json::Value =
            serde_json::from_str(&raw).expect("tauri.conf.json is not valid JSON");

        assert_eq!(conf["identifier"], "com.minimaxusage.widget");

        let windows = conf["app"]["windows"]
            .as_array()
            .expect("the window list should be an array");
        assert!(
            windows.is_empty(),
            "the widget's window is created in Rust, not by the configuration"
        );

        assert_eq!(WINDOW_WIDTH, 300.0);
        assert_eq!(WINDOW_HEIGHT, 224.0);
        assert!(!WINDOW_DECORATIONS, "the widget is frameless");
        assert_eq!(WINDOW_LABEL, "main");
    }
}
