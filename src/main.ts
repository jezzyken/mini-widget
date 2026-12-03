import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { formatDuration } from "./format";

type Indicator = "live" | "paused" | "stale" | "no_data";
type WatchState =
  | "not_watched"
  | "watching"
  | "alarm"
  | "ended"
  | "not_found";

interface RowView {
  label: string;
  remaining_percent: number;
  exhausted: boolean;
  resets_in_ms: number;
}

interface WatchView {
  state: WatchState;
  short_id: string | null;
  title: string | null;
  turns: number;
}

interface AlarmView {
  turns: number;
  title: string | null;
  excerpt: string;
}

interface WidgetState {
  indicator: Indicator;
  interval: RowView | null;
  weekly: RowView | null;
  watch: WatchView;
  alarm: AlarmView | null;
  has_key: boolean;
  monitoring: boolean;
}

const INDICATOR_LABELS: Record<Indicator, string> = {
  live: "LIVE",
  paused: "PAUSED",
  stale: "STALE",
  no_data: "NO DATA",
};

let current: WidgetState | null = null;
let receivedAt = Date.now();

const card = document.getElementById("card") as HTMLElement;
const indicatorEl = document.getElementById("indicator") as HTMLElement;
const indicatorLabel = document.getElementById("indicator-label") as HTMLElement;
const monitorToggle = document.getElementById("monitor-toggle") as HTMLButtonElement;
const rowsEl = document.getElementById("rows") as HTMLElement;
const setupEl = document.getElementById("setup") as HTMLElement;
const keyInput = document.getElementById("key-input") as HTMLInputElement;

const watchRowEl = document.getElementById("watch-row") as HTMLElement;
const watchLabelEl = document.getElementById("watch-label") as HTMLElement;
const watchSessionEl = document.getElementById("watch-session") as HTMLElement;
const watchErrorEl = document.getElementById("watch-error") as HTMLElement;
const sessionInputEl = document.getElementById("session-input") as HTMLInputElement;
const watchBtnEl = document.getElementById("watch-btn") as HTMLButtonElement;
const watchAgainBtnEl = document.getElementById("watch-again-btn") as HTMLButtonElement;
const latestBtnEl = document.getElementById("latest-btn") as HTMLButtonElement;
const unwatchBtnEl = document.getElementById("unwatch-btn") as HTMLButtonElement;
const stopAlarmBtnEl = document.getElementById("stop-alarm-btn") as HTMLButtonElement;

/** Live countdown elements, keyed by the row they belong to. */
const countdownEls = new Map<string, HTMLElement>();
const percentEls = new Map<string, HTMLElement>();
const rowEls = new Map<string, HTMLElement>();

/** The last error the watch row shows, until the next watch attempt. */
let watchError: string | null = null;

/** Shows or hides a piece of the watch row. */
function setVisible(element: HTMLElement, visible: boolean): void {
  element.classList.toggle("is-hidden", !visible);
}

/** The percentage actually drawn: an exhausted row is drawn as a 0 % red bar. */
function effectivePercent(row: RowView): number {
  return row.exhausted ? 0 : row.remaining_percent;
}

function barClass(percent: number): string {
  if (percent >= 50) return "green";
  if (percent >= 20) return "amber";
  return "red";
}

function remainingMs(row: RowView): number {
  return row.resets_in_ms - (Date.now() - receivedAt);
}

function renderRow(key: string, row: RowView): void {
  const percent = effectivePercent(row);
  const remaining = remainingMs(row);

  const rowEl = document.createElement("div");
  rowEl.className = "row";

  const main = document.createElement("div");
  main.className = "row-main";

  const label = document.createElement("span");
  label.className = "row-label";
  label.textContent = row.label;

  const bar = document.createElement("div");
  bar.className = `bar ${barClass(percent)}`;
  const fill = document.createElement("i");
  fill.style.width = `${percent}%`;
  bar.append(fill);

  const percentEl = document.createElement("span");
  percentEl.className = "row-percent";
  percentEl.textContent = `${percent}%`;
  if (remaining <= 0) {
    percentEl.textContent = "";
    rowEl.classList.add("resetting");
  }

  main.append(label, bar, percentEl);

  const countdown = document.createElement("div");
  countdown.className = "row-countdown";
  countdown.textContent =
    remaining <= 0 ? "resetting…" : `resets in ${formatDuration(remaining)}`;

  rowEl.append(main, countdown);
  rowsEl.append(rowEl);

  rowEls.set(key, rowEl);
  percentEls.set(key, percentEl);
  countdownEls.set(key, countdown);
}

