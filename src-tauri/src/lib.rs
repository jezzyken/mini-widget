//! MiniMax Usage Widget — application entry point.
//!
//! The app is a small floating widget that shows the remaining MiniMax token
//! plan and follows a Claude session. This module wires the pieces together:
//! the plugins, the eight commands the frontend calls, the window and the
//! three background loops (polling, transcript watching and the alarm) that
//! keep the widget state fresh. The tray icon lives in [`tray`].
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
pub mod tray;

#[cfg(test)]
pub mod test_support;

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use tauri::{
    AppHandle, Emitter, Manager, PhysicalPosition, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder, WindowEvent,
};

use crate::settings::Settings;
use crate::state::{AppState, WatchRuntime, WatchState, WidgetState, MISSING_POLLS_BEFORE_ENDED};

// The window styles that decide whether a window shows up in the taskbar.
// The `windows` crate gets these features from Tauri itself, so the
// manifest does not have to ask for them.
use windows::Win32::UI::WindowsAndMessaging::{
    GetWindowLongPtrW, SetWindowLongPtrW, SetWindowPos, GWL_EXSTYLE, SWP_FRAMECHANGED,
    SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOZORDER, SWP_NOSIZE,
};

/// The extended style of a window that never shows up in the taskbar.
const WS_EX_TOOLWINDOW: isize = 0x0000_0080;

/// The extended style of a window that does show up in the taskbar.
const WS_EX_APPWINDOW: isize = 0x0004_0000;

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

/// The time at which the widget was last popped up for an alarm, in
/// milliseconds since the Unix epoch, or zero when it was not.
///
/// Showing the widget focuses it, and focusing the widget acknowledges the
/// alarm — which would clear the very alarm the widget was popped up for.
/// The time makes the focus that comes with the pop-up the one exception.
static ALARM_POPUP_AT: AtomicU64 = AtomicU64::new(0);

/// How long a pop-up is remembered, in milliseconds.
///
/// The focus that comes with a pop-up arrives within a moment of it. The
/// window is kept so that a focus that arrives late is still recognised as
/// the pop-up's, but a focus the user brings much later is their own, and
/// acknowledges the alarm as any other focus does.
const ALARM_POPUP_WINDOW_MS: u64 = 10_000;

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
pub(crate) fn publish(app: &AppHandle) -> WidgetState {
    let view = app.state::<AppState>().build_view(Instant::now());
    emit_view(app, &view);
    tray::refresh(app, &view);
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

/// Acknowledges a ringing alarm.
pub(crate) fn acknowledge_alarm(app: &AppHandle) {
    let state = app.state::<AppState>();
    state.alarm.lock().unwrap().acknowledge();
}

/// Shows the widget and acknowledges a ringing alarm.
///
/// The card is where the alarm is shown, so showing it is an
/// acknowledgement of the alarm.
pub(crate) fn show_widget(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(WINDOW_LABEL) {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
        // Showing the window changes its window flags, and that puts the
        // taskbar style back.
        hide_from_taskbar(&window);
    }

    acknowledge_alarm(app);
}

/// Hides the widget, leaving the app running in the tray.
///
/// Nothing else changes: the monitoring, the watch and the alarm are left
/// exactly as they were.
fn hide_window(app: &AppHandle) {
    let Some(window) = app.get_webview_window(WINDOW_LABEL) else {
        return;
    };

    if let Err(error) = window.hide() {
        diagnostics::log(&format!("could not hide the widget: {error}"));
    }
}

/// Shows a hidden widget for an alarm that has just started ringing.
///
/// The alarm is shown on the card, so a card that is hidden is of no use to
/// the user: it is popped up instead. The alarm is not acknowledged — it is
/// still ringing, and the user stops it.
fn reveal_widget(app: &AppHandle) {
    let Some(window) = app.get_webview_window(WINDOW_LABEL) else {
        return;
    };

    if window.is_visible().unwrap_or(false) {
        return;
    }

    // The focus that comes with the pop-up must not acknowledge the alarm.
    ALARM_POPUP_AT.store(unix_millis(), Ordering::SeqCst);

    // The pop-up is done on the main thread, because the order of the two
    // steps matters there: showing a window rewrites its window styles,
    // which puts the taskbar style back, and the tool window style has to
    // be put back after that. From another thread the showing is only
    // queued, and the two steps could land the wrong way round.
    let shown = window.clone();
    let _ = window.run_on_main_thread(move || {
        let _ = shown.show();
        let _ = shown.unminimize();
        let _ = shown.set_focus();
        hide_from_taskbar(&shown);
    });
}

/// Whether the focus that has just arrived is the one that came with the
/// pop-up of a hidden widget.
///
/// A pop-up that is remembered is consumed by the focus it brought, so that
/// a later focus of the user's own is not mistaken for it.
fn is_alarm_popup() -> bool {
    let at = ALARM_POPUP_AT.load(Ordering::SeqCst);

    if !is_alarm_popup_at(unix_millis(), at) {
        return false;
    }

    ALARM_POPUP_AT.store(0, Ordering::SeqCst);
    true
}

/// Whether a focus that arrives at `now` is the one that came with a pop-up
/// that happened at `at`.
///
/// A pop-up that never happened is not a pop-up, and one that happened long
/// ago is not the focus that is arriving now.
fn is_alarm_popup_at(now: u64, at: u64) -> bool {
    at != 0 && now.saturating_sub(at) < ALARM_POPUP_WINDOW_MS
}

/// The current time in milliseconds since the Unix epoch.
fn unix_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis() as u64)
        .unwrap_or(0)
}

