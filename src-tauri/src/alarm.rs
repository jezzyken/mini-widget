//! The alarm: a synthesised chime, a Windows toast, and the state machine
//! that decides when a new episode starts, when the chime repeats, and when
//! the user has seen it.
//!
//! The chime is generated rather than shipped as a sound file so the widget
//! stays a single self-contained binary. The toast carries the agent's
//! answer, so the user can look away from the terminal and still know that
//! the turn is over.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use crate::session::TurnEnd;

/// How long the alarm waits before chiming again.
pub const REPEAT_INTERVAL: Duration = Duration::from_secs(30);

/// The sample rate of the synthesised chime, in hertz.
pub const CHIME_SAMPLE_RATE: u32 = 44100;

/// The frequencies of the three notes of the chime, in hertz.
pub const CHIME_FREQUENCIES: [u32; 3] = [880, 1108, 1318];

/// The length of one note of the chime, in milliseconds.
pub const CHIME_NOTE_MS: u32 = 120;

/// The silence that separates two notes, in milliseconds.
///
/// The silence is carved out of the note it follows rather than appended to
/// the chime, so the whole chime is three notes long and no more.
const GAP_MS: u32 = 6;

/// The attack of the note envelope, in milliseconds.
const ATTACK_MS: u32 = 8;

/// The release of the note envelope, in milliseconds.
const RELEASE_MS: u32 = 40;

/// The peak amplitude of the chime, as a fraction of the 16-bit range.
///
/// The sum of the three notes is never louder than this, so the samples
/// cannot clip.
const AMPLITUDE: f64 = 0.5;

/// The application id the toast is branded with.
const APP_ID: &str = "com.minimaxusage.widget";

/// Whether the application id has already been set for this process.
///
/// Setting it is a one-off side effect of the process, not of the widget.
static APP_ID_SET: AtomicBool = AtomicBool::new(false);

/// The number of samples of one note.
fn note_samples() -> usize {
    CHIME_NOTE_MS as usize * CHIME_SAMPLE_RATE as usize / 1000
}

/// The number of silent samples that follow a note.
fn gap_samples() -> usize {
    GAP_MS as usize * CHIME_SAMPLE_RATE as usize / 1000
}

/// Synthesises the alarm chime as a 16-bit mono PCM WAV file.
///
/// The file is a standard 44-byte RIFF/WAVE header followed by the samples:
/// one channel, 44 100 hertz, 88 200 bytes per second, two bytes per frame.
/// Each of the three notes is a sine wave with an envelope that fades in over
/// the first [`ATTACK_MS`] milliseconds and fades out over the last
/// [`RELEASE_MS`] milliseconds.
///
/// The silence between two notes comes *out of* the note that precedes it:
/// one note is [`CHIME_NOTE_MS`] milliseconds long in total, of which the
/// last [`GAP_MS`] are silent. The three notes therefore last exactly
/// `3 * 120 ms` — 15 876 samples — and the chime has no trailing silence
/// beyond the notes themselves.
pub fn synthesise_chime() -> Vec<u8> {
    let tone_samples = note_samples() - gap_samples();
    let mut samples: Vec<i16> = Vec::with_capacity(CHIME_FREQUENCIES.len() * note_samples());

    for frequency in CHIME_FREQUENCIES {
        for index in 0..tone_samples {
            let phase = 2.0
                * std::f64::consts::PI
                * frequency as f64
                * index as f64
                / CHIME_SAMPLE_RATE as f64;
            samples.push((phase.sin() * AMPLITUDE * envelope(index, tone_samples) * i16::MAX as f64)
                as i16);
        }
        // The gap is the tail of the note, not an extra: the note lasts
        // CHIME_NOTE_MS milliseconds either way.
        samples.extend(std::iter::repeat_n(0i16, gap_samples()));
    }

    let mut wav = wav_header(samples.len());
    wav.extend(samples.iter().flat_map(|sample| sample.to_le_bytes()));
    wav
}