function renderRows(state: WidgetState): void {
  rowsEl.replaceChildren();
  countdownEls.clear();
  percentEls.clear();
  rowEls.clear();

  if (state.interval) renderRow("interval", state.interval);
  if (state.weekly) renderRow("weekly", state.weekly);
}

/**
 * The reason of a failed watch attempt, without the session id the backend
 * puts into its messages.
 */
function watchErrorText(error: unknown): string {
  const message = typeof error === "string" ? error : String(error);
  if (message.includes("not a session id")) return "not a session id";
  if (message.includes("session not found")) return "session not found";
  return message;
}

/**
 * Renders the watch row.
 *
 * The alarm wins over every other watch state: while it rings the row shows
 * the alarm and the Stop button, whatever the watch itself is doing. The
 * error message of a failed watch attempt is shown next to it, so that a
 * failed attempt never hides the session that is still being watched.
 */
function renderWatch(view: WatchView, alarm: AlarmView | null): void {
  watchRowEl.classList.toggle("alarming", alarm !== null);

  setVisible(watchLabelEl, false);
  setVisible(watchSessionEl, false);
  setVisible(sessionInputEl, false);
  setVisible(watchBtnEl, false);
  setVisible(watchAgainBtnEl, false);
  setVisible(latestBtnEl, false);
  setVisible(unwatchBtnEl, false);
  setVisible(stopAlarmBtnEl, false);
  setVisible(watchErrorEl, false);

  if (alarm) {
    watchLabelEl.textContent = `🔔 ALARM — ${alarm.turns} turns finished`;
    watchSessionEl.textContent = alarm.title ?? view.short_id ?? "session";
    setVisible(watchLabelEl, true);
    setVisible(watchSessionEl, true);
    setVisible(stopAlarmBtnEl, true);
  } else {
    switch (view.state) {
      case "not_watched":
        setVisible(sessionInputEl, true);
        setVisible(watchBtnEl, true);
        setVisible(latestBtnEl, true);
        break;
      case "watching":
        watchLabelEl.textContent = `${view.short_id ?? "session"} · listening`;
        setVisible(watchLabelEl, true);
        if (view.title) {
          watchSessionEl.textContent = view.title;
          setVisible(watchSessionEl, true);
        }
        setVisible(unwatchBtnEl, true);
        break;
      case "ended":
        watchLabelEl.textContent = "session ended";
        setVisible(watchLabelEl, true);
        setVisible(sessionInputEl, true);
        setVisible(watchAgainBtnEl, true);
        break;
      case "not_found":
        watchLabelEl.textContent = "session not found";
        setVisible(watchLabelEl, true);
        setVisible(sessionInputEl, true);
        setVisible(watchBtnEl, true);
        setVisible(latestBtnEl, true);
        break;
      case "alarm":
        // The backend reports "alarm" only while the alarm rings, and then
        // the alarm payload is never null. This branch is a safety net.
        watchLabelEl.textContent = `🔔 ALARM — ${view.turns} turns finished`;
        setVisible(watchLabelEl, true);
        setVisible(stopAlarmBtnEl, true);
        break;
    }
  }

  if (watchError) {
    watchErrorEl.textContent = watchError;
    setVisible(watchErrorEl, true);
  }
}

/**
 * Renders the watch row from the state that was received last.
 */
function renderWatchRow(): void {
  const view: WatchView = current?.watch ?? {
    state: "not_watched",
    short_id: null,
    title: null,
    turns: 0,
  };
  renderWatch(view, current?.alarm ?? null);
}

/**
 * Arms the watcher for the session id in the input field.
 *
 * The backend resolves the transcript before it arms the watcher, so a
 * failed attempt leaves the session that is being watched untouched: only
 * the message of the failure is shown in the row.
 */
