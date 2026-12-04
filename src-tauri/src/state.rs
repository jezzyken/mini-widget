//! The poll controller, the status indicator shown in the card's header, and
//! the view types the frontend renders.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::Serialize;

use crate::alarm::{AlarmEpisode, AlarmGate};
use crate::key;
use crate::quota::{Quota, QuotaWindow};
use crate::session::{self, Tailer};
use crate::settings::Settings;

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
    ///
    /// This is display-only: the rollover is decided by the window's end
    /// time, not by this countdown.
    pub resets_in_ms: i64,
    /// Whether the window is over, whatever the countdown says.
    ///
    /// The end time the API reports is absolute, so it is the only honest
    /// answer to "has this window rolled over yet".
    pub over: bool,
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

/// How many consecutive polls must not find the transcript before the watch
/// is treated as ended.
///
/// A transcript that cannot be read for a moment is not a transcript that is
/// gone, so the watch survives a few misses before it gives up.
pub const MISSING_POLLS_BEFORE_ENDED: u32 = 3;

/// The current time in epoch milliseconds.
pub fn epoch_ms_now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|since| since.as_millis() as i64)
        .unwrap_or(0)
}

/// Takes the time that passed since the last successful poll off a row's
/// countdown.
///
/// The API reports the time until a window resets as of the last successful
/// poll, so the countdown is only true at that moment. Every emission
/// carries a remaining time that is relative to the moment it was emitted.
fn age_row(row: Option<RowView>, elapsed_ms: i64) -> Option<RowView> {
    row.map(|mut row| {
        row.resets_in_ms = row.resets_in_ms.saturating_sub(elapsed_ms);
        row
    })
}

/// Builds the row for a usage window, or `None` when the window does not
/// apply to the plan and must be hidden.
///
/// `now_ms` is the current time in epoch milliseconds: it decides whether
/// the window has already rolled over.
pub fn row_from_window(label: &str, window: &QuotaWindow, now_ms: i64) -> Option<RowView> {
    if !window.is_applicable() {
        return None;
    }

    Some(RowView {
        label: label.to_string(),
        remaining_percent: window.remaining_percent,
        exhausted: window.is_exhausted(),
        resets_in_ms: window.resets_in_ms,
        over: window.end_time_ms <= now_ms,
    })
}

/// The indicator the header shows, given the monitoring flag, whether a quota
/// has been fetched, when the last fetch succeeded, and whether the last
/// fetch failed.
///
/// A failed fetch leaves the last success where it was, so the staleness has
/// to come from the error itself rather than from a clock that was cleared.
pub fn compute_indicator(
    monitoring: bool,
    has_quota: bool,
    last_ok: Option<Instant>,
    failed: bool,
    now: Instant,
) -> Indicator {
    if !monitoring {
        return Indicator::Paused;
    }
    if failed {
        return Indicator::Stale;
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
    ///
    /// A failed poll leaves this where it was: the last success is the only
    /// honest anchor for the countdowns, and clearing it would make a
    /// failure look like fresh data.
    pub last_ok: Option<Instant>,
    /// The last error, if the last poll failed.
    pub last_error: Option<String>,
}

/// What the widget is watching.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum WatchState {
    /// No session is being watched.
    NotWatched,
    /// A session is being watched.
    Watching,
    /// The watched session finished a turn and the alarm is ringing.
    Alarm,
    /// The watched session ended.
    Ended,
    /// The watched session could not be found.
    NotFound,
}

/// The watched session, as the card shows it.
#[derive(Debug, Clone, Serialize)]
pub struct WatchView {
    /// What the widget is watching.
    pub state: WatchState,
    /// The first eight characters of the session id.
    pub short_id: Option<String>,
    /// The title of the watched session.
    pub title: Option<String>,
    /// How many turns have finished in the current alarm episode.
    pub turns: u32,
}

/// The ringing alarm, as the card shows it.
#[derive(Debug, Clone, Serialize)]
pub struct AlarmView {
    /// How many turns have finished in this episode.
    pub turns: u32,
    /// The title of the session that is ringing.
    pub title: Option<String>,
    /// The excerpt of the last turn that finished.
    pub excerpt: String,
}

