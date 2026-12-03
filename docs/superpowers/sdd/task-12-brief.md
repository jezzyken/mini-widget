### Task 12: The card — quota rows, bars, countdowns and the status indicator

**Files:**
- Modify: `index.html`
- Modify: `src/main.ts`
- Modify: `src/style.css`

**Interfaces:**
- Consumes: the `"widget-state"` event and the `get_state` command from Task 10; `formatDuration` from Task 11.
- Produces: the rendered card. The frontend holds one `WidgetState` and the `Date.now()` at which it arrived, so the countdowns can tick locally.

- [ ] **Step 1: Write the DOM in `index.html`**

A single `#card` element containing, in order: a `.card-header` with the title, the `.indicator` (a dot plus a label), and the `#monitor-toggle` button; a `#rows` container; a `#watch-row` container; and a `#setup` form (a masked `#key-input` and a `#save-key` button) that is hidden unless there is no key.

`#card` carries `data-tauri-drag-region="deep"`. Tauri treats a bare attribute as "this element only" and `"deep"` as "this element and its subtree"; with `"deep"` the `<button>` and `<input>` descendants still block the drag, because Tauri's drag script refuses to start a drag from a clickable element.

- [ ] **Step 2: Write `src/style.css`**

`html` and `body` get `background: transparent; margin: 0; overflow: hidden;` — required for the transparent window. `#card` gets `width: 300px; height: 224px; box-sizing: border-box; padding: 10px 12px; border-radius: 12px; background: rgba(18,18,20,0.82); backdrop-filter: blur(18px); border: 1px solid rgba(255,255,255,0.08); color: #e8e8ea; font-family: system-ui, -apple-system, "Segoe UI", sans-serif; display: flex; flex-direction: column; gap: 6px;`.

Add `.card.dim { opacity: 0.55; }` for the not-live state, `.bar { height: 6px; border-radius: 3px; background: rgba(255,255,255,0.10); }` with `.bar > i { display: block; height: 100%; border-radius: 3px; }` and `.bar.green > i { background: #3fb950; }`, `.amber > i { background: #d29922; }`, `.red > i { background: #f85149; }`. The bar fill width is set inline as a percentage. Add `.indicator.live`, `.paused`, `.stale`, `.no_data` colour rules for the dot. Add a `@keyframes alarm-pulse` animation applied to `.watch-row.alarming`.

- [ ] **Step 3: Write `src/main.ts`**

Import `invoke` from `@tauri-apps/api/core` and `listen` from `@tauri-apps/api/event`, plus `formatDuration` from `./format`.

Define the TypeScript mirrors of the Rust view types:

```ts
type Indicator = 'live' | 'paused' | 'stale' | 'no_data'
type WatchState = 'not_watched' | 'watching' | 'alarm' | 'ended' | 'not_found'
interface RowView { label: string; remaining_percent: number; exhausted: boolean; resets_in_ms: number }
interface WatchView { state: WatchState; short_id: string | null; title: string | null; turns: number }
interface AlarmView { turns: number; title: string | null; excerpt: string }
interface WidgetState { indicator: Indicator; interval: RowView | null; weekly: RowView | null; watch: WatchView; alarm: AlarmView | null; has_key: boolean; monitoring: boolean }
```

Keep `let current: WidgetState | null` and `let receivedAt = Date.now()`. `render(state)` rebuilds the rows, the indicator, and the watch row. A quota row is drawn as: the label, a bar whose fill width is `remaining_percent` (or 0 when `exhausted`), the percentage text, and the countdown line `resets in <formatDuration(remaining)>`. The countdown is recomputed every second from `resets_in_ms - (Date.now() - receivedAt)`; when it reaches 0 the row shows `resetting…` with no percentage.

The bar colour is green at `remaining_percent >= 50`, amber from 20 to 49, and red below 20.

`#card` gets the `dim` class whenever `state.indicator !== 'live'`.

The `#monitor-toggle` button shows `⏸` when `state.monitoring` is true and `▶` otherwise, and its click handler calls `invoke('set_monitoring', { enabled: !state.monitoring })`.

The `#setup` form is shown only when `state.has_key` is false; saving calls `invoke('save_key', { key })` with the value of `#key-input`.

`listen<WidgetState>('widget-state', (event) => { current = event.payload; receivedAt = Date.now(); render(current) })` and an initial `invoke<WidgetState>('get_state')`.

A `setInterval` of 1000 ms re-renders only the countdown text, using the stored `current` and `receivedAt`.

**Acknowledgement.** Attach the acknowledgement to `mousedown`, not `click`: Tauri's drag script calls `e.stopImmediatePropagation()` on the document's `mousedown` listener and then starts a modal window drag, so the `mouseup` never reaches the page and a `click` event is never generated on a drag region. A `mousedown` listener on `#card` runs *before* the document's bubble-phase listener, so it always fires. So:

```ts
document.getElementById('card')!.addEventListener('mousedown', () => {
  invoke('ack_alarm')
})
```

- [ ] **Step 4: Verify the build**

```bash
cd /c/Users/jezre/Documents/proj/mini-widget
npm run build
```

Expected: `dist/index.html` exists and `tsc` reports no errors.

- [ ] **Step 5: Commit**

```bash
git add index.html src/main.ts src/style.css
git commit -m "feat: render the quota card with bars, countdowns and indicator"
```

---

