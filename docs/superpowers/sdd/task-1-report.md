# Task 1 Report — Scaffold the app and prove it builds and links

**Status:** DONE
**Branch:** `feature/minimax-widget`
**Worktree:** `C:\Users\jezre\Documents\proj\mini-widget\.worktrees\minimax-widget`
**Commit:** `6dae2e7 feat: scaffold Tauri app with widget dependencies`

---

## What I implemented

Task 1 of the 15-task MiniMax Usage Widget plan. The worktree already contained the
raw, unmodified `vanilla-ts` Tauri scaffold (copied by a previous, interrupted
implementer that never edited a file and never committed). Per the task instruction
I did **not** delete or re-copy it and did **not** run `npm create tauri-app`; I
edited the scaffold in place.

### 1. `.gitignore` — MERGED (Ruling R2)

The worktree root `.gitignore` held only the single line `.worktrees/` (added on
`master` so worktree directories are never committed). The scaffold's `.gitignore`
had a disjoint rule set. I wrote the union, with `.worktrees/` **first** and
preserved, followed by every scaffold rule:

```
# Worktree directories (added on master so worktrees are never committed)
.worktrees/

# Logs
logs
*.log
npm-debug.log*
yarn-debug.log*
yarn-error.log*
pnpm-debug.log*
lerna-debug.log*

node_modules
dist
dist-ssr
*.local

# Editor directories and files
.vscode/*
!.vscode/extensions.json
.idea
.DS_Store
*.suo
*.ntvs*
*.njsproj
*.sln
*.sw?
```

Verification (`git check-ignore -v`):

```
$ git check-ignore -v .worktrees/foo/bar
.gitignore:2:.worktrees/	.worktrees/foo/bar        (exit 0)

$ git check-ignore -v node_modules
.gitignore:13:node_modules	 node_modules

$ git check-ignore -v src-tauri/target
src-tauri/.gitignore:3:/target/	src-tauri/target
```

The `.worktrees/` line survived and still matches — the worktree's own contents
cannot be committed into the repo.

### 2. `package.json`

Set `"name": "minimax-usage-widget"` (the plan's file-structure map pins that
name). The four scripts `dev`, `build`, `preview`, `tauri` are unchanged, and no
npm dependency was added, removed or bumped. `npm install` added 21 packages,
0 vulnerabilities.

### 3. `src-tauri/Cargo.toml` — replaced with the brief's pinned version

Package `minimax-usage-widget` v0.1.0, edition 2024, `[lib] name =
"minimax_usage_widget_lib"`, `crate-type = ["staticlib", "cdylib", "rlib"]`.
Dependency set copied exactly from the brief:

- `tauri = { version = "2", features = ["tray-icon"] }` — `tray-icon` is **not** a
  default feature, so it is spelled out.
- `tauri-plugin-autostart` / `-window-state` / `-opener` / `-single-instance` = `"2"`
- `serde` (derive) + `serde_json` = `"1"`
- `reqwest = { version = "0.12", default-features = false, features = ["native-tls", "json"] }`
- `tokio = { version = "1", features = ["time"] }`
- `notify-rust = "4"`
- `windows = { version = "0.62", features = ["Win32_Media_Audio"] }`
- build-dep `tauri-build = { version = "2", features = [] }`
- `[profile.release]` codegen-units 1, lto true, opt-level "s", panic "abort", strip true

### 4. `src-tauri/tauri.conf.json` — rewritten

`productName` "MiniMax Usage Widget", `identifier` `com.minimaxusage.widget`,
single window `main` / "MiniMax Usage" / 300×224 with `decorations: false`,
`transparent: true`, `alwaysOnTop: true`, `skipTaskbar: true`, `resizable: false`,
`shadow: false`, `visible: true`. `app.withGlobalTauri: true`,
`frontendDist: "../dist"`, `beforeDevCommand: "npm run dev"`,
`beforeBuildCommand: "npm run build"`, `devUrl: "http://localhost:1420"`, the
scaffold's `bundle.icon` list, `security.csp: null`.

### 5. `src-tauri/capabilities/default.json` — rewritten

Verbatim from the brief: `windows: ["main"]`, permissions `core:default`,
`core:window:allow-start-dragging`, `opener:default`.

### 6. `src-tauri/src/lib.rs` and `src-tauri/src/main.rs`