/// The whole state of the widget, in one payload.
#[derive(Debug, Clone, Serialize)]
pub struct WidgetState {
    /// The status indicator in the card header.
    pub indicator: Indicator,
    /// The five-hour usage window.
    pub interval: Option<RowView>,
    /// The weekly usage window.
    pub weekly: Option<RowView>,
    /// The watched session.
    pub watch: WatchView,
    /// The ringing alarm, if there is one.
    pub alarm: Option<AlarmView>,
    /// Whether an API key is available.
    pub has_key: bool,
    /// Whether the widget is polling for usage.
    pub monitoring: bool,
    /// The last error, if anything went wrong.
    ///
    /// The card shows this under the indicator, and the window title shows
    /// the same text, so that the failure is visible even when the card is
    /// hidden behind other windows.
    pub error: Option<String>,
    /// Where the API key in use came from: `"environment"`, `"config"` or
    /// `"claude"`.
    ///
    /// The card names the source, so that the `MINIMAX_WIDGET_KEY`
    /// environment variable does not silently override a key the user saved.
    pub key_source: Option<String>,
}

/// The live state of the watched session.
pub struct WatchRuntime {
    /// What the widget is watching.
    pub state: WatchState,
    /// The id of the watched session.
    pub session_id: Option<String>,
    /// The tailer that follows the transcript.
    pub tailer: Option<Tailer>,
    /// The title of the watched session.
    pub title: Option<String>,
    /// Whether the alarm is armed for this session.
    ///
    /// The trigger and the row are independent: the row may say that the
    /// session ended while the trigger is still armed, and the trigger is
    /// what decides whether a completion rings.
    pub armed: bool,
    /// How many consecutive polls have not found the transcript.
    pub missing_polls: u32,
    /// The gate that holds a finished turn's answer until the session is
    /// idle.
    ///
    /// The gate belongs to the watched session, so a completion held for one
    /// session can never be released by another session's turn end.
    pub gate: AlarmGate,
}

impl WatchRuntime {
    /// A runtime that watches nothing.
    pub fn new() -> Self {
        Self {
            state: WatchState::NotWatched,
            session_id: None,
            tailer: None,
            title: None,
            armed: false,
            missing_polls: 0,
            gate: AlarmGate::default(),
        }
    }
}

/// Everything the app keeps in memory.
pub struct AppState {
    /// The API key, if one was found.
    pub key: Mutex<Option<String>>,
    /// Where the API key in use came from.
    pub key_source: Mutex<Option<key::Source>>,
    /// The persisted settings.
    pub settings: Mutex<Settings>,
    /// The last fetched quota.
    pub quota: Mutex<Option<Quota>>,
    /// The polling state.
    pub monitor: Mutex<MonitorState>,
    /// The watched session.
    pub watch: Mutex<WatchRuntime>,
    /// The alarm episode.
    pub alarm: Mutex<AlarmEpisode>,
    /// The instant the app started, and the epoch milliseconds at that
    /// moment.
    ///
    /// The countdown rows are compared against an absolute wall-clock
    /// deadline while the rest of the app works with [`Instant`], so the two
    /// have to be convertible into each other.
    anchor: (Instant, i64),
}

impl AppState {
    /// Builds the app state from the settings and the resolved key.
    ///
    /// The key is passed in rather than resolved here so that tests never
    /// read the user's real Claude settings.
    pub fn new(settings: Settings, resolution: key::Resolution) -> AppState {
        let mut controller = PollController::new();
        controller.set_enabled(settings.monitoring_enabled);

        AppState {
            key: Mutex::new(resolution.key),
            key_source: Mutex::new(resolution.source),
            settings: Mutex::new(settings),
            quota: Mutex::new(None),
            monitor: Mutex::new(MonitorState {
                controller,
                last_ok: None,
                last_error: None,
            }),
            watch: Mutex::new(WatchRuntime::new()),
            alarm: Mutex::new(AlarmEpisode::new()),
            anchor: (Instant::now(), epoch_ms_now()),
        }
    }

    /// Resolves the API key again and remembers it.
    ///
    /// The key is resolved per poll rather than once at startup, so that a
    /// key changed in the Claude settings file, or in the environment, is
    /// picked up without a restart. The source is resolved with it, so that
    /// the card can name it.
    pub fn resolve_key(&self) -> Option<String> {
        let env_key = key::env_key();
        let saved_key = self.settings.lock().unwrap().api_key.clone();
        let resolution = key::resolve_all(
            env_key.as_deref(),
            saved_key.as_deref(),
            &key::claude_settings_path(),
        );

        *self.key.lock().unwrap() = resolution.key.clone();
        *self.key_source.lock().unwrap() = resolution.source;

        resolution.key
    }