function startWatch(): void {
  const sessionId = sessionInputEl.value.trim();
  watchError = null;
  renderWatchRow();

  invoke<WidgetState>("watch_session", { sessionId })
    .then(applyState)
    .catch((error: unknown) => {
      watchError = watchErrorText(error);
      renderWatchRow();
    });
}

function render(state: WidgetState): void {
  card.classList.toggle("dim", state.indicator !== "live");

  indicatorEl.className = `indicator ${state.indicator}`;
  indicatorLabel.textContent = INDICATOR_LABELS[state.indicator];

  monitorToggle.textContent = state.monitoring ? "⏸" : "▶";
  monitorToggle.title = state.monitoring ? "Pause monitoring" : "Resume monitoring";

  setupEl.style.display = state.has_key ? "none" : "flex";

  renderRows(state);
  renderWatch(state.watch, state.alarm);
}

/** Tick every second: recompute the countdowns from `receivedAt`. */
function tick(): void {
  if (!current) return;

  const rows: Array<[string, RowView]> = [];
  if (current.interval) rows.push(["interval", current.interval]);
  if (current.weekly) rows.push(["weekly", current.weekly]);

  for (const [key, row] of rows) {
    const countdown = countdownEls.get(key);
    if (!countdown) continue;

    const remaining = remainingMs(row);
    if (remaining <= 0) {
      // The window has rolled over: show "resetting…" and no percentage.
      countdown.textContent = "resetting…";
      const percentEl = percentEls.get(key);
      if (percentEl) percentEl.textContent = "";
      rowEls.get(key)?.classList.add("resetting");
    } else {
      countdown.textContent = `resets in ${formatDuration(remaining)}`;
    }
  }
}

function applyState(state: WidgetState): void {
  if (!state || typeof state !== "object" || !("indicator" in state)) return;
  current = state;
  receivedAt = Date.now();
  render(state);
}

monitorToggle.addEventListener("click", () => {
  const enabled = !(current?.monitoring ?? false);
  invoke<WidgetState>("set_monitoring", { enabled })
    .then(applyState)
    .catch(() => undefined);
});

setupEl.addEventListener("submit", (event) => {
  event.preventDefault();
  const key = keyInput.value;
  invoke<WidgetState>("save_key", { key })
    .then((state) => {
      // The key is never shown again: the field is emptied as soon as the
      // key has been stored.
      keyInput.value = "";
      applyState(state);
    })
    // `save_key` is the one command that fails with a message (a rejected
    // key); the other two always succeed. The error is logged rather than
    // swallowed so a failed save is not silent.
    .catch((error: unknown) => console.error("save_key failed", error));
});

watchBtnEl.addEventListener("click", startWatch);
watchAgainBtnEl.addEventListener("click", startWatch);

latestBtnEl.addEventListener("click", () => {
  invoke<string | null>("latest_session_id")
    .then((sessionId) => {
      if (!sessionId) {
        watchError = "no session found";
        renderWatchRow();
        return;
      }
      // The field is filled in only: the watcher is not armed.
      sessionInputEl.value = sessionId;
    })
    .catch(() => undefined);
});

unwatchBtnEl.addEventListener("click", () => {
  invoke<WidgetState>("unwatch_session")
    .then(applyState)
    .catch(() => undefined);
});

stopAlarmBtnEl.addEventListener("click", () => {
  invoke<WidgetState>("ack_alarm")
    .then(applyState)
    .catch(() => undefined);
});

// Acknowledgement is bound to `mousedown`: Tauri's drag script calls
// `stopImmediatePropagation()` on the document's `mousedown` listener and then
// starts a modal drag, so `mouseup` never reaches the page and no `click` is
// ever generated on a drag region. A `mousedown` listener on `#card` runs
// before the document's bubble-phase listener, so it always fires.
card.addEventListener("mousedown", () => {
  invoke<WidgetState>("ack_alarm")
    .then(applyState)
    .catch(() => undefined);
});

listen<WidgetState>("widget-state", (event) => {
  applyState(event.payload);
}).catch(() => undefined);

invoke<WidgetState>("get_state")
  .then(applyState)
  .catch(() => undefined);

setInterval(tick, 1000);