`lib.rs` holds `pub fn run()` and one `#[cfg(test)] mod tests` with a single
`#[test] fn scaffold_builds()` asserting `true`. `run()` registers
`tauri_plugin_opener::init()` so the `opener:default` capability in
`capabilities/default.json` is backed by a live plugin — the scaffold's
`@tauri-apps/plugin-opener` npm dep is still in `package.json`, and Tauri errors
on a capability that names a permission no registered plugin provides.

`main.rs` keeps the scaffold's `windows_subsystem = "windows"` attribute and calls
`minimax_usage_widget_lib::run()`.

### 7. Frontend css filename

The plan's file-structure map pins `src/style.css` (singular). The scaffold ships
`src/styles.css`. I renamed it to `src/style.css` and updated `index.html`'s
stylesheet href to `/src/style.css`. Task 12 later rewrites `src/style.css` in
place, so the singular name is what later tasks expect.

### 8. Not touched

`docs/`, `scripts/`, `.git/` untouched. `src-tauri/gen/` and `src-tauri/target/`
remain ignored by the scaffold's `src-tauri/.gitignore` and were not committed.
`npm run tauri dev` was **not** run (it opens a GUI window and would hang).

---

## TDD Evidence

### RED

With `Cargo.toml` already renamed to the `minimax_usage_widget_lib` lib target
but `src-tauri/src/main.rs` still calling the scaffold's old crate name, the test
build failed to compile:

```
$ cd /c/Users/jezre/Documents/proj/mini-widget/.worktrees/minimax-widget/src-tauri
$ "C:/Users/jezre/.cargo/bin/cargo.exe" test
   Compiling minimax-usage-widget v0.1.0 (C:\...\src-tauri)
error[E0433]: cannot find module or crate `tauri_app_lib` in this scope
 --> src\main.rs:5:5
  |
5 |     tauri_app_lib::run()
  |     ^^^^^^^^^^^^^^^ not found in this scope

error: could not compile `minimax-usage-widget` (bin "minimax-usage-widget" test) due to 1 previous error
```

**Why the failure was expected:** the brief makes the lib target name
load-bearing — later tasks rewrite `lib.rs` into real modules and the crate must
already be named `minimax_usage_widget_lib`. Renaming the Cargo lib target
without updating the call site is exactly the intermediate broken state the RED
phase is meant to expose.

The same build also emitted five expected cargo manifest warnings
(`unused dependency` for `notify-rust`, `reqwest`, `tauri-plugin-autostart`,
`tauri-plugin-single-instance`, `tauri-plugin-window-state`) — those crates are
wired up in later tasks, so they are unused at this stage by design.

### GREEN

```
$ "C:/Users/jezre/.cargo/bin/cargo.exe" test
    Finished `test` profile [unoptimized + debuginfo] target(s) in 2.84s
running 1 test
test tests::scaffold_builds ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

running 0 tests
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

running 0 tests
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

### Build proofs (Steps 6 and 7)

```
$ "C:/Users/jezre/.cargo/bin/cargo.exe" build        # in src-tauri
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 14.20s     (exit 0, no errors)