/// The amplitude envelope of one note, in the range 0.0 to 1.0.
///
/// The envelope ramps up over the first [`ATTACK_MS`] milliseconds and ramps
/// down over the last [`RELEASE_MS`] milliseconds of the tone.
fn envelope(index: usize, tone_samples: usize) -> f64 {
    let attack = ATTACK_MS as usize * CHIME_SAMPLE_RATE as usize / 1000;
    let release = RELEASE_MS as usize * CHIME_SAMPLE_RATE as usize / 1000;

    if index < attack {
        index as f64 / attack as f64
    } else if index >= tone_samples - release {
        (tone_samples - index) as f64 / release as f64
    } else {
        1.0
    }
}

/// Builds the 44-byte RIFF/WAVE header of a 16-bit mono PCM file.
fn wav_header(sample_count: usize) -> Vec<u8> {
    let data_size = (sample_count * 2) as u32;

    let mut header = Vec::with_capacity(44);
    header.extend_from_slice(b"RIFF");
    header.extend_from_slice(&(36 + data_size).to_le_bytes());
    header.extend_from_slice(b"WAVE");
    header.extend_from_slice(b"fmt ");
    header.extend_from_slice(&16u32.to_le_bytes());
    // The PCM format tag.
    header.extend_from_slice(&1u16.to_le_bytes());
    // One channel.
    header.extend_from_slice(&1u16.to_le_bytes());
    header.extend_from_slice(&CHIME_SAMPLE_RATE.to_le_bytes());
    header.extend_from_slice(&(CHIME_SAMPLE_RATE * 2).to_le_bytes());
    // The frame size: one channel of 16-bit samples.
    header.extend_from_slice(&2u16.to_le_bytes());
    header.extend_from_slice(&16u16.to_le_bytes());
    header.extend_from_slice(b"data");
    header.extend_from_slice(&data_size.to_le_bytes());
    header
}

/// The path the chime is written to: `%TEMP%\minimax-widget-chime.wav`.
pub fn chime_path() -> PathBuf {
    std::env::temp_dir().join("minimax-widget-chime.wav")
}

/// Writes the synthesised chime to `path`.
pub fn write_chime(path: &Path) -> Result<(), String> {
    std::fs::write(path, synthesise_chime())
        .map_err(|error| format!("failed to write {}: {error}", path.display()))
}

/// Plays the WAV file at `path` without blocking the caller.
///
/// The file is rewritten and the play is retried once when the first attempt
/// fails: a chime that a temp-directory cleanup took away must not silence
/// the alarm.
pub fn play_chime(path: &Path) -> Result<(), String> {
    match play_sound(path) {
        Ok(()) => Ok(()),
        Err(first) => {
            write_chime(path).map_err(|error| {
                format!("{first}, and the chime could not be rewritten: {error}")
            })?;
            play_sound(path).map_err(|second| format!("{first}; {second}"))
        }
    }
}

/// Plays the WAV file at `path` once, without blocking the caller.
///
/// The two flags that matter are `SND_NODEFAULT`, which keeps a missing file
/// silent instead of falling back to the system beep, and `SND_NOSTOP`, which
/// leaves the sound that is already playing alone: the widget never cuts off
/// the music the user is listening to.
///
/// There is no `PlaySoundEx` in Windows: `winmm.dll` exports `PlaySoundW` and
/// `PlaySoundA`, and nothing else for this job. The flags above are what the
/// function is called for.
fn play_sound(path: &Path) -> Result<(), String> {
    use windows::core::PCWSTR;
    use windows::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_FILENAME, SND_NODEFAULT, SND_NOSTOP};

    let wide: Vec<u16> = path
        .to_string_lossy()
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();

    let flags = SND_FILENAME | SND_ASYNC | SND_NODEFAULT | SND_NOSTOP;

    let played = unsafe { PlaySoundW(PCWSTR(wide.as_ptr()), None, flags) };

    if !played.as_bool() {
        return Err(format!("PlaySoundW failed for {}", path.display()));
    }
    Ok(())
}

