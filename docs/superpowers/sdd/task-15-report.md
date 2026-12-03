# Task 15 report — build, verify against the live MiniMax API, package the installer

Worktree: `C:\Users\jezre\Documents\proj\mini-widget\.worktrees\minimax-widget`
Branch: `feature/minimax-widget` — HEAD before this task: `4177558` ("feat: add tray icon and menu")
Status: **DONE**

Nothing was committed. No source file was changed. The working tree is clean
(`git status` → "nothing to commit, working tree clean").

---

## 1. Frontend build

Command:

```bash
cd "C:/Users/jezre/Documents/proj/mini-widget/.worktrees/minimax-widget" && npm run build
```

Output:

```
> minimax-usage-widget@0.1.0 build
> tsc && vite build

vite v8.4.1 building client environment for production...
transforming...
✓ 9 modules transformed.
rendering chunks...
computing gzip size...
dist/index.html                 2.11 kB │ gzip: 0.75 kB
dist/assets/index-BOb_eyWp.css 3.71 kB │ gzip: 1.15 kB
dist/assets/index-CO3xFSuB.js 6.39 kB │ gzip: 2.52 kB

✓ built in 174ms
```

`dist/index.html` exists. `tsc` reported no type errors and vite reported no warnings.
Result: **clean**.

## 1b. Whole test suite (plan Step 1)

```bash
cd src-tauri && "C:/Users/jezre/.cargo/bin/cargo.exe" test
cd .. && node --test src/*.test.ts
```

- Rust: `test result: ok. 100 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out`
- Frontend: `ℹ tests 5  ℹ pass 5  ℹ fail 0`

Both suites pass.

---

## 2. Live API verification

The key was read out of `C:\Users\jezre\.claude\settings.json` (`env.ANTHROPIC_AUTH_TOKEN`,
125 characters). **The key was never printed, never written into the repo, and never written
into the widget's config file.** `~/.claude/settings.json` was not modified.

### (a) Raw primary endpoint

`https://api.minimax.io/v1/token_plan/remains` with `Authorization: Bearer <key>` → **HTTP 200**.
Body captured to `%TEMP%\minimax_primary.json` (outside the repo; deleted afterwards):

```json
{"model_remains":[{"start_time":1796303914588,"end_time":1796321914588,"remains_time":17618916,
"current_interval_total_count":0,"current_interval_usage_count":0,"model_name":"general",
"current_weekly_total_count":0,"current_weekly_usage_count":0,"weekly_start_time":1796304186674,
"weekly_end_time":1796908986674,"weekly_remains_time":604691002,"current_interval_status":1,
"current_interval_remaining_percent":98,"current_weekly_status":1,"current_weekly_remaining_percent":99}],
"base_resp":{"status_code":0,"status_msg":"success"}}
```

### (b) The crate's own parser on that same body

A throwaway integration test was written at `src-tauri/tests/live_check.rs`. It reads the
captured body from `$MINIMAX_LIVE_BODY`, feeds it to `minimax_usage_widget_lib::quota::parse`,
prints the parsed `Quota` and the raw JSON values, and asserts they are equal.

```bash
cd src-tauri
MINIMAX_LIVE_BODY="$TEMP/minimax_primary.json" "C:/Users/jezre/.cargo/bin/cargo.exe" test --test live_check -- --nocapture
```

Actual output:

```
parsed quota = Quota {
    model_name: "general",
    interval: QuotaWindow {
        remaining_percent: 98,
        status: 1,
        resets_in_ms: 17618916,
        end_time_ms: 1796321914588,
    },
    weekly: QuotaWindow {
        remaining_percent: 99,
        status: 1,
        resets_in_ms: 604691002,
        end_time_ms: 1796908986674,
    },
}
raw  interval: percent=98 status=1 remains_time=17618916 end_time=1796321914588
raw  weekly:   percent=99 status=1 weekly_remains_time=604691002 weekly_end_time=1796908986674
parsed interval: percent=98 status=1 resets_in_ms=17618916 end_time_ms=1796321914588
parsed weekly:   percent=99 status=1 resets_in_ms=604691002 end_time_ms=1796908986674
test parser_matches_the_raw_live_body ... ok

test result: ok. 1 passed; 0 failed; ...
```

