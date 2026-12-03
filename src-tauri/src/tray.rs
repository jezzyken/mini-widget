//! The tray icon and its menu.
//!
//! The tray is the widget's second face: it shows and hides the window,
//! refreshes the quota once, turns the polling on and off, and quits the
//! app. The items whose label or check state changes are kept in the app's
//! own state, so that the menu and the card never disagree.

use std::sync::Mutex;

use tauri::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Wry};
use tauri_plugin_autostart::ManagerExt as AutostartExt;
use tauri_plugin_opener::OpenerExt;

use crate::diagnostics;
use crate::state::{AppState, WidgetState};
use crate::WINDOW_LABEL;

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
pub struct TrayUi {
    toggle: MenuItem<Wry>,
    monitoring: CheckMenuItem<Wry>,
    watched: MenuItem<Wry>,
    stop_alarm: MenuItem<Wry>,
    autostart: CheckMenuItem<Wry>,
}

/// The tray items, taken out of their lock.
///
/// The items are cloned so that they can be read and changed without
/// holding the lock: changing a label waits for the main thread, and
/// holding the lock across that wait could deadlock against a command that
/// runs on the main thread.
fn items(app: &AppHandle) -> Option<TrayUi> {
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
pub fn refresh(app: &AppHandle, view: &WidgetState) {
    let Some(ui) = items(app) else {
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
pub fn build(app: &mut tauri::App) -> tauri::Result<TrayUi> {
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

/// Shows or hides the widget.
fn toggle_window(app: &AppHandle) {
    let Some(window) = app.get_webview_window(WINDOW_LABEL) else {
        return;
    };

    if window.is_visible().unwrap_or(false) {
        let _ = window.hide();
    } else {
        crate::show_widget(app);
    }

    crate::publish(app);
}

/// Turns the polling on or off and remembers the choice.
pub fn apply_monitoring(app: &AppHandle, enabled: bool) {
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
                if let Err(error) = crate::refresh_quota(app).await {
                    diagnostics::log(&format!("the manual refresh failed: {error}"));
                }
            });
        }
        TRAY_MONITORING => {
            // The menu item carries the state the user just chose.
            let enabled = monitoring_checked(app).unwrap_or(false);
            apply_monitoring(app, enabled);
            crate::publish(app);
        }
        TRAY_WATCHED => {
            crate::show_widget(app);
            crate::publish(app);
        }
        TRAY_STOP_ALARM => {
            crate::acknowledge_alarm(app);
            crate::publish(app);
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
            crate::publish(app);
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

#[cfg(test)]
mod tests {
    use super::watched_label;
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
}