/// Brands this process with the widget's application id.
///
/// Without it, `notify-rust` falls back to the PowerShell application id and
/// the toast is branded "Windows PowerShell". The call is idempotent and
/// happens at most once per process; its error is reported rather than
/// swallowed, because a failure here is the difference between a toast and no
/// toast at all.
pub fn ensure_app_id() -> Result<(), String> {
    use windows::core::PCWSTR;
    use windows::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID;

    if APP_ID_SET.load(Ordering::Acquire) {
        return Ok(());
    }

    let wide: Vec<u16> = APP_ID.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe { SetCurrentProcessExplicitAppUserModelID(PCWSTR(wide.as_ptr())) }
        .map_err(|error| format!("failed to set the application id: {error}"))?;

    APP_ID_SET.store(true, Ordering::Release);
    Ok(())
}

/// Shows a Windows toast with `title` and `body`.
///
/// The toast is branded with the widget's application id; see
/// [`ensure_app_id`].
pub fn show_toast(title: &str, body: &str) -> Result<(), String> {
    ensure_app_id()?;

    notify_rust::Notification::new()
        .app_id(APP_ID)
        .summary(title)
        .body(body)
        .show()
        .map_err(|error| format!("failed to show the toast: {error}"))?;

    Ok(())
}

/// A stretch of agent turns that the user has not acknowledged yet.
///
/// An episode starts when the agent finishes a turn while no episode is
/// ringing, and it ends when the user acknowledges it. While it rings, the
/// chime repeats every [`REPEAT_INTERVAL`] and every further turn is counted
/// but does not restart the interval: the user is not being chased away by
/// the first turn, but the alarm does not go quiet while the agent keeps
/// working either.
pub struct AlarmEpisode {
    /// How many turns have finished since the episode started.
    turns: u32,
    /// Whether the alarm is ringing.
    ringing: bool,
    /// When the chime last played.
    last_chime: Option<Instant>,
    /// The title of the session that is ringing.
    title: Option<String>,
    /// The excerpt of the last turn that finished.
    excerpt: String,
}

impl AlarmEpisode {
    /// Creates an episode that is not ringing.
    pub fn new() -> Self {
        AlarmEpisode {
            turns: 0,
            ringing: false,
            last_chime: None,
            title: None,
            excerpt: String::new(),
        }
    }

    /// Whether the alarm is ringing.
    pub fn is_ringing(&self) -> bool {
        self.ringing
    }

    /// How many turns have finished since the episode started.
    pub fn turns(&self) -> u32 {
        self.turns
    }

    /// The title of the session that is ringing.
    pub fn title(&self) -> Option<&str> {
        self.title.as_deref()
    }

    /// The excerpt of the last turn that finished.
    pub fn excerpt(&self) -> &str {
        &self.excerpt
    }

    /// Records that a turn — or a batch of turns — has finished.
    ///
    /// `turns` is how many turns finished since the last release: the gate
    /// counts the turns it defers, so a completion that waited for the
    /// session to go idle is still counted when the alarm finally rings.
    ///
    /// Returns `true` when the episode starts, which is the moment the toast
    /// is shown. A turn that finishes while the episode is already ringing
    /// only bumps the turn count: it leaves the chime interval alone, so the
    /// thirty-second grid is not pushed out by every new turn.
    pub fn fire(&mut self, title: Option<String>, excerpt: String, turns: u32) -> bool {
        // A release always implies at least one finished turn, but the count
        // is guarded anyway: an alarm that says "0 turns finished" is a lie.
        let turns = turns.max(1);

        self.title = title;
        self.excerpt = excerpt;

        if self.ringing {
            self.turns += turns;
            return false;
        }

        self.ringing = true;
        self.turns = turns;
        self.last_chime = None;
        true
    }