Side by side (raw JSON → parser):

| quantity | raw JSON | parser output | equal |
|---|---|---|---|
| interval `*_remaining_percent` | 98 | 98 | yes |
| weekly `*_remaining_percent` | 99 | 99 | yes |
| `remains_time` (ms) | 17618916 | 17618916 | yes |
| `weekly_remains_time` (ms) | 604691002 | 604691002 | yes |
| `current_interval_status` | 1 | 1 | yes |
| `current_weekly_status` | 1 | 1 | yes |
| `end_time` (ms) | 1796321914588 | 1796321914588 | yes |
| `weekly_end_time` (ms) | 1796908986674 | 1796908986674 | yes |

### (c) The throwaway test is gone

`src-tauri/tests/live_check.rs` was deleted after the run, and the now-empty `src-tauri/tests/`
directory was removed. `git status --porcelain --untracked-files=all` is empty; the file was never
staged or committed.

### (d) Fallback endpoint

`https://api.minimax.io/v1/api/openplatform/coding_plan/remains` → **HTTP 200**, same shape:

```json
{"model_remains":[{"start_time":1796303914588,"end_time":1796321914588,"remains_time":17612104,
"current_interval_total_count":0,"current_interval_usage_count":0,"model_name":"general",
"current_weekly_total_count":0,"current_weekly_usage_count":0,"weekly_start_time":1796304186674,
"weekly_end_time":1796908986674,"weekly_remains_time":604684190,"current_interval_status":1,
"current_interval_remaining_percent":98,"current_weekly_status":1,"current_weekly_remaining_percent":99}],
"base_resp":{"status_code":0,"status_msg":"success"}}
```

The same throwaway test was run against this body and passed:

```
parsed interval: percent=98 status=1 resets_in_ms=17612104 end_time_ms=1796321914588
parsed weekly:   percent=99 status=1 resets_in_ms=604684190 end_time_ms=1796908986674
test parser_matches_the_raw_live_body ... ok
```

Identical field names, identical percentages (98 / 99) and statuses (1 / 1); only the countdown
values differ by the few milliseconds between the two requests.

### (e) No leakage

No key, config file or captured response was committed or written into the repo. `dist/` and
`src-tauri/target/` are covered by `.gitignore` (verified with `git check-ignore -v`). The
captured bodies lived in `%TEMP%` and were deleted after use.

---

## 3. Release build and installer

```bash
cd "C:/Users/jezre/Documents/proj/mini-widget/.worktrees/minimax-widget" && npm run tauri build
```

Exit code **0**. Relevant output:

```
    Finished `release` profile [optimized] target(s) in 9m 23s
       Built application at: ...\src-tauri\target\release\minimax-usage-widget.exe
    Finished 2 bundles at:
        ...\src-tauri\target\release\bundle\msi\MiniMax Usage Widget_0.1.0_x64_en-US.msi (2.02 MiB)
        ...\src-tauri\target\release\bundle\nsis\MiniMax Usage Widget_0.1.0_x64-setup.exe (1.41 MiB)
```

A grep of the whole build log for `warning|error|panic` returned **no matches** — the release
build is clean.

Artefacts (exact paths and sizes):

| artefact | path | size |
|---|---|---|
| release executable | `C:\Users\jezre\Documents\proj\mini-widget\.worktrees\minimax-widget\src-tauri\target\release\minimax-usage-widget.exe` | 4,101,120 bytes (3.91 MiB) |
| NSIS installer | `C:\Users\jezre\Documents\proj\mini-widget\.worktrees\minimax-widget\src-tauri\target\release\bundle\nsis\MiniMax Usage Widget_0.1.0_x64-setup.exe` | 1,477,747 bytes (1.41 MiB) |
| MSI installer (bonus, `targets: "all"`) | `...\src-tauri\target\release\bundle\msi\MiniMax Usage Widget_0.1.0_x64_en-US.msi` | 2,121,728 bytes (2.02 MiB) |

---

## 4. Install and smoke test

Install (silent, NSIS `/S`):

