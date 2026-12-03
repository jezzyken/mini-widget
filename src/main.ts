import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { formatDuration } from "./format";
import { barClass, effectivePercent, type RowView } from "./quota";
import { watchErrorAfter, watchRow, type AlarmView, type WatchView } from "./watch-row";

type Indicator = "live" | "paused" | "stale" | "no_data";

interface WidgetState {
  indicator: Indicator;
  interval: RowView | null;
  weekly: RowView | null;
  watch: WatchView;
  alarm: AlarmView | null;
  has_key: boolean;
  monitoring: boolean;
  error: string | null;
  key_source: string | null;
}

const INDICATOR_LABELS: Record<Indicator, string> = {
  live: "LIVE",
  paused: "PAUSED",
  stale: "STALE",
  no_data: "NO DATA",
};

/** The note that names the source of the API key in use. */
const ENV_KEY_NOTE = "using MINIMAX_WIDGET_KEY";

let current: WidgetState | null = null;
let receivedAt = Date.now();

const card = document.getElementById("card") as HTMLElement;
const indicatorEl = document.getElementById("indicator") as HTMLElement;
const indicatorLabel = document.getElementById("indicator-label") as HTMLElement;
const monitorToggle = document.getElementById("monitor-toggle") as HTMLButtonElement;
const hideWidgetBtn = document.getElementById("hide-widget") as HTMLButtonElement;
const statusEl = document.getElementById("status") as HTMLElement;
const keyNoteEl = document.getElementById("key-note") as HTMLElement;
const rowsEl = document.getElementById("rows") as HTMLElement;
const setupEl = document.getElementById("setup") as HTMLElement;
const keyInput = document.getElementById("key-input") as HTMLInputElement;
const keyErrorEl = document.getElementById("key-error") as HTMLElement;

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
const fillEls = new Map<string, HTMLElement>();

/** The last error the watch row shows, until the next watch attempt. */
let watchError: string | null = null;

/** Shows or hides a piece of the watch row. */
function setVisible(element: HTMLElement, visible: boolean): void {
  element.classList.toggle("is-hidden", !visible);
}

/** The message of a failed call, as text. */
function errorText(error: unknown): string {
  return typeof error === "string" ? error : String(error);
}

function remainingMs(row: RowView): number {
  return row.resets_in_ms - (Date.now() - receivedAt);
}

function renderRow(key: string, row: RowView): void {
  // The colour of the bar is the row's own percentage. A window that has
  // rolled over keeps the colour it had, but shows no fill: its number is
  // no longer true.
  const percent = effectivePercent(row);
  const fillPercent = row.over ? 0 : percent;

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
  fill.style.width = `${fillPercent}%`;
  bar.append(fill);

  const percentEl = document.createElement("span");
  percentEl.className = "row-percent";
  percentEl.textContent = `${percent}%`;
  if (row.over) {
    percentEl.textContent = "";
    rowEl.classList.add("resetting");
  }

  main.append(label, bar, percentEl);

  const countdown = document.createElement("div");
  countdown.className = "row-countdown";
  countdown.textContent =
    row.over || remainingMs(row) <= 0
      ? "resetting…"
      : `resets in ${formatDuration(remainingMs(row))}`;

  rowEl.append(main, countdown);
  rowsEl.append(rowEl);

  rowEls.set(key, rowEl);
  percentEls.set(key, percentEl);
  countdownEls.set(key, countdown);
  fillEls.set(key, fill);
}

function renderRows(state: WidgetState): void {
  rowsEl.replaceChildren();
  countdownEls.clear();
  percentEls.clear();
  rowEls.clear();
  fillEls.clear();

  if (state.interval) renderRow("interval", state.interval);
  if (state.weekly) renderRow("weekly", state.weekly);
}

/**
 * Renders the watch row.
 *
 * The rules live in `watch-row.ts`; this only puts what they decide on the
 * screen.
 */
