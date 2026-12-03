# Shared context for every implementer dispatch

Read this before you start. It is the same for every task.

## Where the work happens

**Work in the worktree, never in the main checkout:**

```
C:\Users\jezre\Documents\proj\mini-widget\.worktrees\minimax-widget
```

That directory is the git worktree on branch `feature/minimax-widget`. Every `cd /c/Users/jezre/Documents/proj/mini-widget/...` path printed in a task brief means **this worktree**, not the main checkout at `C:\Users\jezre\Documents\proj\mini-widget`. The main checkout is `master` and must not be touched.

Git Bash paths: `/c/Users/jezre/Documents/proj/mini-widget/.worktrees/minimax-widget`.

## Toolchain

- `cargo` is **not on this session's PATH**. Call it by absolute path:
  `"C:/Users/jezre/.cargo/bin/cargo.exe"` (Git Bash) or `C:\Users\jezre\.cargo\bin\cargo.exe` (PowerShell).
- **Do not** call `vcvars64.bat` and do not open a `cmd /c` wrapper — rustc finds `link.exe` through the registry on its own, and `cmd /c` does not inherit the shell's working directory. Run cargo from the crate directory directly.
- Rust edition 2024, MSVC toolchain, Windows 11.
- Node 24 is installed. `node --test` runs TypeScript natively (type annotations are stripped) — no build step, no ts-node, no extra dependency.
- `npm run tauri dev` **hangs** (it starts a long-running dev server and opens a window). Never run it. Use `npm run build` for the frontend and `cargo test` / `cargo build` for the crate.

## Dependency set (already pinned in `src-tauri/Cargo.toml`)

Do **not** add a dependency. The set is final:

```toml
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
```

`tray-icon` is **not** a default Tauri feature — without it the tray API does not exist.
`windows` stays on `0.62` so it unifies with Tauri 2.13's own dependency rather than pulling a second copy.
The `tauri-plugin-notification` plugin is deliberately **not** used; `notify-rust` is called directly.

## Versions and identifiers

- Tauri `2.13.0`. Crate name `minimax-usage-widget`, lib target `minimax_usage_widget_lib`.
- `bundle.identifier` = `com.minimaxusage.widget`. That same string is the config directory (`%APPDATA%\com.minimaxusage.widget`), the config file's parent directory, and the AppUserModelID used for toasts.
- Quota endpoints, called **directly** against `api.minimax.io` — never through the `127.0.0.1:18787` billion-context proxy:
  - primary `https://api.minimax.io/v1/token_plan/remains`
  - fallback `https://api.minimax.io/v1/api/openplatform/coding_plan/remains`
- Console page for the tray's "Open MiniMax console": `https://platform.minimax.io/console/usage`.

## API lookups

The Tauri 2.13.0 crate source is extracted on this machine at
`C:\Users\jezre\AppData\Local\Temp\tauri-src\ex\tauri-2.13.0\src` — grep it instead of guessing a signature. The plugin sources are at
`C:\Users\jezre\AppData\Local\Temp\tauri-src\ex2\<plugin>-<version>`.

## Commit rules

- Conventional commit messages, e.g. `feat: add widget config file with monitoring flag`.
- **Never** add a `Co-Authored-By` trailer and **never** add Claude or AI attribution of any kind.
- Commit only the files your task touches. `docs/`, `scripts/`, `.git/` and the plan file are not yours to change.
- `git add` explicit paths — never `git add -A` (the worktree directory lives inside the repo root).

## Testing

- Follow the task's TDD steps exactly: write the failing test, run it and watch it fail, implement, run it and watch it pass.
- Record the real failing output and the real passing output in your report. Never fabricate a result — if a step does not produce the expected output, say so and fix it.
- Run the focused test while iterating; run the whole suite once before committing.
- Test output must be pristine. No stray warnings, no `dbg!`, no commented-out code.

## Rules of engagement

- Implement exactly what the brief specifies. No extra features, no "while I was in there" refactors.
- Do not create or split files beyond the ones the brief names.
- Do not dispatch subagents — not for implementation, and not for review. You do the work yourself; a separate reviewer is dispatched by the controller afterwards.
- If the brief is ambiguous, or you need a decision the brief does not make, **stop and report** (status `NEEDS_CONTEXT`) with the question. Do not guess.
- If the task turns out to need an architectural decision with several valid answers, stop and report `BLOCKED` with what you tried.