    /// Whether the chime is due at `now`.
    ///
    /// The chime is due when the alarm is ringing and either it has never
    /// played, or [`REPEAT_INTERVAL`] has passed since it last played.
    pub fn due(&self, now: Instant) -> bool {
        if !self.ringing {
            return false;
        }

        match self.last_chime {
            Some(last) => now.saturating_duration_since(last) >= REPEAT_INTERVAL,
            None => true,
        }
    }

    /// Records that the chime played at `now`.
    pub fn mark_chimed(&mut self, now: Instant) {
        self.last_chime = Some(now);
    }

    /// Ends the episode: the alarm stops ringing and everything about it is
    /// forgotten.
    pub fn acknowledge(&mut self) {
        self.ringing = false;
        self.turns = 0;
        self.last_chime = None;
        self.title = None;
        self.excerpt.clear();
    }
}

impl Default for AlarmEpisode {
    fn default() -> Self {
        AlarmEpisode::new()
    }
}

/// Holds a finished turn's answer until the session is known to be idle.
///
/// A turn that ends while a background subagent is still running is not the
/// end of the session: the answer is remembered here and released only when
/// a turn end reports that nothing is pending.
///
/// The gate counts the turns it defers as well as keeping the latest answer.
/// The alarm's turn count is the count of turns that finished, so a turn that
/// waited for the session to go idle must still be counted when the alarm
/// finally rings.
#[derive(Debug, Default)]
pub struct AlarmGate {
    /// The answer that is waiting for the session to go idle, together with
    /// the number of turns that finished since the gate was last drained.
    ///
    /// The two live in one value, so they cannot come apart: a gate that
    /// holds an answer always holds the count of the turns that produced it,
    /// and a release hands over both or neither.
    held: Option<Held>,
}

/// A held answer and the count of the turns that finished while it waited.
#[derive(Debug)]
struct Held {
    /// The answer that is waiting for the session to go idle.
    excerpt: String,
    /// How many turns have finished since the gate was last drained.
    ///
    /// A held answer always counts at least one turn: it is the answer to a
    /// turn that finished.
    turns: u32,
}

impl AlarmGate {
    /// Remembers an answer, replacing any earlier held one.
    ///
    /// The last answer of a session is the one the user is waiting for, so a
    /// newer answer takes the place of an older one. The turn is counted as
    /// it is held: a deferral must not lose a turn.
    pub fn hold(&mut self, excerpt: String) {
        match &mut self.held {
            Some(held) => {
                held.turns += 1;
                held.excerpt = excerpt;
            }
            None => {
                self.held = Some(Held {
                    excerpt,
                    turns: 1,
                });
            }
        }
    }

    /// Releases the held answer when the turn end says the session is idle.
    ///
    /// The released answer comes with the number of turns that finished since
    /// the last release, so that the alarm counts every turn that finished —
    /// the deferred ones included.
    ///
    /// A turn end that still has subagents running keeps holding: the answer
    /// and the count wait for the turn end that finds nothing pending.
    pub fn release(&mut self, end: TurnEnd) -> Option<(String, u32)> {
        match end {
            TurnEnd::Idle => {
                // The answer and the count are one value: the gate hands
                // over both, or neither.
                let held = self.held.take()?;
                Some((held.excerpt, held.turns))
            }
            TurnEnd::SubagentsPending(_) => None,
        }
    }

    /// The answer that is being held, if any.
    pub fn held(&self) -> Option<&str> {
        self.held.as_ref().map(|held| held.excerpt.as_str())
    }