    /// The epoch milliseconds of the given instant.
    ///
    /// The instant may be before the anchor, in which case the difference
    /// saturates at zero.
    pub fn epoch_ms(&self, now: Instant) -> i64 {
        let (anchor_instant, anchor_ms) = self.anchor;
        anchor_ms + now.saturating_duration_since(anchor_instant).as_millis() as i64
    }

    /// Whether the watch is still armed on the given session.
    ///
    /// A session that was un-watched while its transcript was being read
    /// is no longer armed, even though the completions of that read were
    /// already collected.
    pub fn watch_is_armed(&self, session_id: Option<&str>) -> bool {
        let watch = self.watch.lock().unwrap();
        session_id.is_some() && watch.armed && watch.session_id.as_deref() == session_id
    }

    /// Fires the alarm for a turn that finished.
    ///
    /// `turns` is how many turns finished since the last release. The gate
    /// counts the turns it defers, so a turn that waited for the session to
    /// go idle is still counted when the alarm rings.
    ///
    /// The watch is re-checked while the alarm is locked, so that the alarm
    /// is never fired for a session that the user un-watched in the
    /// meantime: the completions of such a session are dropped instead.
    ///
    /// The alarm is locked first and the watch second. No other code takes
    /// the watch first and the alarm second, so the two cannot deadlock.
    pub fn fire_alarm(
        &self,
        session_id: Option<&str>,
        title: Option<String>,
        excerpt: String,
        turns: u32,
        now: Instant,
    ) -> bool {
        let mut alarm = self.alarm.lock().unwrap();

        if !self.watch_is_armed(session_id) {
            return false;
        }

        let fired = alarm.fire(title, excerpt, turns);
        if fired {
            // The chime that the watch loop plays is this episode's first
            // chime, so the thirty second grid starts here rather than with
            // the alarm loop's next tick.
            alarm.mark_chimed(now);
        }
        fired
    }

