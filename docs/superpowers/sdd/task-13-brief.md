### Task 13: The watch row, the alarm state and the setup state

**Files:**
- Modify: `index.html`
- Modify: `src/main.ts`
- Modify: `src/style.css`

**Interfaces:**
- Consumes: the commands `watch_session`, `unwatch_session`, `ack_alarm`, `latest_session_id` from Task 10; the `WatchView` and `AlarmView` payloads.
- Produces: the five watch-row states and the setup form.

- [ ] **Step 1: Write the watch row markup**

`#watch-row` contains, in the `not_watched` state: a `#session-input` (text input), a `#watch-btn` ("Watch"), a `#latest-btn` ("Use latest"), and an `#unwatch-btn` (hidden). In the `watching` state: `<span id="watch-label">` showing `short_id · listening`, plus `#unwatch-btn` ("×"). In the `alarm` state: `<span id="watch-label">🔔 ALARM — N turns finished</span>` plus `#stop-alarm-btn` ("Stop"). In the `ended` state: `session ended` plus a `#watch-again-btn`. In the `not_found` state: `session not found` plus the input.

- [ ] **Step 2: Write the state machine in `src/main.ts`**

`renderWatch(view: WatchView, alarm: AlarmView | null)`:

- If `alarm` is not null → the alarm state wins over every other watch state, including `ended`. Show `🔔 ALARM — ${alarm.turns} turns finished`, the session label (`alarm.title ?? short_id`), and the **Stop** button.
- Else switch on `view.state`: `not_watched` → the input and the Watch button; `watching` → `short_id · listening` and the × button; `ended` → `session ended` and Watch again; `not_found` → `session not found` and the input.

Handlers:

- `#watch-btn` and `#watch-again-btn` → `invoke('watch_session', { sessionId: input.value.trim() })`. On `Err`, show the error message in the row (`session not found` / `not a session id`) and **leave any existing watch untouched**.
- `#latest-btn` → `invoke<string | null>('latest_session_id')` → fill `#session-input` with the value. It fills the field only; it does not arm the watcher.
- `#unwatch-btn` → `invoke('unwatch_session')`.
- `#stop-alarm-btn` → `invoke('ack_alarm')`.

- [ ] **Step 3: Write the setup state**

`#setup` is visible only when `state.has_key` is false. It contains a one-line hint ("Enter your MiniMax Token Plan key (sk-cp-…)"), `#key-input` with `type="password"`, and a `#save-key` button whose handler calls `invoke('save_key', { key })`. The input is never pre-filled with a stored key.

- [ ] **Step 4: Verify the build**

```bash
cd /c/Users/jezre/Documents/proj/mini-widget
npm run build
```

Expected: `dist/index.html` exists and `tsc` reports no errors.

- [ ] **Step 5: Commit**

```bash
git add index.html src/main.ts src/style.css
git commit -m "feat: add session watch row, alarm state and key setup"
```

---

