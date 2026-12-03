/**
 * The quota rows of the card, and the rules that decide how they are drawn.
 *
 * The module is free of side effects on purpose: it can be imported by a
 * test without running the widget.
 */

/** One usage window, as the backend reports it. */
export interface RowView {
  /** The window's label, `"5-hour"` or `"weekly"`. */
  label: string;
  /** Percentage of the window still available. */
  remaining_percent: number;
  /** Whether the window is used up. */
  exhausted: boolean;
  /** Milliseconds until the window resets. */
  resets_in_ms: number;
  /** Whether the window has rolled over already. */
  over: boolean;
}

/** The percentage actually drawn: an exhausted row is drawn as a 0 % red bar. */
export function effectivePercent(row: RowView): number {
  return row.exhausted ? 0 : row.remaining_percent;
}

/**
 * The colour of the bar: green while there is room, amber in the middle,
 * red when there is little left.
 */
export function barClass(percent: number): string {
  if (percent >= 50) return "green";
  if (percent >= 20) return "amber";
  return "red";
}