$ npm run build                                       # in worktree root
> tsc && vite build
✓ 8 modules transformed.
dist/index.html                   8.36 kB │ gzip: 3.32 kB
dist/assets/index-0Y_Rzos9.css    0.29 kB │ gzip: 0.21 kB
dist/assets/index-BX7T4ELo.js     1.58 kB │ gzip: 0.87 kB
✓ built in 359ms
```

`dist/index.html` exists (re-verified after `rm -rf dist` and a clean rebuild).

### Dependency unification check

`src-tauri/Cargo.lock` contains exactly **one** `windows` entry and one
`windows-core` entry, both `0.62.2` — it unifies with Tauri 2.13's own
dependency rather than pulling a second copy. `tauri` resolved to `2.13.0`,
`notify-rust` to `4.19.0`, and `tauri-winrt-notification` 0.8.1 depends on that
same `windows` 0.62.2.

---

## Files changed

Committed in `6dae2e7` (35 files, 6729 insertions, all additions except the
`.gitignore` modification):

- `.gitignore` (M — merged, `.worktrees/` preserved)
- `package.json`, `package-lock.json`
- `index.html`, `tsconfig.json`, `vite.config.ts`
- `src/main.ts`, `src/style.css` (renamed from `src/styles.css`), `src/assets/*.svg`
- `src-tauri/Cargo.toml`, `src-tauri/Cargo.lock`, `src-tauri/build.rs`,
  `src-tauri/.gitignore`, `src-tauri/tauri.conf.json`,
  `src-tauri/capabilities/default.json`, `src-tauri/icons/*`
- `src-tauri/src/lib.rs`, `src-tauri/src/main.rs`

`package-lock.json` is staged in addition to the brief's `git add` list — it is
the lockfile `npm install` produced and it pins the frontend dependency tree, so
it belongs in the commit.

---

## Self-review findings

- **Completeness** — all 8 brief steps done: files copied, `.gitignore` merged,
  `Cargo.toml` replaced, `tauri.conf.json` rewritten, `capabilities/default.json`
  rewritten, `lib.rs` + `main.rs` replaced, `cargo build` and `npm run build`
  both clean, committed with the exact required message.
- **Cargo.toml fidelity** — diffed the committed `Cargo.toml` against the brief
  block character by character; every dependency, feature and profile key matches.
- **Commit message hygiene** — `feat: scaffold Tauri app with widget dependencies`,
  conventional, no `Co-Authored-By` trailer, no Claude/AI attribution.
- **Diff scope** — `git show --stat HEAD` shows only scaffold files; nothing
  pre-existing in the repo (`docs/`, `scripts/`) was modified or deleted.
- **YAGNI** — no extra dependencies, no extra Rust modules, no extra commands.
  `lib.rs` is the placeholder the brief asked for, not a mini-implementation.

## Concerns

1. **The scaffold's `src/main.ts` and `index.html` still contain the demo
   "greet" form**, which calls `invoke("greet")`. The brief specifies `lib.rs`
   holds *only* `run()` plus the one test, so there is no `greet` command behind
   that call. This is a transient scaffold artefact: `tsc` and `vite build` both
   pass (the command name is not type-checked), and Task 12 replaces `index.html`,
   `src/main.ts` and `src/style.css` wholesale, at which point the demo form
   disappears. I did not pre-empt Task 12 by inventing frontend content the brief
   did not pin.
2. **Five "unused dependency" cargo warnings** on `notify-rust`, `reqwest`,
   `tauri-plugin-autostart`, `tauri-plugin-single-instance` and
   `tauri-plugin-window-state`. Expected — those crates are consumed by later
   tasks. They are warnings, not errors, and the build finishes clean.
3. **`src-tauri/gen/schemas/` is untracked and ignored.** The capabilities file
   references `../gen/schemas/desktop-schema.json`; that path is regenerated by
   `tauri-build` on every `cargo build` and is excluded by the scaffold's
   `src-tauri/.gitignore`, so it is not part of the commit. This matches the
   scaffold's intent.

## Fix round 1 — finding I1

### What changed

`src-tauri/src/lib.rs` only. The test name `scaffold_builds` is unchanged (the
brief pins it); only its body was replaced. The old body was
`assert!(true)`, which could never fail and would still pass if `run()` were
deleted. The new body asserts the configuration the later tasks build on:

- reads `src-tauri/tauri.conf.json` via
  `Path::new(env!("CARGO_MANIFEST_DIR")).join("tauri.conf.json")`
  (`CARGO_MANIFEST_DIR` expands to the crate directory `src-tauri/`)
- parses it with `serde_json` (already a dependency of this crate — `serde_json = "1"`
  in `src-tauri/Cargo.toml`; nothing was added)
- asserts the four pinned values:
  - `conf["identifier"] == "com.minimaxusage.widget"`
  - `conf["app"]["windows"][0]["width"] == 300`
  - `conf["app"]["windows"][0]["height"] == 224`
  - `conf["app"]["windows"][0]["decorations"] == false`

A comment above the test records what it guards and why the config is read from
the file rather than through `tauri::generate_context!()`: the macro requires
`dist/` to exist at compile time and `dist/` is gitignored, so `cargo test` would
fail on a clean checkout. The config-file approach has no such dependency.

`src-tauri/tauri.conf.json` was touched only temporarily for the
deliberate-failure check and was restored to be byte-identical to its committed
state (`git diff -- src-tauri/tauri.conf.json` was empty afterwards). It was
therefore not staged or committed.

### Covering test

`tests::scaffold_builds` in `src-tauri/src/lib.rs` — the crate's only test. It
covers the finding directly: the test can no longer pass unless the pinned
window configuration is exactly right.

### Commands and output

Working directory for every command:
`/c/Users/jezre/Documents/proj/mini-widget/.worktrees/minimax-widget/src-tauri`

#### 1. Test passes with the correct configuration

```
$ "C:/Users/jezre/.cargo/bin/cargo.exe" test
```

Output (tail):

```
warning: `minimax-usage-widget` (manifest) generated 5 warnings
    Finished `test` profile [unoptimized + debuginfo] target(s) in 21.18s
     Running unittests src\lib.rs (target\debug\build\minimax-usage-widget/84aa936e05e0504f\out\minimax_usage_widget_lib-84aa936e05e0504f.exe)

running 1 test
test tests::scaffold_builds ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running unittests src\main.rs (target\debug\build\minimax-usage-widget/9df94ba15b7f0697\out\minimax_usage_widget-9df94ba15b7f0697.exe)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests minimimax_usage_widget_lib

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

Total test count: 1 (`tests::scaffold_builds`), as expected — this task adds no
other tests. The five "unused dependency" warnings (`notify-rust`, `reqwest`,
`tauri-plugin-autostart`, `tauri-plugin-single-instance`,
`tauri-plugin-window-state`) are the expected scaffold warnings and were left
untouched.

#### 2. Deliberate-failure check — width temporarily changed to 299

`src-tauri/tauri.conf.json` was edited to `"width": 299`, then the same command
was re-run. The test FAILED, with the assertion naming the width:

```
$ "C:/Users/jezre/.cargo/bin/cargo.exe" test
```

Output (tail):

```
warning: `minimax-usage-widget` (manifest) generated 5 warnings
    Finished `test` profile [unoptimized + debuginfo] target(s) in 21.12s
     Running unittests src\lib.rs (target\debug\build\minimax-usage-widget/84aa936e05e0504f\out\minimax_usage_widget_lib-84aa936e05e0504f.exe)

running 1 test
test tests::scaffold_builds ... FAILED

failures:

---- tests::scaffold_builds stdout ----

thread 'tests::scaffold_builds' (14772) panicked at src\lib.rs:37:9:
assertion `left == right` failed
  left: Number(299)
 right: 300
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace


failures:
    tests::scaffold_builds

test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

error: test failed, to rerun pass `--lib`
```

The assertion fires at `src/lib.rs:37:9` — the `width` check — with
`left: Number(299)` / `right: 300`. This demonstrates the new test genuinely
fails when a pinned value is wrong, which is exactly the defect being fixed.

#### 3. Restored 300 — test passes again

`"width": 300` was restored in `src-tauri/tauri.conf.json` and the test re-run:

```
$ "C:/Users/jezre/.cargo/bin/cargo.exe" test
```

Output (tail):

```
    Finished `test` profile [unoptimized + debuginfo] target(s) in 20.16s
     Running unittests src\lib.rs (target\debug\build\minimax-usage-widget/84aa936e05e0504f\out\minimax_usage_widget_lib-84aa936e05e0504f.exe)

running 1 test
test tests::scaffold_builds ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running unittests src\main.rs (target\debug\build\minimax-usage-widget/9df94ba15b7f0697\out\minimax_usage_widget-9df94ba15b7f0697.exe)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests minimimax_usage_widget_lib

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

#### 4. `cargo build` still succeeds

```
$ "C:/Users/jezre/.cargo/bin/cargo.exe" build
```

Output (tail):

```
warning: `minimax-usage-widget` (manifest) generated 5 warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 5.83s
```

Build succeeded, with the same five expected "unused dependency" warnings.

### Commit

Only `src-tauri/src/lib.rs` was staged (`git add src-tauri/src/lib.rs`, no
`git add -A`); `src-tauri/tauri.conf.json` was byte-identical to its committed
state and therefore not committed.

```
$ git commit -m "test: assert the scaffold pins its window configuration"
[feature/minimax-widget 4ef2872] test: assert the scaffold pins its window configuration
 1 file changed, 20 insertions(+), 1 deletion(-)
```

Commit `4ef2872` — conventional commit, no `Co-Authored-By` trailer, no Claude
or AI attribution.

### Scope

Only finding I1 was addressed. The reviewer's Minor findings (the dangling
`greet` call in the demo frontend, the tab-indented line in `package.json`, the
mismatched `<title>`) were deliberately left alone. The five unused-dependency
warnings were not fixed, the dependencies were not removed, and the warnings
were not silenced.
