### Task 14: The tray icon and its menu

**Files:**
- Modify: `src-tauri/src/lib.rs`

**Interfaces:**
- Consumes: the commands from Task 10; `tauri_plugin_autostart::ManagerExt`; `tauri_plugin_opener::OpenerExt`.
- Produces: a tray icon whose left click toggles the widget and whose right-click menu carries the items below.

- [ ] **Step 1: Build the tray menu in `setup`**

Use `tauri::menu::{Menu, MenuItem, CheckMenuItem}` and `tauri::tray::{TrayIconBuilder, TrayIconEvent, MouseButton, MouseButtonState}`:

| Item id | Kind | Label | Behaviour |
|---|---|---|---|
| `toggle` | MenuItem | "Hide widget" / "Show widget" | toggles the window's visibility |
| `refresh` | MenuItem | "Refresh now" | `invoke`-equivalent: one poll, does not re-enable monitoring |
| `monitoring` | CheckMenuItem | "Monitoring" | checked = `monitoring_enabled`; toggling calls `controller.set_enabled` and persists it |
| `watched` | MenuItem | "Watched session: e7bf25f2 — \"MiniMax usage widget\"" / "Watched session: none" | disabled when nothing is watched; clicking copies the session id to the clipboard |
| `stop-alarm` | MenuItem | "Stop alarm" | enabled only while the alarm is ringing; acknowledges it |
| `console` | MenuItem | "Open MiniMax console" | opens `https://platform.minimax.io/console/usage` |
| `autostart` | CheckMenuItem | "Start with Windows" | reflects `app.autolaunch().is_enabled()`; toggling calls `enable()` / `disable()` |
| `quit` | MenuItem | "Quit" | `app.exit(0)` |

Construct them with `MenuItem::with_id(app, id, text, enabled, None::<&str>)` and `CheckMenuItem::with_id(app, id, text, enabled, checked, None::<&str>)`, then `Menu::with_items(app, &[&toggle, &refresh, ...])`.

The tray icon uses `app.default_window_icon().unwrap().clone()` — the bundle icons are embedded at build time, so no PNG decoding (and therefore no `image-png` feature) is needed.

`TrayIconBuilder::new().icon(...).menu(&menu).tooltip("MiniMax usage").show_menu_on_left_click(false).on_menu_event(...).on_tray_icon_event(...).build(app)`.

- [ ] **Step 2: Wire the handlers**

`on_menu_event` dispatches on `event.id().as_ref()`. `on_tray_icon_event` handles `TrayIconEvent::Click { button, button_state, .. }`: on `MouseButton::Left` with `MouseButtonState::Up`, toggle the window's visibility.

Note that the same handler must **not** also be registered on `tauri::Builder::on_menu_event` — that would run it twice for one click.

- [ ] **Step 3: Keep the tray in sync with the state**

After every state change (poll result, watch change, alarm fire or acknowledge, monitoring toggle) the tray's labels and checkbox states are refreshed: the `toggle` label becomes "Hide widget" or "Show widget"; the `watched` item becomes the disabled "Watched session: none" placeholder when nothing is watched; the `stop-alarm` item is enabled only while the alarm rings; the `monitoring` and `autostart` checkboxes reflect their real state.

Because the menu items are created inside `setup`, keep them in the app state (a `Mutex<Vec<...>>` of the concrete item handles, or the `TrayIcon` handle plus the `Menu` handle) so they can be updated later.

- [ ] **Step 4: Verify the build and the tests**

```bash
cd /c/Users/jezre/Documents/proj/mini-widget/src-tauri
"C:/Users/jezre/.cargo/bin/cargo.exe" test
```

Expected: all tests pass and the crate compiles.

- [ ] **Step 5: Commit**

```bash
git add src-tauri/src/lib.rs src-tauri/src/state.rs
git commit -m "feat: add tray icon and menu"
```

---

