//! The poll controller and the status indicator shown in the card's header.

use std::time::{Duration, Instant};

use serde::Serialize;

use crate::quota::QuotaWindow;

/// The status indicator in the card header.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Indicator {
    /// Monitoring is on and the last poll succeeded recently.
    Live,
    /// Monitoring is off.
    Paused,
    /// The last successful poll is older than [`STALE_AFTER`], or there is none.
    Stale,
    /// Monitoring is on but no quota has been fetched yet.
    NoData,
}

/// One usage window, ready to be rendered as a row in the card.
#[derive(Debug, Clone, Serialize)]
pub struct RowView {
    /// The window's label, `"5-hour"` or `"weekly"`.
    pub label: String,
    /// Percentage of the window still available.
    pub remaining_percent: u8,
    /// Whether the window is used up.
    pub exhausted: bool,
    /// Milliseconds until the window resets.
    pub resets_in_ms: i64,
}

/// How often a healthy poll runs.
pub const POLL_INTERVAL: Duration = Duration::from_secs(300);

/// How old the last successful poll may be before the indicator goes stale.
pub const STALE_AFTER: Duration = Duration::from_secs(600);

/// The delays a failing poll backs off through, in order.
pub const BACKOFF_LADDER: [Duration; 4] = [
    Duration::from_secs(300),
    Duration::from_secs(600),
    Duration::from_secs(1200),
    Duration::from_secs(1800),
];

/// Builds the row for a usage window, or `None` when the window does not
/// apply to the plan and must be hidden.
pub fn row_from_window(label: &str, window: &QuotaWindow) -> Option<RowView> {
    if !window.is_applicable() {
        return None;
    }

    Some(RowView {
        label: label.to_string(),
        remaining_percent: window.remaining_percent,
        exhausted: window.is_exhausted(),
        resets_in_ms: window.resets_in_ms,
    })
}

/// The indicator the header shows, given the monitoring flag, whether a quota
/// has been fetched, and when the last fetch succeeded.
pub fn compute_indicator(
    monitoring: bool,
    has_quota: bool,
    last_ok: Option<Instant>,
    now: Instant,
) -> Indicator {
    if !monitoring {
        return Indicator::Paused;
    }
    if !has_quota {
        return Indicator::NoData;
    }

    match last_ok {
        Some(at) if now.saturating_duration_since(at) < STALE_AFTER => Indicator::Live,
        _ => Indicator::Stale,
    }
}

/// Owns the polling cadence: whether polling is on, how long until the next
/// poll, and how many consecutive polls have failed.
#[derive(Debug, Clone)]
pub struct PollController {
    enabled: bool,
    next_delay: Duration,
    failures: u32,
}

impl PollController {
    /// A controller that polls at the base interval.
    pub fn new() -> Self {
        Self {
            enabled: true,
            next_delay: POLL_INTERVAL,
            failures: 0,
        }
    }

    /// Whether polling is on.
    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    /// Turns polling on or off. Turning it on resets the backoff ladder;
    /// turning it off leaves it alone.
    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
        if enabled {
            self.failures = 0;
            self.next_delay = POLL_INTERVAL;
        }
    }

    /// How long until the next poll.
    pub fn next_delay(&self) -> Duration {
        self.next_delay
    }

    /// How many consecutive polls have failed.
    pub fn failures(&self) -> u32 {
        self.failures
    }

    /// Records a successful poll, clearing the backoff ladder.
    pub fn record_success(&mut self) {
        self.failures = 0;
        self.next_delay = POLL_INTERVAL;
    }

    /// Records a failed poll and returns how long until the next one.
    ///
    /// A paused controller neither counts the failure nor moves the ladder.
    pub fn record_failure(&mut self) -> Duration {
        if !self.enabled {
            return self.next_delay;
        }

        self.failures += 1;
        self.next_delay = BACKOFF_LADDER[((self.failures - 1) as usize).min(3)];
        self.next_delay
    }
}

impl Default for PollController {
    fn default() -> Self {
        Self::new()
    }
}