function renderWatch(view: WatchView, alarm: AlarmView | null): void {
  const row = watchRow(view, alarm, watchError);

  watchRowEl.classList.toggle("alarming", row.alarming);

  watchLabelEl.textContent = row.label ?? "";
  watchSessionEl.textContent = row.session ?? "";
  watchErrorEl.textContent = row.error ?? "";
  setVisible(watchLabelEl, row.label !== null);
  setVisible(watchSessionEl, row.session !== null);
  setVisible(watchErrorEl, row.error !== null);

  setVisible(sessionInputEl, row.input);
  setVisible(watchBtnEl, row.buttons.includes("watch"));
  setVisible(watchAgainBtnEl, row.buttons.includes("watch_again"));
  setVisible(latestBtnEl, row.buttons.includes("latest"));
  setVisible(unwatchBtnEl, row.buttons.includes("unwatch"));
  setVisible(stopAlarmBtnEl, row.buttons.includes("stop_alarm"));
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

  // The card says why an attempt cannot be made: an empty session id is
  // refused here, before the backend is asked.
  watchError = watchErrorAfter({ type: "watch_attempted", sessionId });
  renderWatchRow();
  if (watchError) return;

  invoke<WidgetState>("watch_session", { sessionId })
    .then((state) => {
      // The watch was taken: the message of an earlier failure is gone.
      watchError = watchErrorAfter({ type: "watch_succeeded" });
      applyState(state);
    })
    .catch((error: unknown) => {
      watchError = watchErrorAfter({
        type: "watch_failed",
        message: errorText(error),
      });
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

  // The error is shown under the indicator. The window's title carries the
  // same text, so the failure is visible even when the card is hidden.
  statusEl.textContent = state.error ?? "";
  setVisible(statusEl, state.error !== null);

  // The source of the key is named, so that the environment variable does
  // not silently override the key the user saved.
  const note = state.key_source === "environment" ? ENV_KEY_NOTE : "";
  keyNoteEl.textContent = note;
  setVisible(keyNoteEl, note !== "");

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
    if (row.over || remaining <= 0) {
      // The window has rolled over: show "resetting…", no percentage and no
      // fill, because the number the bar carried is no longer true.
      countdown.textContent = "resetting…";
      const percentEl = percentEls.get(key);
      if (percentEl) percentEl.textContent = "";
      const fill = fillEls.get(key);
      if (fill) fill.style.width = "0%";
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

// The hide button sends the card to the tray. The app keeps running there:
// the tray brings the card back.
hideWidgetBtn.addEventListener("click", () => {
  invoke<WidgetState>("hide_widget")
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
      keyErrorEl.textContent = "";
      setVisible(keyErrorEl, false);
      applyState(state);

      // The card shows the usage of the key that was just saved, without
      // waiting for the next poll.
      invoke<WidgetState>("refresh_now")
        .then(applyState)
        .catch(() => undefined);
    })
    // `save_key` is the one command that fails with a message (a rejected
    // key); the failure is shown in the setup row, where the user is.
    .catch((error: unknown) => {
      keyErrorEl.textContent = errorText(error);
      setVisible(keyErrorEl, true);
    });
});

watchBtnEl.addEventListener("click", startWatch);
watchAgainBtnEl.addEventListener("click", startWatch);

latestBtnEl.addEventListener("click", () => {
  invoke<string | null>("latest_session_id")
    .then((sessionId) => {
      if (!sessionId) {
        // A machine without sessions is not a failure of the lookup.
        watchError = watchErrorAfter({ type: "latest_empty" });
        renderWatchRow();
        return;
      }
      // The field is filled in only: the watcher is not armed.
      sessionInputEl.value = sessionId;
    })
    .catch((error: unknown) => {
      // A failed call is not the same as "there is no session yet".
      watchError = watchErrorAfter({
        type: "latest_failed",
        message: errorText(error),
      });
      renderWatchRow();
    });
});

unwatchBtnEl.addEventListener("click", () => {
  invoke<WidgetState>("unwatch_session")
    .then((state) => {
      // The watch is gone, and so is the message of its last failure.
      watchError = watchErrorAfter({ type: "watch_removed" });
      applyState(state);
    })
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
  // Nothing is ringing: there is nothing to acknowledge, and the call would
  // cost a round trip on every click.
  if (!current?.alarm) return;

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