    /// Assembles the state the frontend renders.
    ///
    /// Every lock is taken on its own and released again before the next one
    /// is taken, so that the commands never have to reason about the order
    /// the locks are held in.
    pub fn build_view(&self, now: Instant) -> WidgetState {
        let (monitoring, last_ok, error) = {
            let monitor = self.monitor.lock().unwrap();
            (
                monitor.controller.is_enabled(),
                monitor.last_ok,
                monitor.last_error.clone(),
            )
        };

        // The API reports the time until a window resets as of the last
        // successful poll, and that snapshot is emitted again and again.
        // The time that passed since that poll is taken off the countdowns
        // here, so that the remaining time never jumps forward.
        let elapsed_ms = last_ok
            .map(|at| now.saturating_duration_since(at).as_millis() as i64)
            .unwrap_or(0);
        let now_ms = self.epoch_ms(now);

        let (has_quota, interval, weekly) = {
            let quota = self.quota.lock().unwrap();
            let interval = age_row(
                quota
                    .as_ref()
                    .and_then(|q| row_from_window("5-hour", &q.interval, now_ms)),
                elapsed_ms,
            );
            let weekly = age_row(
                quota
                    .as_ref()
                    .and_then(|q| row_from_window("weekly", &q.weekly, now_ms)),
                elapsed_ms,
            );
            (quota.is_some(), interval, weekly)
        };
        let indicator = compute_indicator(monitoring, has_quota, last_ok, error.is_some(), now);

        let (watch_state, short_id, title) = {
            let watch = self.watch.lock().unwrap();
            (
                watch.state,
                watch.session_id.as_deref().map(session::short_id),
                watch.title.clone(),
            )
        };

        let (ringing, turns, alarm_title, alarm_excerpt) = {
            let alarm = self.alarm.lock().unwrap();
            (
                alarm.is_ringing(),
                alarm.turns(),
                alarm.title().map(str::to_owned),
                alarm.excerpt().to_owned(),
            )
        };

        let (has_key, key_source) = {
            let key = self.key.lock().unwrap();
            let source = self.key_source.lock().unwrap();
            (
                key.is_some(),
                source.map(|source| source.as_str().to_string()),
            )
        };

        WidgetState {
            indicator,
            interval,
            weekly,
            watch: WatchView {
                // A ringing alarm outranks every other watch state.
                state: if ringing {
                    WatchState::Alarm
                } else {
                    watch_state
                },
                short_id,
                title,
                turns,
            },
            alarm: if ringing {
                Some(AlarmView {
                    turns,
                    title: alarm_title,
                    excerpt: alarm_excerpt,
                })
            } else {
                None
            },
            has_key,
            monitoring,
            error,
            key_source,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A window with the given status.
    ///
    /// The end time is far in the future, so the window is never over.
    fn window_with_status(status: i32) -> QuotaWindow {
        QuotaWindow {
            remaining_percent: 95,
            status,
            resets_in_ms: 13_807_397,
            end_time_ms: 4_102_444_800_000,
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
        assert_eq!(controller.failures(), 0);
        assert_eq!(BACKOFF_LADDER[0], POLL_INTERVAL);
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
        assert_eq!(controller.record_failure(), POLL_INTERVAL);
    }

    #[test]
    fn paused_controller_does_not_move_the_ladder() {
        let mut controller = PollController::new();

        controller.set_enabled(false);
        let delay = controller.record_failure();

        assert_eq!(delay, POLL_INTERVAL);
        assert_eq!(controller.failures(), 0);
    }

    #[test]
    fn resuming_resets_the_ladder() {
        let mut controller = PollController::new();

        controller.record_failure();
        controller.record_failure();
        controller.set_enabled(false);
        controller.set_enabled(true);

        // The ladder starts over: the first failure after the pause waits
        // the base interval again.
        assert_eq!(controller.failures(), 0);
        assert_eq!(controller.record_failure(), POLL_INTERVAL);
    }

    #[test]
    fn indicator_is_paused_when_monitoring_is_off() {
        let now = Instant::now();

        assert_eq!(
            compute_indicator(false, true, Some(now), false, now),
            Indicator::Paused
        );
    }

    #[test]
    fn indicator_is_no_data_without_a_quota() {
        let now = Instant::now();

        assert_eq!(
            compute_indicator(true, false, None, false, now),
            Indicator::NoData
        );
    }

    #[test]
    fn indicator_is_live_for_a_fresh_quota() {
        let now = Instant::now();

        assert_eq!(
            compute_indicator(true, true, Some(now), false, now),
            Indicator::Live
        );
    }

    #[test]
    fn indicator_is_stale_for_an_old_value() {
        let now = Instant::now();

        assert_eq!(
            compute_indicator(true, true, Some(now - STALE_AFTER), false, now),
            Indicator::Stale
        );
    }

    #[test]
    fn indicator_is_stale_after_a_failure() {
        let now = Instant::now();

        assert_eq!(
            compute_indicator(true, true, None, false, now),
            Indicator::Stale
        );
    }

    #[test]
    fn a_failed_poll_makes_the_indicator_stale_even_when_the_quota_is_fresh() {
        let now = Instant::now();

        assert_eq!(
            compute_indicator(true, true, Some(now), true, now),
            Indicator::Stale
        );
    }

    #[test]
    fn not_applicable_window_is_hidden() {
        assert!(row_from_window("5-hour", &window_with_status(3), 0).is_none());
    }

    #[test]
    fn exhausted_window_is_rendered_as_exhausted() {
        let row = row_from_window("5-hour", &window_with_status(2), 0).expect("row should exist");

        assert!(row.exhausted);
    }

    #[test]
    fn normal_window_carries_its_percentage() {
        let row = row_from_window("weekly", &window_with(97, 1), 0).expect("row should exist");

        assert_eq!(row.remaining_percent, 97);
        assert!(!row.exhausted);
    }

    #[test]
    fn a_window_whose_end_time_has_passed_is_over() {
        let mut window = window_with_status(1);
        window.end_time_ms = 1_000;

        let row = row_from_window("5-hour", &window, 2_000).expect("row should exist");

        assert!(row.over);
    }

    #[test]
    fn a_window_whose_end_time_is_still_ahead_is_not_over() {
        let mut window = window_with_status(1);
        window.end_time_ms = 2_000;

        let row = row_from_window("5-hour", &window, 1_000).expect("row should exist");

        assert!(!row.over);
    }

    /// A quota whose weekly window has the given status.
    fn quota_with_weekly_status(status: i32) -> Quota {
        Quota {
            model_name: "MiniMax-M2.1".to_string(),
            interval: window_with_status(1),
            weekly: window_with_status(status),
        }
    }

    /// An app state that never touches the user's real settings.
    fn app_with(settings: Settings, key: Option<&str>) -> AppState {
        AppState::new(
            settings,
            key::Resolution {
                key: key.map(str::to_string),
                source: None,
            },
        )
    }

    #[test]
    fn paused_indicator_wins_over_a_fresh_quota() {
        let now = Instant::now();
        let app = app_with(
            Settings {
                monitoring_enabled: false,
                ..Settings::default()
            },
            Some("sk-test"),
        );
        *app.quota.lock().unwrap() = Some(quota_with_weekly_status(1));
        app.monitor.lock().unwrap().last_ok = Some(now);

        assert_eq!(app.build_view(now).indicator, Indicator::Paused);
    }

    #[test]
    fn build_view_reports_both_quota_rows() {
        let app = app_with(Settings::default(), Some("sk-test"));
        *app.quota.lock().unwrap() = Some(quota_with_weekly_status(1));

        let view = app.build_view(Instant::now());

        let interval = view.interval.as_ref().expect("the interval row should exist");
        let weekly = view.weekly.as_ref().expect("the weekly row should exist");
        assert_eq!(interval.label, "5-hour");
        assert_eq!(weekly.label, "weekly");
        assert!(view.has_key);
    }

    #[test]
    fn build_view_omits_a_non_applicable_row() {
        let app = app_with(Settings::default(), Some("sk-test"));
        *app.quota.lock().unwrap() = Some(quota_with_weekly_status(3));

        let view = app.build_view(Instant::now());

        assert!(view.weekly.is_none());
        assert!(view.interval.is_some());
    }

    #[test]
    fn build_view_reports_the_short_id_and_turns() {
        let app = app_with(Settings::default(), Some("sk-test"));
        {
            let mut watch = app.watch.lock().unwrap();
            watch.session_id = Some("e7bf25f2-dc2b-494a-b1ce-329474f6c67a".to_string());
            watch.state = WatchState::Watching;
            watch.armed = true;
        }

        let view = app.build_view(Instant::now());

        assert_eq!(view.watch.short_id.as_deref(), Some("e7bf25f2"));
        assert_eq!(view.watch.state, WatchState::Watching);
        // The turn counter belongs to the alarm episode, which has not
        // counted any turns yet.
        assert_eq!(view.watch.turns, 0);
    }

    #[test]
    fn alarm_wins_over_the_watch_state() {
        let app = app_with(Settings::default(), Some("sk-test"));
        app.watch.lock().unwrap().state = WatchState::Ended;
        app.alarm.lock().unwrap().fire(
            Some("Fix the build".to_string()),
            "it compiles now".to_string(),
            1,
        );

        let view = app.build_view(Instant::now());

        assert_eq!(view.watch.state, WatchState::Alarm);
        let alarm = view.alarm.as_ref().expect("the alarm should be shown");
        assert_eq!(alarm.turns, 1);
        assert_eq!(alarm.title.as_deref(), Some("Fix the build"));
        assert_eq!(alarm.excerpt, "it compiles now");
        assert_eq!(view.watch.turns, 1);
    }

    #[test]
    fn no_alarm_is_shown_when_nothing_is_ringing() {
        let app = app_with(Settings::default(), Some("sk-test"));

        let view = app.build_view(Instant::now());

        assert!(view.alarm.is_none());
        assert_eq!(view.watch.state, WatchState::NotWatched);
    }

    #[test]
    fn watching_a_session_does_not_change_the_monitor() {
        let app = app_with(Settings::default(), Some("sk-test"));
        let before = {
            let monitor = app.monitor.lock().unwrap();
            (monitor.controller.is_enabled(), monitor.controller.failures())
        };

        app.watch.lock().unwrap().session_id = Some("e7bf25f2".to_string());

        let after = {
            let monitor = app.monitor.lock().unwrap();
            (monitor.controller.is_enabled(), monitor.controller.failures())
        };

        assert_eq!(before, after);
        assert!(after.0);
        assert!(app.build_view(Instant::now()).monitoring);

        // The watch was really taken: the view names the session.
        let view = app.build_view(Instant::now());
        assert_eq!(view.watch.short_id.as_deref(), Some("e7bf25f2"));
    }

    /// The watch is armed for one session only.
    ///
    /// A completion of a different session must not ring the alarm, even
    /// though the watch is armed.
    #[test]
    fn a_watch_is_not_armed_for_another_session() {
        let app = app_with(Settings::default(), Some("sk-test"));
        {
            let mut watch = app.watch.lock().unwrap();
            watch.session_id = Some("e7bf25f2".to_string());
            watch.state = WatchState::Watching;
            watch.armed = true;
        }

        assert!(app.watch_is_armed(Some("e7bf25f2")));
        assert!(!app.watch_is_armed(Some("aaaaaaaa-dc2b-494a-b1ce-329474f6c67a")));
        assert!(!app.watch_is_armed(None));
    }

    /// The view names where the key in use came from.
    #[test]
    fn the_view_names_the_source_of_the_key() {
        let app = AppState::new(
            Settings::default(),
            key::Resolution {
                key: Some("sk-cp-env".to_string()),
                source: Some(key::Source::Environment),
            },
        );

        let view = app.build_view(Instant::now());

        assert_eq!(view.key_source.as_deref(), Some("environment"));
        assert!(view.has_key);
    }

    #[test]
    fn the_countdown_is_relative_to_the_moment_of_the_emission() {
        let app = app_with(Settings::default(), Some("sk-test"));
        *app.quota.lock().unwrap() = Some(quota_with_weekly_status(1));

        let now = Instant::now();
        // The quota was fetched a minute ago, so its countdown is a minute
        // older than the one that is emitted now.
        app.monitor.lock().unwrap().last_ok = Some(now - Duration::from_secs(60));

        let view = app.build_view(now);

        let interval = view.interval.expect("the interval row should exist");
        let weekly = view.weekly.expect("the weekly row should exist");
        assert_eq!(interval.resets_in_ms, 13_807_397 - 60_000);
        assert_eq!(weekly.resets_in_ms, 13_807_397 - 60_000);
    }

    #[test]
    fn a_fresh_quota_keeps_its_countdown() {
        let app = app_with(Settings::default(), Some("sk-test"));
        *app.quota.lock().unwrap() = Some(quota_with_weekly_status(1));

        let now = Instant::now();
        app.monitor.lock().unwrap().last_ok = Some(now);

        let view = app.build_view(now);

        let interval = view.interval.expect("the interval row should exist");
        assert_eq!(interval.resets_in_ms, 13_807_397);
    }

    #[test]
    fn a_completion_of_the_watched_session_rings_the_alarm() {
        let app = app_with(Settings::default(), Some("sk-test"));
        {
            let mut watch = app.watch.lock().unwrap();
            watch.session_id = Some("e7bf25f2".to_string());
            watch.state = WatchState::Watching;
            watch.armed = true;
        }

        let fired = app.fire_alarm(
            Some("e7bf25f2"),
            Some("Fix the build".to_string()),
            "it compiles now".to_string(),
            1,
            Instant::now(),
        );

        assert!(fired);
        assert!(app.alarm.lock().unwrap().is_ringing());
    }

    /// The count of finished turns reaches the card: the view reports how
    /// many turns finished, not a constant.
    #[test]
    fn the_view_reports_the_number_of_turns_that_finished() {
        let app = app_with(Settings::default(), Some("sk-test"));
        {
            let mut watch = app.watch.lock().unwrap();
            watch.session_id = Some("e7bf25f2".to_string());
            watch.state = WatchState::Watching;
            watch.armed = true;
        }

        let fired = app.fire_alarm(
            Some("e7bf25f2"),
            Some("Fix the build".to_string()),
            "it compiles now".to_string(),
            3,
            Instant::now(),
        );

        assert!(fired);
        let view = app.build_view(Instant::now());
        let alarm = view.alarm.as_ref().expect("the alarm should be shown");
        assert_eq!(alarm.turns, 3, "the card reports the turns that finished");
    }

    /// A turn that finished before the user dismissed the alarm is still a
    /// finished turn: dismissing the alarm clears the episode, not the turn.
    #[test]
    fn a_deferred_turn_is_counted_in_the_next_episode() {
        let app = app_with(Settings::default(), Some("sk-test"));
        {
            let mut watch = app.watch.lock().unwrap();
            watch.session_id = Some("e7bf25f2".to_string());
            watch.state = WatchState::Watching;
            watch.armed = true;
        }

        // The alarm rings for an earlier turn.
        assert!(app.fire_alarm(
            Some("e7bf25f2"),
            Some("Fix the build".to_string()),
            "it compiles now".to_string(),
            1,
            Instant::now(),
        ));

        // A turn finishes while a background subagent is still running, so
        // the gate holds it back.
        app.watch.lock().unwrap().gate.hold("still working".to_string());

        // The user dismisses the alarm.
        app.alarm.lock().unwrap().acknowledge();
        assert_eq!(
            app.alarm.lock().unwrap().turns(),
            0,
            "the episode is empty again"
        );

        // The session goes idle and the held turn is released.
        let released = {
            let mut watch = app.watch.lock().unwrap();
            watch.gate.release(session::TurnEnd::Idle)
        };
        let (excerpt, turns) = released.expect("the held turn is released");
        assert_eq!(turns, 1, "the dismissal did not swallow the turn");

        // The next episode counts the turn that finished.
        assert!(app.fire_alarm(
            Some("e7bf25f2"),
            Some("Fix the build".to_string()),
            excerpt,
            turns,
            Instant::now(),
        ));

        let view = app.build_view(Instant::now());
        let alarm = view.alarm.as_ref().expect("the alarm should be shown");
        assert_eq!(
            alarm.turns, 1,
            "the deferred turn is counted in the next episode"
        );
    }

    #[test]
    fn a_completion_of_a_session_that_was_unwatched_does_not_ring_the_alarm() {
        let app = app_with(Settings::default(), Some("sk-test"));
        {
            let mut watch = app.watch.lock().unwrap();
            watch.session_id = Some("e7bf25f2".to_string());
            watch.state = WatchState::Watching;
            watch.armed = true;
        }

        // The user stops watching while the completions are collected.
        {
            let mut watch = app.watch.lock().unwrap();
            watch.session_id = None;
            watch.state = WatchState::NotWatched;
            watch.armed = false;
        }

        let fired = app.fire_alarm(
            Some("e7bf25f2"),
            Some("Fix the build".to_string()),
            "it compiles now".to_string(),
            1,
            Instant::now(),
        );

        assert!(!fired);
        assert!(!app.alarm.lock().unwrap().is_ringing());
    }

    #[test]
    fn a_completion_of_another_session_does_not_ring_the_alarm() {
        let app = app_with(Settings::default(), Some("sk-test"));
        {
            let mut watch = app.watch.lock().unwrap();
            watch.session_id = Some("e7bf25f2".to_string());
            watch.state = WatchState::Watching;
            watch.armed = true;
        }

        let fired = app.fire_alarm(
            Some("aaaaaaaa-dc2b-494a-b1ce-329474f6c67a"),
            Some("Fix the build".to_string()),
            "it compiles now".to_string(),
            1,
            Instant::now(),
        );

        assert!(!fired);
        assert!(!app.alarm.lock().unwrap().is_ringing());
    }

    #[test]
    fn a_watch_that_is_not_armed_does_not_ring_the_alarm() {
        let app = app_with(Settings::default(), Some("sk-test"));
        {
            let mut watch = app.watch.lock().unwrap();
            watch.session_id = Some("e7bf25f2".to_string());
            watch.state = WatchState::Ended;
            watch.armed = false;
        }

        assert!(!app.watch_is_armed(Some("e7bf25f2")));
        assert!(!app.fire_alarm(
            Some("e7bf25f2"),
            Some("Fix the build".to_string()),
            "it compiles now".to_string(),
            1,
            Instant::now(),
        ));
    }

    #[test]
    fn the_last_error_is_shown_in_the_view() {
        let app = app_with(Settings::default(), Some("sk-test"));
        app.monitor.lock().unwrap().last_error = Some("key rejected".to_string());

        let view = app.build_view(Instant::now());

        assert_eq!(view.error.as_deref(), Some("key rejected"));
    }

    #[test]
    fn the_cadence_constants_are_what_the_design_pins() {
        assert_eq!(POLL_INTERVAL, Duration::from_secs(300));
        assert_eq!(STALE_AFTER, Duration::from_secs(600));
        assert_eq!(
            BACKOFF_LADDER,
            [
                Duration::from_secs(300),
                Duration::from_secs(600),
                Duration::from_secs(1200),
                Duration::from_secs(1800),
            ]
        );
    }
}