/// The monitoring state the poll loop and the header read from.
#[derive(Debug, Clone)]
pub struct MonitorState {
    /// The polling cadence.
    pub controller: PollController,
    /// When the last poll succeeded.
    pub last_ok: Option<Instant>,
    /// The last error, if the last poll failed.
    pub last_error: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A window with the given status.
    fn window_with_status(status: i32) -> QuotaWindow {
        QuotaWindow {
            remaining_percent: 95,
            status,
            resets_in_ms: 13_807_397,
            end_time_ms: 1_796_186_282_136,
        }
    }

    /// A window with the given percentage and status.
    fn window_with(remaining_percent: u8, status: i32) -> QuotaWindow {
        QuotaWindow {
            remaining_percent,
            ..window_with_status(status)
        }
    }

    #[test]
    fn new_controller_is_enabled_at_base_interval() {
        let controller = PollController::new();

        assert!(controller.is_enabled());
        assert_eq!(controller.next_delay(), POLL_INTERVAL);
        assert_eq!(controller.failures(), 0);
    }

    #[test]
    fn backoff_ladder_advances() {
        let mut controller = PollController::new();

        assert_eq!(controller.record_failure(), BACKOFF_LADDER[0]);
        assert_eq!(controller.record_failure(), BACKOFF_LADDER[1]);
        assert_eq!(controller.record_failure(), BACKOFF_LADDER[2]);
        assert_eq!(controller.record_failure(), BACKOFF_LADDER[3]);
        assert_eq!(controller.record_failure(), BACKOFF_LADDER[3]);
    }

    #[test]
    fn success_resets_the_ladder() {
        let mut controller = PollController::new();

        controller.record_failure();
        controller.record_failure();
        controller.record_success();

        assert_eq!(controller.failures(), 0);
        assert_eq!(controller.next_delay(), POLL_INTERVAL);
    }

    #[test]
    fn paused_controller_does_not_move_the_ladder() {
        let mut controller = PollController::new();

        controller.set_enabled(false);
        let delay = controller.record_failure();

        assert_eq!(delay, POLL_INTERVAL);
        assert_eq!(controller.next_delay(), POLL_INTERVAL);
        assert_eq!(controller.failures(), 0);
    }

    #[test]
    fn resuming_resets_the_ladder() {
        let mut controller = PollController::new();

        controller.record_failure();
        controller.record_failure();
        controller.set_enabled(false);
        controller.set_enabled(true);

        assert_eq!(controller.next_delay(), POLL_INTERVAL);
        assert_eq!(controller.failures(), 0);
    }

    #[test]
    fn indicator_is_paused_when_monitoring_is_off() {
        let now = Instant::now();

        assert_eq!(
            compute_indicator(false, true, Some(now), now),
            Indicator::Paused
        );
    }

    #[test]
    fn indicator_is_no_data_without_a_quota() {
        let now = Instant::now();

        assert_eq!(compute_indicator(true, false, None, now), Indicator::NoData);
    }

    #[test]
    fn indicator_is_live_for_a_fresh_quota() {
        let now = Instant::now();

        assert_eq!(compute_indicator(true, true, Some(now), now), Indicator::Live);
    }

    #[test]
    fn indicator_is_stale_for_an_old_value() {
        let now = Instant::now();

        assert_eq!(
            compute_indicator(true, true, Some(now - STALE_AFTER), now),
            Indicator::Stale
        );
    }

    #[test]
    fn indicator_is_stale_after_a_failure() {
        let now = Instant::now();

        assert_eq!(compute_indicator(true, true, None, now), Indicator::Stale);
    }

    #[test]
    fn not_applicable_window_is_hidden() {
        assert!(row_from_window("5-hour", &window_with_status(3)).is_none());
    }

    #[test]
    fn exhausted_window_is_rendered_as_exhausted() {
        let row = row_from_window("5-hour", &window_with_status(2)).expect("row should exist");

        assert!(row.exhausted);
    }

    #[test]
    fn normal_window_carries_its_percentage() {
        let row = row_from_window("weekly", &window_with(97, 1)).expect("row should exist");

        assert_eq!(row.remaining_percent, 97);
        assert!(!row.exhausted);
    }
}
