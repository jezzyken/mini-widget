### Task 1: Scaffold the app and prove it builds and links

**Files:**
- Create: `package.json`, `index.html`, `tsconfig.json`, `vite.config.ts`, `.gitignore`, `src/main.ts`, `src/style.css`
- Create: `src-tauri/Cargo.toml`, `src-tauri/build.rs`, `src-tauri/tauri.conf.json`, `src-tauri/capabilities/default.json`, `src-tauri/src/main.rs`, `src-tauri/src/lib.rs`, `src-tauri/icons/*`
- Test: `src-tauri/src/lib.rs` (inline `#[cfg(test)] mod tests`)

**Interfaces:**
- Consumes: nothing.
- Produces: a crate named `minimax-usage-widget` with lib target `minimax_usage_widget_lib`, `pub fn run()` in `src-tauri/src/lib.rs`, and `src-tauri/src/main.rs` calling `minimax_usage_widget_lib::run()`. The npm scripts `dev`, `build`, `preview`, `tauri`.

- [ ] **Step 1: Generate the scaffold into a temp directory and copy it in**

The template name is `vanilla-ts` (not `vanilla-typescript`); `--template vanilla-typescript` fails with "not a valid template". The repo already contains `docs/` and `.git/`, so scaffold elsewhere and copy:

```bash
cd /c/Users/jezre/Documents/proj/mini-widget
npm create tauri-app@latest "$TEMP/tauri-scaffold" -- --template vanilla-ts --manager npm --yes
```

A scaffold generated with exactly this command is already present at `C:\Users\jezre\AppData\Local\Temp\tauri-scaffold` — check for it and reuse it rather than regenerating; if it is gone, run the command above to recreate it.

Copy `package.json`, `index.html`, `tsconfig.json`, `vite.config.ts`, `.gitignore`, `src/`, `src-tauri/` into the repo root, leaving `docs/` and `.git/` untouched. Then `npm install`.

- [ ] **Step 2: Write `src-tauri/Cargo.toml` with the exact dependency set**

```toml
[package]
name = "minimax-usage-widget"
version = "0.1.0"
description = "Floating MiniMax Token Plan usage widget"
edition = "2024"

[lib]
name = "minimax_usage_widget_lib"
crate-type = ["staticlib", "cdylib", "rlib"]

[build-dependencies]
tauri-build = { version = "2", features = [] }

[dependencies]
tauri = { version = "2", features = ["tray-icon"] }
tauri-plugin-autostart = "2"
tauri-plugin-window-state = "2"
tauri-plugin-opener = "2"
tauri-plugin-single-instance = "2"
serde = { version = "1", features = ["derive"] }
serde_json = "1"
reqwest = { version = "0.12", default-features = false, features = ["native-tls", "json"] }
tokio = { version = "1", features = ["time"] }
notify-rust = "4"
windows = { version = "0.62", features = ["Win32_Media_Audio"] }

[profile.release]
codegen-units = 1
lto = true
opt-level = "s"
panic = "abort"
strip = true
```

`windows` stays on `0.62` so it unifies with Tauri 2.13's own dependency instead of pulling a second copy. `notify-rust` 4.19 depends on `tauri-winrt-notification` → `windows ^0.62`, so all three land on the same crate.

- [ ] **Step 3: Write `src-tauri/tauri.conf.json`**

Set `productName` to `MiniMax Usage Widget`, `identifier` to `com.minimaxusage.widget`, and the single window to:

```json
"windows": [{
  "label": "main",
  "title": "MiniMax Usage",
  "width": 300,
  "height": 224,
  "decorations": false,
  "transparent": true,
  "alwaysOnTop": true,
  "skipTaskbar": true,
  "resizable": false,
  "shadow": false,
  "visible": true
}]
```

Keep `app.withGlobalTauri: true`, `frontendDist: "../dist"`, `beforeDevCommand: "npm run dev"`, `beforeBuildCommand: "npm run build"`, `devUrl: "http://localhost:1420"`, and the scaffold's `bundle.icon` list. Leave `security.csp` as `null`.

- [ ] **Step 4: Write `src-tauri/capabilities/default.json`**

```json
{
  "$schema": "../gen/schemas/desktop-schema.json",
  "identifier": "default",
  "description": "Capability for the widget window",
  "windows": ["main"],
  "permissions": ["core:default", "core:window:allow-start-dragging", "opener:default"]
}
```

- [ ] **Step 5: Write a placeholder `src-tauri/src/lib.rs` with one passing test**

`lib.rs` holds `pub fn run()` (which does nothing yet) and one `#[cfg(test)] mod tests` with a single `#[test] fn scaffold_builds()` asserting `true`. `src-tauri/src/main.rs` keeps the scaffold's `windows_subsystem = "windows"` attribute and calls `minimax_usage_widget_lib::run()`.

- [ ] **Step 6: Verify the whole dependency tree compiles and links**

```bash
cd /c/Users/jezre/Documents/proj/mini-widget/src-tauri
"C:/Users/jezre/.cargo/bin/cargo.exe" build
```

Expected: `Finished dev profile` with no errors. This is the step that proves the MSVC linker, the `windows` crate's `Win32_Media_Audio` feature, `notify-rust`, and `reqwest`+`native-tls` all build on this machine.

- [ ] **Step 7: Verify the frontend builds**

```bash
cd /c/Users/jezre/Documents/proj/mini-widget
npm run build
```

Expected: `dist/index.html` exists.

- [ ] **Step 8: Commit**

```bash
git add package.json index.html tsconfig.json vite.config.ts .gitignore src src-tauri
git commit -m "feat: scaffold Tauri app with widget dependencies"
```

---