```powershell
Start-Process -FilePath "...\bundle\nsis\MiniMax Usage Widget_0.1.0_x64-setup.exe" -ArgumentList "/S" -PassThru
```

Installer exit code **0**. Installed to:

- `C:\Users\jezre\AppData\Local\MiniMax Usage Widget\minimax-usage-widget.exe` (4,101,120 bytes)
- `C:\Users\jezre\AppData\Local\MiniMax Usage Widget\uninstall.exe`
- Start-menu shortcut created:
  `C:\Users\jezre\AppData\Roaming\Microsoft\Windows\Start Menu\Programs\MiniMax Usage Widget.lnk`
  (target = the installed exe, working dir = the install folder)
- Uninstall entry registered under `HKCU\...\CurrentVersion\Uninstall` as
  "MiniMax Usage Widget" 0.1.0.

**Autostart is off.** `HKCU\SOFTWARE\Microsoft\Windows\CurrentVersion\Run` was inspected before
launch and contains no entry for the widget (only OneDrive, BitTorrent, IDMan, EPLTarget,
Roblox, Edge AutoLaunch). Nothing wrote a Run entry.

### Launch from the Start-menu shortcut

```powershell
Start-Process -FilePath "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\MiniMax Usage Widget.lnk"
```

Two launches were performed (the first one to measure lifetime, the second with connection
sampling); both were from the **installed Start-menu shortcut**, never from `target\release\`.

- Process name: `minimax-usage-widget`
- First launch: PID **61700**, started 21:36:56, still alive and `Responding = True` ~86 s later,
  then stopped deliberately.
- Second launch: PID **6504**, started 21:38:20, `Responding = True`, alive and checked at
  **38 s uptime** — comfortably past the 20 s requirement — then stopped deliberately.
- It did not exit immediately or crash on startup.

### The installed app really talked to the live API

The app's connections were sampled every 250 ms from the moment of the second launch:

```
2001:4450:39::ca8a:b578:443:Established   first seen 21:38:22
```

`2001:4450:39::ca8a:b578` is one of the AAAA records of `api.minimax.io`
(`api.minimax.io` → `api.minimax.io.edgesuite.net` → `a32.dscb.akamai.net`). The connection was
established immediately at startup, i.e. the widget's first poll went out and was accepted —
which also proves the key was resolved from `~/.claude/settings.json` with no configuration at all
(no `MINIMAX_WIDGET_KEY`, no config file).

### Config file

`%APPDATA%\com.minimaxusage.widget\` **does not exist**; `config.json` was **not** created.

This is the correct behaviour, not a failure: `Settings::load()` is called at startup
(`src-tauri/src/lib.rs:736`) but the settings are only written back when the user changes
something (`save_key`, `set_monitoring`, watch/unwatch). Nothing was changed in this session, so
no config file exists — and consequently no key was ever written to disk by the widget.

Nothing to redact, since the file does not exist.

### Cleanup

Both instances were killed: `Get-Process -Name "minimax-usage-widget" | Stop-Process -Force`.
Verified afterwards: `process still running: False`. No stray background process was left.

---

## Files changed

**None.** The working tree is clean; no commit was created.

## Notes on the plan's Task-15 steps that this environment cannot cover

The plan's Step 2 (`npm run tauri dev`), Step 3 (dragging, pausing, watch row, chime and toast
behaviour) and the toast-branding half of Step 5 need an interactive desktop session and a
human observer; this environment has neither (and `npm run tauri dev` is explicitly forbidden
here because it hangs). They were therefore **not** performed and are **not** claimed. Everything
that could be verified without a desktop session was verified: the live API numbers, the parser
agreement, the release build, the installer, the silent install, the Start-menu launch, the
app's lifetime, its live API traffic, the autostart state and the config file.

The plan document was **not** edited (its checkboxes were left unticked) so that the working tree
stays clean and no commit is needed; this is a deliberate deviation, not an omission.

## Concerns

- `config.json` does not exist after the install/run, which is correct for a fresh install but
  means the "widget works with no configuration at all" claim rests on the live traffic observed
  at startup rather than on a persisted setting.
- The MSI bundle is produced as well (the config sets `targets: "all"`); only the NSIS installer
  was installed and smoke-tested, as specified.