/// Watches the widget's window events.
///
/// The alarm is acknowledged when the widget takes the focus: the alarm is
/// shown on the card, so looking at the widget is an acknowledgement of it.
/// The one exception is the focus that comes with the pop-up of a hidden
/// widget, which is the alarm's own doing.
///
/// A request to close the widget hides it instead: the app lives in the
/// tray, and the tray is what quits it.
fn watch_window_events(window: &WebviewWindow) {
    let app = window.app_handle().clone();

    window.on_window_event(move |event| match event {
        WindowEvent::Focused(true) => {
            if is_alarm_popup() {
                // The focus came with the pop-up of the alarm itself.
                return;
            }

            acknowledge_alarm(&app);
            publish(&app);
        }
        WindowEvent::CloseRequested { api, .. } => {
            api.prevent_close();
            hide_window(&app);
            publish(&app);
        }
        _ => {}
    });
}

/// Points the watch at a transcript and arms it.
///
/// The gate belongs to the watch, and a watch starts empty. The tailer arms
/// at the end of the transcript, so the turns that finished before the watch
/// started are never replayed: an answer that is still waiting for its
/// background agent goes with the rest of that history, and an answer held
/// for another session is never released by this one's turn end.
///
/// The consequence is that re-watching a session discards an answer that was
/// still held: the turn end that would have released it has already been
/// read, and the tailer re-arms past it. The alarm does not ring for that
/// turn.
fn arm_watch(watch: &mut WatchRuntime, id: &str, path: PathBuf, title: Option<String>) {
    watch.gate = alarm::AlarmGate::default();
    watch.session_id = Some(id.to_string());
    watch.tailer = Some(session::Tailer::new(path));
    watch.title = title;
    watch.state = WatchState::Watching;
    // The watch is armed: a completion of this session rings the alarm.
    watch.armed = true;
    watch.missing_polls = 0;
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
        arm_watch(&mut watch, id, path, title);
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
            // while the watch lock is. Each one carries the number of turns
            // that finished since the last release, so that a turn the gate
            // deferred is still counted.
            let mut completions: Vec<(Option<String>, String, u32)> = Vec::new();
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
                                    // The answer is held, not rung: a turn that
                                    // ends while a background subagent is
                                    // still running is not the end of the
                                    // session.
                                    watch.gate.hold(completion.excerpt);
                                    changed = true;
                                }

                                if let Some(end) = session::turn_end_from_line(line) {
                                    // The turn end releases the held answer,
                                    // and only then does the alarm ring.
                                    if let Some((excerpt, turns)) = watch.gate.release(end) {
                                        completions.push((watch.title.clone(), excerpt, turns));
                                        changed = true;
                                    }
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

            for (title, excerpt, turns) in completions {
                // The watch is checked again under the alarm lock: a session
                // that the user un-watched while the completions were
                // collected is not fired for.
                let fired = state.fire_alarm(
                    watched_session.as_deref(),
                    title,
                    excerpt.clone(),
                    turns,
                    now,
                );
                if fired {
                    new_episode = Some(excerpt);
                }
            }

            if let Some(excerpt) = new_episode {
                // A hidden widget is of no use to the user: the alarm is
                // shown on the card, so the card is popped up. This happens
                // only when the episode starts, and not on every chime.
                reveal_widget(&app);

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
    tray::apply_monitoring(&app, enabled);

    Ok(publish(&app))
}

/// Hides the widget, leaving the app in the tray.
///
/// Nothing else changes: the monitoring, the watch and the alarm are left
/// exactly as they were, and the app keeps running.
#[tauri::command]
fn hide_widget(app: AppHandle) -> Result<WidgetState, String> {
    hide_window(&app);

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
pub(crate) async fn refresh_quota(app: AppHandle) -> Result<WidgetState, String> {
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

    hide_from_taskbar(&window);

    Ok(window)
}

/// Keeps the widget out of the taskbar and out of the Alt+Tab list.
///
/// Tauri asks the shell to drop the window from the taskbar, but the window
/// keeps the "application window" style, and that style puts it back. The tool
/// window style is the part Windows respects, so it is set here as well.
fn hide_from_taskbar(window: &WebviewWindow) {
    let Ok(hwnd) = window.hwnd() else {
        return;
    };

    unsafe {
        let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let wanted = (style & !WS_EX_APPWINDOW) | WS_EX_TOOLWINDOW;

        if wanted != style {
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, wanted);
            // The frame has to be recomputed for the new style to take hold.
            let _ = SetWindowPos(
                hwnd,
                None,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
            );
        }
    }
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
            watch_window_events(&window);

            // The window-state plugin restores the visibility the window
            // had when the app last quit, and it does so on the main thread
            // after this setup has run. A widget that was hidden to the
            // tray would then come back with no card at all, so the window
            // is shown here, and again once the plugin has had its say.
            let _ = window.show();
            let shown_again = window.clone();
            let _ = app.run_on_main_thread(move || {
                let _ = shown_again.show();
                hide_from_taskbar(&shown_again);
            });

            diagnostics::log(&format!(
                "the widget's window is ready: visible={:?} position={:?} size={:?}",
                window.is_visible(),
                window.outer_position(),
                window.outer_size()
            ));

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
            let tray = tray::build(app)?;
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
            hide_widget,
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
    use std::path::PathBuf;

    use super::{
        arm_watch, is_alarm_popup_at, ALARM_POPUP_WINDOW_MS, WINDOW_DECORATIONS, WINDOW_HEIGHT,
        WINDOW_LABEL, WINDOW_WIDTH,
    };
    use crate::session::TurnEnd;
    use crate::state::WatchRuntime;

    /// The path of the frontend, relative to the crate.
    fn frontend_path(name: &str) -> std::path::PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join(name)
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

    /// The card carries a button that sends it to the tray.
    #[test]
    fn the_card_carries_a_hide_button() {
        let path = frontend_path("index.html");
        let raw = std::fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("failed to read {}: {e}", path.display()));

        assert!(
            raw.contains("id=\"hide-widget\""),
            "the card should have a hide button"
        );
        assert!(
            raw.contains("title=\"Hide to tray\""),
            "the hide button should say what it does"
        );
    }

    /// The hide button calls the command that hides the window.
    ///
    /// The button and the command are on either side of a boundary the
    /// compiler cannot see, so the link between them is checked here.
    #[test]
    fn the_hide_button_calls_the_hide_command() {
        let path = frontend_path("src/main.ts");
        let raw = std::fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("failed to read {}: {e}", path.display()));

        assert!(
            raw.contains("invoke<WidgetState>(\"hide_widget\")"),
            "the hide button should call the hide command"
        );
    }

    /// The focus that comes with the pop-up of a hidden widget is the
    /// pop-up's own, and does not acknowledge the alarm.
    #[test]
    fn the_focus_of_a_pop_up_is_the_pop_ups_own() {
        assert!(is_alarm_popup_at(1_000, 1_000));
        assert!(is_alarm_popup_at(1_000 + ALARM_POPUP_WINDOW_MS - 1, 1_000));
    }

    /// A focus that arrives long after the pop-up is the user's own, and
    /// acknowledges the alarm as any other focus does.
    #[test]
    fn a_focus_that_arrives_late_is_not_the_pop_ups() {
        assert!(!is_alarm_popup_at(1_000 + ALARM_POPUP_WINDOW_MS, 1_000));
    }

    /// A widget that was never popped up has no pop-up focus to recognise.
    #[test]
    fn there_is_no_pop_up_without_a_pop_up() {
        assert!(!is_alarm_popup_at(1_000, 0));
    }

    /// Re-watching a session discards an answer that was still held.
    ///
    /// The tailer re-arms at the end of the transcript, so the turn end that
    /// would have released the answer can never be read: the alarm does not
    /// ring for that turn.
    #[test]
    fn a_re_watch_discards_a_held_answer() {
        let mut watch = WatchRuntime::new();
        watch.gate.hold("Done.".to_string());
        assert_eq!(watch.gate.held(), Some("Done."));
        assert_eq!(watch.gate.turns(), 1, "the held turn is counted");

        arm_watch(
            &mut watch,
            "e7bf25f2",
            PathBuf::from("transcript.jsonl"),
            None,
        );

        assert_eq!(watch.gate.held(), None);
        assert_eq!(
            watch.gate.turns(),
            0,
            "the discarded turn is not counted either"
        );
        assert_eq!(
            watch.gate.release(TurnEnd::Idle),
            None,
            "the discarded answer is never released, so the alarm stays silent"
        );
    }
}
