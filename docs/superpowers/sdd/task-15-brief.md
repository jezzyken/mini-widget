### Task 15: Build, verify against the console, and package the installer

**Files:**
- Modify: `docs/superpowers/plans/2026-12-02-minimax-usage-widget.md` (tick the boxes as you go, if you are tracking progress here)

**Interfaces:**
- Consumes: everything above.
- Produces: `src-tauri/target/release/bundle/nsis/*.exe` — an installed build in which the toast is branded as the widget.

- [ ] **Step 1: Run the whole test suite**

```bash
cd /c/Users/jezre/Documents/proj/mini-widget/src-tauri
"C:/Users/jezre/.cargo/bin/cargo.exe" test
cd /c/Users/jezre/Documents/proj/mini-widget
node --test src/*.test.ts
```

Expected: all Rust tests pass and `node --test` reports 5 passing tests.

- [ ] **Step 2: Run the app and check the numbers**

```bash
cd /c/Users/jezre/Documents/proj/mini-widget
npm run tauri dev
```

Compare the 5-hour and weekly percentages in the widget with `https://platform.minimax.io/console/usage`. They must match exactly.

- [ ] **Step 3: Verify the behaviours that have no unit test**

In the running app:

- Drag the widget by its body; the window moves and the card stays put. Restart the app — the position is remembered (`tauri-plugin-window-state`).
- Press ⏸. The indicator reads `PAUSED`, the card dims, the countdown keeps ticking, and no request is made (watch the console's network tab or the app's log). Press **Refresh now** — the numbers update but the indicator **stays** `PAUSED`.
- Paste the current session's id (from `/status`) into the watch row and press **Watch**. The row shows the session's `ai-title`. Press **Use latest** while a subagent transcript is the newest file on disk — it must fill a real uuid, not `agent-<hex>`.
- Finish a turn. The chime plays, the card shows the pulsing alarm state, and the chime repeats every 30 s. Click the card — the alarm stops. In `tauri dev` the toast is expected to be **absent**; the chime is not.
- Finish a second turn while the first alarm is still ringing — the count goes to 2, the 30-second cycle does not restart, and no second toast appears.
- Hide the widget from the tray, then finish a turn — the chime still plays, and showing the card from the tray acknowledges the alarm.
- Restart the app with a watch already configured — it re-arms silently and does not fire for turns that finished while the app was closed.

- [ ] **Step 4: Build the release bundle**

```bash
cd /c/Users/jezre/Documents/proj/mini-widget
npm run tauri build
```

Expected: `src-tauri/target/release/bundle/nsis/*.exe` exists.

- [ ] **Step 5: Install it and re-verify the toast**

Run the installer, launch the widget from the Start menu, and finish a turn. The toast now appears branded as **MiniMax Usage Widget**, not as "Windows PowerShell". Confirm the tray's "Start with Windows" checkbox reflects the real `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` state.

- [ ] **Step 6: Commit**

```bash
git add -A
git commit -m "chore: verify and package the widget installer"
```

---

## Notes for the executor

- **Commands.** `cargo` is at `C:\Users\jezre\.cargo\bin\cargo.exe`. The `PATH` entry was added at User scope, so a *new* shell finds `cargo`; this session's shell does not. Call the absolute path, or open a fresh terminal. Do **not** run `vcvars64.bat` — rustc finds `link.exe` through the registry on its own.
- **Never fabricate a result.** If a step's verification does not produce the expected output, say so and fix it rather than marking the step done.
- **Do not** add a `Co-Authored-By` trailer or any Claude/AI attribution to a commit message.
