/**
 * The watch row's state machine.
 *
 * The row shows one of five states, and a ringing alarm outranks all of
 * them. The rules live here, free of side effects, so that they can be
 * asserted in a test.
 */

/** What the widget is watching. */
export type WatchState =
  | "not_watched"
  | "watching"
  | "alarm"
  | "ended"
  | "not_found";

/** The watched session, as the card shows it. */
export interface WatchView {
  /** What the widget is watching. */
  state: WatchState;
  /** The first eight characters of the session id. */
  short_id: string | null;
  /** The title of the watched session. */
  title: string | null;
  /** How many turns have finished in the current alarm episode. */
  turns: number;
}

/** The ringing alarm, as the card shows it. */
export interface AlarmView {
  /** How many turns have finished in this episode. */
  turns: number;
  /** The title of the session that is ringing. */
  title: string | null;
  /** The excerpt of the last turn that finished. */
  excerpt: string;
}

/** The buttons the watch row offers. */
export type WatchButton =
  | "watch"
  | "watch_again"
  | "latest"
  | "unwatch"
  | "stop_alarm";

/** What the watch row shows. */
export interface WatchRow {
  /** The label of the row, or `null` when there is none. */
  label: string | null;
  /** The session line, or `null` when there is none. */
  session: string | null;
  /** The message of a failed watch attempt, or `null`. */
  error: string | null;
  /** The buttons that are offered. */
  buttons: WatchButton[];
  /** Whether a session id can be typed in. */
  input: boolean;
  /** Whether the row pulses: the alarm is ringing. */
  alarming: boolean;
}

/**
 * What happened to the watch, as the row sees it.
 */
export type WatchEvent =
  | { type: "watch_attempted"; sessionId: string }
  | { type: "watch_succeeded" }
  | { type: "watch_failed"; message: string }
  | { type: "watch_removed" }
  | { type: "latest_failed"; message: string }
  | { type: "latest_empty" };

/**
 * The message of a failed watch attempt, without the session id the backend
 * puts into its messages.
 */
export function watchFailureText(message: string): string {
  if (message.includes("not a session id")) return "not a session id";
  if (message.includes("session not found")) return "session not found";
  return message;
}

/**
 * The message the row shows after an event.
 *
 * The message of a failed attempt does not outlive its cause: it is gone as
 * soon as the watch is taken, and as soon as the watch is removed. A failed
 * attempt to find the latest session is not the same as a machine without
 * sessions, and the row says which of the two it was.
 */
export function watchErrorAfter(event: WatchEvent): string | null {
  switch (event.type) {
    case "watch_attempted":
      // An empty session id is refused before the backend is asked.
      return event.sessionId.trim() ? null : "enter a session id first";
    case "watch_succeeded":
      return null;
    case "watch_failed":
      return watchFailureText(event.message);
    case "watch_removed":
      return null;
    case "latest_failed":
      return `could not look for the latest session: ${event.message}`;
    case "latest_empty":
      return "no session found";
  }
}

/**
 * The alarm's label, with the turn count agreeing in number.
 */
function finishedLabel(turns: number): string {
  return `🔔 ALARM — ${turns} ${turns === 1 ? "turn" : "turns"} finished`;
}

/**
 * Works out what the watch row shows.
 *
 * The alarm wins over every other watch state: while it rings the row shows
 * the alarm and the Stop button, whatever the watch itself is doing. The
 * error message of a failed watch attempt is shown next to it, so that a
 * failed attempt never hides the session that is still being watched.
 */
export function watchRow(
  view: WatchView,
  alarm: AlarmView | null,
  error: string | null,
): WatchRow {
  if (alarm) {
    return {
      label: finishedLabel(alarm.turns),
      session: alarm.title ?? view.short_id ?? "session",
      error,
      buttons: ["stop_alarm"],
      input: false,
      alarming: true,
    };
  }

  switch (view.state) {
    case "not_watched":
      return {
        label: null,
        session: null,
        error,
        buttons: ["watch", "latest"],
        input: true,
        alarming: false,
      };
    case "watching":
      return {
        label: `${view.short_id ?? "session"} · listening`,
        session: view.title,
        error,
        buttons: ["unwatch"],
        input: false,
        alarming: false,
      };
    case "ended":
      return {
        label: "session ended",
        session: null,
        error,
        buttons: ["watch_again"],
        input: true,
        alarming: false,
      };
    case "not_found":
      return {
        label: "session not found",
        session: null,
        error,
        buttons: ["watch", "latest"],
        input: true,
        alarming: false,
      };
    case "alarm":
      // The backend reports "alarm" only while the alarm rings, and then
      // the alarm payload is never null. This branch is the safety net, and
      // it looks like the real alarm: the session is named and the row
      // pulses.
      return {
        label: finishedLabel(view.turns),
        session: view.short_id ?? "session",
        error,
        buttons: ["stop_alarm"],
        input: false,
        alarming: true,
      };
  }
}