    /// How many turns have finished since the gate was last drained.
    pub fn turns(&self) -> u32 {
        self.held.as_ref().map_or(0, |held| held.turns)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The offset of the data chunk size in a RIFF/WAVE header.
    const DATA_SIZE_OFFSET: usize = 40;

    /// The offset of the RIFF chunk size in a RIFF/WAVE header.
    const RIFF_SIZE_OFFSET: usize = 4;

    /// Reads the little-endian u32 at `offset`.
    fn u32_at(bytes: &[u8], offset: usize) -> u32 {
        u32::from_le_bytes(
            bytes[offset..offset + 4]
                .try_into()
                .expect("the header is long enough"),
        )
    }

    #[test]
    fn chime_starts_with_a_riff_header() {
        let chime = synthesise_chime();

        assert_eq!(&chime[0..4], b"RIFF");
        assert_eq!(&chime[8..12], b"WAVE");
    }

    #[test]
    fn chime_declares_its_data_length() {
        let chime = synthesise_chime();

        assert_eq!(
            u32_at(&chime, DATA_SIZE_OFFSET) as usize,
            chime.len() - 44,
            "the data chunk size must match the samples that follow"
        );
        assert_eq!(
            u32_at(&chime, RIFF_SIZE_OFFSET) as usize,
            chime.len() - 8,
            "the RIFF size must match the whole file minus the size field"
        );
    }

    #[test]
    fn chime_is_audible() {
        let chime = synthesise_chime();

        let samples = &chime[44..];
        assert!(!samples.is_empty(), "the chime must carry samples");
        assert!(
            samples.chunks_exact(2).any(|pair| pair != [0, 0]),
            "the chime must not be silent"
        );
    }

    #[test]
    fn chime_has_the_expected_duration() {
        let chime = synthesise_chime();

        let samples = (chime.len() - 44) / 2;
        assert_eq!(samples, 15876);
        assert_eq!(samples, 3 * CHIME_NOTE_MS as usize * CHIME_SAMPLE_RATE as usize / 1000);
    }

    #[test]
    fn fire_starts_an_episode() {
        let mut episode = AlarmEpisode::new();

        let started = episode.fire(Some("Session".to_owned()), "Done.".to_owned(), 1);

        assert!(started);
        assert!(episode.is_ringing());
        assert_eq!(episode.turns(), 1);
        assert_eq!(episode.title(), Some("Session"));
        assert_eq!(episode.excerpt(), "Done.");
    }

    #[test]
    fn second_fire_does_not_restart_the_timer() {
        let mut episode = AlarmEpisode::new();
        let t0 = Instant::now();

        episode.fire(None, "first".to_owned(), 1);
        episode.mark_chimed(t0);

        let started = episode.fire(None, "second".to_owned(), 1);

        assert!(!started, "the episode is already ringing");
        assert_eq!(episode.turns(), 2);
        assert!(!episode.due(t0 + Duration::from_secs(20)));
        assert!(episode.due(t0 + Duration::from_secs(30)));
    }

    #[test]
    fn due_is_false_when_not_ringing() {
        let episode = AlarmEpisode::new();

        assert!(!episode.due(Instant::now()));
    }

    #[test]
    fn acknowledge_clears_everything() {
        let mut episode = AlarmEpisode::new();

        episode.fire(Some("Session".to_owned()), "Done.".to_owned(), 1);
        episode.acknowledge();

        assert!(!episode.is_ringing());
        assert_eq!(episode.turns(), 0);
        assert!(episode.excerpt().is_empty());
        assert_eq!(episode.title(), None);
        assert!(!episode.due(Instant::now()));
    }

    /// The count of finished turns comes from the release, not from the
    /// ringing of the alarm: a gate that deferred two turns releases them
    /// with the count of two.
    #[test]
    fn the_count_of_finished_turns_is_set_from_the_release() {
        let mut episode = AlarmEpisode::new();

        episode.fire(Some("Session".to_owned()), "Done.".to_owned(), 3);

        assert_eq!(episode.turns(), 3);
    }

    /// A turn that finishes while the episode is already ringing is added to
    /// the count, and does not restart the episode.
    #[test]
    fn a_further_turn_adds_to_the_count() {
        let mut episode = AlarmEpisode::new();

        episode.fire(Some("Session".to_owned()), "Done.".to_owned(), 3);
        let started = episode.fire(Some("Session".to_owned()), "Also done.".to_owned(), 1);

        assert!(!started, "the episode is already ringing");
        assert_eq!(episode.turns(), 4);
    }

    #[test]
    fn an_idle_turn_end_releases_the_held_answer() {
        let mut gate = AlarmGate::default();

        gate.hold("Done.".to_owned());

        assert_eq!(
            gate.release(TurnEnd::Idle),
            Some(("Done.".to_string(), 1))
        );
    }

    #[test]
    fn a_turn_end_with_pending_subagents_keeps_holding() {
        let mut gate = AlarmGate::default();

        gate.hold("Done.".to_owned());

        assert_eq!(gate.release(TurnEnd::SubagentsPending(1)), None);
        assert_eq!(gate.held(), Some("Done."));
    }

    #[test]
    fn a_second_turn_end_with_pending_subagents_still_holds() {
        let mut gate = AlarmGate::default();

        gate.hold("Done.".to_owned());
        gate.release(TurnEnd::SubagentsPending(1));
        gate.release(TurnEnd::SubagentsPending(2));

        assert_eq!(gate.held(), Some("Done."));
    }

    #[test]
    fn nothing_is_released_when_no_answer_is_held() {
        let mut gate = AlarmGate::default();

        assert_eq!(gate.release(TurnEnd::Idle), None);
        assert_eq!(gate.held(), None);
    }

    #[test]
    fn a_new_answer_replaces_the_held_one() {
        let mut gate = AlarmGate::default();

        gate.hold("first".to_owned());
        gate.hold("second".to_owned());

        assert_eq!(gate.held(), Some("second"));
        assert_eq!(
            gate.release(TurnEnd::Idle),
            Some(("second".to_string(), 2))
        );
    }

    #[test]
    fn the_gate_is_empty_after_a_release() {
        let mut gate = AlarmGate::default();

        gate.hold("Done.".to_owned());
        gate.release(TurnEnd::Idle);

        assert_eq!(gate.held(), None);
        assert_eq!(gate.release(TurnEnd::Idle), None);
    }

    /// A completion that is deferred by a pending turn end is released when
    /// the session goes idle.
    #[test]
    fn a_completion_deferred_by_a_pending_turn_end_is_released_when_the_session_goes_idle() {
        let mut gate = AlarmGate::default();

        gate.hold("Done.".to_owned());

        assert_eq!(
            gate.release(TurnEnd::SubagentsPending(1)),
            None,
            "the session is not idle yet"
        );
        assert_eq!(
            gate.release(TurnEnd::Idle),
            Some(("Done.".to_string(), 1)),
            "the session is idle, so the answer is released"
        );
    }

    /// An idle record releases the held answer, whichever turn it belongs to.
    ///
    /// The harness's own counter is the authority: a turn end that reports
    /// nothing pending means that no background subagent is running, whatever
    /// turn the record belongs to. Pairing the record with the completion
    /// would re-implement that decision, which the harness already makes.
    #[test]
    fn an_idle_record_from_any_turn_releases_the_held_answer() {
        let mut gate = AlarmGate::default();

        gate.hold("first".to_owned());
        assert_eq!(gate.release(TurnEnd::SubagentsPending(1)), None);

        // This idle record belongs to a later turn than the answer above.
        gate.hold("second".to_owned());
        assert_eq!(
            gate.release(TurnEnd::Idle),
            Some(("second".to_string(), 2))
        );
    }

    /// The released answer is the latest one: the user is waiting for the
    /// newest answer, not for the first one that was held.
    #[test]
    fn the_released_excerpt_is_the_latest_answer() {
        let mut gate = AlarmGate::default();

        gate.hold("first".to_owned());
        gate.hold("second".to_owned());

        let (excerpt, _) = gate.release(TurnEnd::Idle).expect("the answer is released");

        assert_eq!(excerpt, "second");
    }

    /// Two completions that are deferred and then released once are two
    /// finished turns, not one: the gate must not lose a turn.
    #[test]
    fn the_turn_count_keeps_the_turns_that_were_deferred() {
        let mut gate = AlarmGate::default();

        gate.hold("first".to_owned());
        gate.hold("second".to_owned());
        assert_eq!(gate.release(TurnEnd::SubagentsPending(1)), None);

        let (_, turns) = gate.release(TurnEnd::Idle).expect("the answer is released");

        assert_eq!(turns, 2, "both deferred turns finished");
    }

    /// The counter is drained at every release, so the count never drifts.
    #[test]
    fn the_turn_count_is_drained_at_a_release() {
        let mut gate = AlarmGate::default();

        gate.hold("first".to_owned());
        let (_, first) = gate.release(TurnEnd::Idle).expect("the answer is released");

        gate.hold("second".to_owned());
        let (_, second) = gate.release(TurnEnd::Idle).expect("the answer is released");

        assert_eq!(first, 1);
        assert_eq!(second, 1, "the counter starts again from zero");
    }

    /// A pending turn end defers the release; it does not discard the count.
    #[test]
    fn a_pending_turn_end_keeps_the_turn_count() {
        let mut gate = AlarmGate::default();

        gate.hold("Done.".to_owned());
        assert_eq!(gate.release(TurnEnd::SubagentsPending(2)), None);

        assert_eq!(gate.turns(), 1, "the deferred turn is still counted");
        assert_eq!(
            gate.release(TurnEnd::Idle),
            Some(("Done.".to_string(), 1))
        );
    }

    /// The held answer and the turn count are one thing: they are held
    /// together, they are released together, and neither is left behind.
    #[test]
    fn the_answer_and_the_count_move_together() {
        let mut gate = AlarmGate::default();

        assert_eq!(gate.held(), None, "an empty gate holds nothing");
        assert_eq!(gate.turns(), 0, "an empty gate counts nothing");

        gate.hold("first".to_owned());
        assert_eq!(gate.held(), Some("first"));
        assert_eq!(gate.turns(), 1, "a held answer always counts its turn");

        // A newer answer takes the place of the older one, and the count
        // grows with it.
        gate.hold("second".to_owned());
        assert_eq!(gate.held(), Some("second"));
        assert_eq!(gate.turns(), 2, "the second turn is counted as well");

        // A pending turn end holds both.
        assert_eq!(gate.release(TurnEnd::SubagentsPending(1)), None);
        assert_eq!(gate.held(), Some("second"), "the answer is still held");
        assert_eq!(gate.turns(), 2, "the count is still held");

        // The release hands over both, and leaves neither behind.
        let (excerpt, turns) = gate.release(TurnEnd::Idle).expect("the answer is released");
        assert_eq!((excerpt.as_str(), turns), ("second", 2));
        assert_eq!(gate.held(), None, "a released gate holds nothing");
        assert_eq!(gate.turns(), 0, "a released gate counts nothing");
    }

    /// The gate and the alarm together: a turn that the gate deferred is
    /// counted when the alarm rings.
    #[test]
    fn a_deferred_turn_is_counted_when_the_alarm_rings() {
        let mut gate = AlarmGate::default();
        gate.hold("first".to_owned());
        gate.hold("second".to_owned());
        assert_eq!(gate.release(TurnEnd::SubagentsPending(1)), None);

        let (excerpt, turns) = gate.release(TurnEnd::Idle).expect("the answer is released");

        let mut episode = AlarmEpisode::new();
        let started = episode.fire(Some("Session".to_owned()), excerpt, turns);

        assert!(started);
        assert_eq!(episode.excerpt(), "second");
        assert_eq!(episode.turns(), 2, "the deferred turn is counted");
    }

    #[test]
    fn toast_failure_is_reported_not_panicked() {
        // Windows may drop the toast; either answer is fine. The point is
        // that the call returns instead of panicking.
        let _ = show_toast("MiniMax Usage Widget", "The agent has finished.");
    }
}

