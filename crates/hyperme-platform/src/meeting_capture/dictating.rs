//! A dictation beside a meeting (specs/1293-meetings, R-22, R-23): what the dictation writes down
//! for the capture, and the two thin layers that go around its microphone and its output.
//!
//! **The costly failures are a key-down that waits for a meeting, and a dictation that never ends
//! for the meeting**, whose own side would be silent for the rest of the call. So a key-down only
//! sets numbers, with no lock; and each dictation is written down with its last moment, which an
//! end can only bring nearer.
//!
//! With meetings off there is no [`Dictating`], and both layers only hand on.

use std::ops::Range;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::time::Duration;

use hyperme_core::call_sense::At;
use hyperme_core::meeting_recorder::{Shown, What, length_of, samples_in};
use hyperme_core::microphones::{OutputInfo, OutputMute};
use hyperme_core::traits::{Error, Microphone};

/// The user's own side is silent from this long before a dictation's key-down. It is also how long
/// that side waits in its queue, so that this much can still be made silent.
pub(super) const LEAD: Duration = Duration::from_millis(200);
/// And until this long after its end: a microphone gives its sound late, a Bluetooth one more.
const TAIL: Duration = Duration::from_millis(300);
/// The same for sound that only says when it came, not when it was captured: rather more silence
/// than a dictated word.
const TAIL_UNSURE: Duration = Duration::from_secs(1);
/// How long after the longest dictation one with no end is over all the same. A provider that
/// hangs may hold a real one past its length for a while.
const NO_END: Duration = Duration::from_secs(30);
/// How many dictations are remembered. What is made silent waits 2 seconds at most.
const KEPT: usize = 32;

/// One dictation, in nanoseconds of the capture's clock.
#[derive(Debug, Default)]
struct Span {
    from: AtomicU64,
    to: AtomicU64,
}

#[derive(Debug, Default)]
struct Times {
    /// The last [`KEPT`], each at its count modulo that.
    spans: [Span; KEPT],
    count: AtomicUsize,
    recorded: AtomicBool,
}

/// When the user dictates, and whether a meeting is recorded. The dictation holds one clone, the
/// capture another. One dictation at a time writes; no call waits for anything.
#[derive(Debug, Clone, Default)]
pub struct Dictating(Arc<Times>);

fn nanos(at: At) -> u64 {
    u64::try_from(at.as_nanos()).unwrap_or(u64::MAX)
}

impl Dictating {
    /// Key-down, of a dictation that lasts `longest` at most. One before it ends here.
    pub fn start(&self, at: At, longest: Duration) {
        self.end(at);
        let count = self.0.count.load(Ordering::Relaxed);
        let span = &self.0.spans[count % KEPT];
        span.from.store(nanos(at), Ordering::Relaxed);
        span.to.store(nanos(at + longest), Ordering::Relaxed);
        // Last: whoever sees this count sees the span.
        self.0.count.store(count + 1, Ordering::Release);
    }

    /// The end of the last one. Of one that ended before, nothing changes.
    pub fn end(&self, at: At) {
        if let Some(last) = self.0.count.load(Ordering::Relaxed).checked_sub(1) {
            let to = &self.0.spans[last % KEPT].to;
            to.fetch_min(nanos(at), Ordering::Relaxed);
        }
    }

    /// How long ago the last one ended; zero while one goes on, `None` before the first.
    pub fn ended_ago(&self, now: At) -> Option<Duration> {
        let last = self.0.count.load(Ordering::Acquire).checked_sub(1)?;
        let end = At::from_nanos(self.0.spans[last % KEPT].to.load(Ordering::Relaxed));
        Some(now.saturating_sub(end))
    }

    /// Takes from what the recorder shows whether it has a meeting now; `None` when it is gone.
    pub fn seen(&self, shown: Option<&Shown>) {
        let recorded = shown.is_some_and(|shown| shown.meeting.is_some());
        self.0.recorded.store(recorded, Ordering::Relaxed);
    }

    pub(crate) fn is_recorded(&self) -> bool {
        self.0.recorded.load(Ordering::Relaxed)
    }

    /// The samples of a dictation in a piece of `length` samples that begins at `from`. It lasts
    /// `tail` longer than its microphone.
    fn dictated(&self, from: At, length: usize, tail: Duration) -> Vec<Range<usize>> {
        let place = |at: At| {
            let samples = samples_in(at.saturating_sub(from));
            usize::try_from(samples).map_or(length, |samples| samples.min(length))
        };
        let count = self.0.count.load(Ordering::Acquire);
        // Not the oldest: a key-down now writes over it.
        let mut ranges: Vec<_> = (count.saturating_sub(KEPT - 1)..count)
            .map(|i| {
                let span = &self.0.spans[i % KEPT];
                let start = At::from_nanos(span.from.load(Ordering::Relaxed));
                let end = At::from_nanos(span.to.load(Ordering::Relaxed));
                place(start.saturating_sub(LEAD))..place(end + tail)
            })
            .filter(|range| !range.is_empty())
            .collect();
        ranges.sort_by_key(|range| range.start);
        ranges
    }

    /// A piece of the user's own side with what was dictated left out of it (R-23), by the moment
    /// each sample was made. `timed` says whether `from` is that moment, or only when it came.
    pub fn leave_out(&self, from: At, timed: bool, mut pcm: Vec<i16>) -> Vec<What> {
        let at = |place: usize| from + length_of(place as u64);
        let tail = if timed { TAIL } else { TAIL_UNSURE };
        let mut parts = Vec::new();
        let mut done = 0;
        for range in self.dictated(from, pcm.len(), tail) {
            if range.end <= done {
                continue;
            }
            let start = range.start.max(done);
            if start > done {
                parts.push(What::Sound {
                    from: at(done),
                    pcm: pcm[done..start].to_vec(),
                });
            }
            parts.push(What::Dictated {
                from: at(start),
                samples: range.end - start,
            });
            done = range.end;
        }
        if done < pcm.len() {
            parts.push(What::Sound {
                from: at(done),
                pcm: pcm.split_off(done),
            });
        }
        parts
    }
}

/// The dictation's microphone, which writes down when it records. Every end of a dictation stops
/// its microphone, or drops it with the task that had it.
#[derive(Debug)]
pub struct Beside<M> {
    mic: M,
    meeting: Option<Dictating>,
    longest: Duration,
    now: fn() -> At,
}

impl<M> Beside<M> {
    /// `longest` is the dictation's own limit, and `now` the clock of the capture.
    pub fn new(mic: M, meeting: Option<Dictating>, longest: Duration, now: fn() -> At) -> Self {
        Beside {
            mic,
            meeting,
            longest: longest + NO_END,
            now,
        }
    }

    fn end(&self) {
        if let Some(meeting) = &self.meeting {
            meeting.end((self.now)());
        }
    }
}

// A method with a default that is not handed on would answer for the microphone.
#[deny(clippy::missing_trait_methods)]
impl<M: Microphone> Microphone for Beside<M> {
    fn start(&mut self) -> Result<(), Error> {
        if let Some(meeting) = &self.meeting {
            meeting.start((self.now)(), self.longest);
        }
        let started = self.mic.start();
        if started.is_err() {
            self.end();
        }
        started
    }

    fn stop(&mut self) {
        self.mic.stop();
        self.end();
    }

    fn hear_sound(&mut self, length: Duration) -> bool {
        self.mic.hear_sound(length)
    }

    fn first_sample_ago(&self) -> Option<Duration> {
        self.mic.first_sample_ago()
    }

    fn input_kind(&self) -> Option<&'static str> {
        self.mic.input_kind()
    }
}

impl<M> Drop for Beside<M> {
    fn drop(&mut self) {
        self.end();
    }
}

/// The dictation's output, which is not muted while a meeting is recorded (R-22). It is asked at
/// the moment of the mute, which comes after the start sound.
#[derive(Debug)]
pub struct Heard<O> {
    output: O,
    meeting: Option<Dictating>,
}

impl<O> Heard<O> {
    pub fn new(output: O, meeting: Option<Dictating>) -> Self {
        Heard { output, meeting }
    }
}

#[deny(clippy::missing_trait_methods)]
impl<O: OutputMute> OutputMute for Heard<O> {
    fn mute(&mut self) -> bool {
        let recorded = self.meeting.as_ref().is_some_and(Dictating::is_recorded);
        !recorded && self.output.mute()
    }

    fn unmute(&mut self) -> bool {
        self.output.unmute()
    }

    fn playing(&self) -> bool {
        self.output.playing()
    }

    fn info(&self) -> OutputInfo {
        self.output.info()
    }
}

#[cfg(test)]
mod tests {
    use hyperme_core::meeting::State;
    use hyperme_core::meeting_recorder::Recorded;
    use hyperme_core::meeting_store::MeetingId;
    use hyperme_core::microphones::{MuteSettings, Muting};
    use hyperme_core::traits::ErrorKind;

    use super::*;

    const LONGEST: Duration = Duration::from_secs(300);

    fn ms(ms: u64) -> At {
        At::from_millis(ms)
    }

    fn ten_seconds() -> At {
        ms(10_000)
    }

    #[derive(Default)]
    struct Mic {
        fails: bool,
    }

    impl Microphone for Mic {
        fn start(&mut self) -> Result<(), Error> {
            if self.fails {
                return Err(Error {
                    kind: ErrorKind::Device,
                    message: "made to fail".into(),
                });
            }
            Ok(())
        }
        fn stop(&mut self) {}
        fn hear_sound(&mut self, _: Duration) -> bool {
            false
        }
        fn first_sample_ago(&self) -> Option<Duration> {
            Some(ms(7))
        }
        fn input_kind(&self) -> Option<&'static str> {
            Some("usb")
        }
    }

    const HDMI: OutputInfo = OutputInfo {
        kind: Some("hdmi"),
        rate_hz: Some(48_000),
    };

    #[derive(Clone, Default)]
    struct Output(Arc<AtomicBool>);

    impl Output {
        fn is_muted(&self) -> bool {
            self.0.load(Ordering::SeqCst)
        }
    }

    impl OutputMute for Output {
        fn mute(&mut self) -> bool {
            !self.0.swap(true, Ordering::SeqCst)
        }
        fn unmute(&mut self) -> bool {
            self.0.swap(false, Ordering::SeqCst)
        }
        fn playing(&self) -> bool {
            true
        }
        fn info(&self) -> OutputInfo {
            HDMI
        }
    }

    /// The moments, in ms, that are silent on the user's side between 0 and 1000 seconds.
    fn silent(dictating: &Dictating) -> Vec<(u128, u128)> {
        let samples = samples_in(ms(1_000_000)) as usize;
        let ranges = dictating.dictated(ms(0), samples, TAIL);
        let at = |place: usize| length_of(place as u64).as_millis();
        ranges.iter().map(|r| (at(r.start), at(r.end))).collect()
    }

    /// AC-4, R-3: "Transcribe?" holds no key beside a dictation nor right after it.
    #[test]
    fn it_says_how_long_ago_the_last_one_ended() {
        let dictating = Dictating::default();
        assert_eq!(dictating.ended_ago(ms(5_000)), None);
        dictating.start(ms(10_000), LONGEST);
        assert_eq!(dictating.ended_ago(ms(12_000)), Some(ms(0)));
        dictating.end(ms(15_000));
        assert_eq!(dictating.ended_ago(ms(18_000)), Some(ms(3_000)));
    }

    /// AC-14, R-23: an end that never comes does not leave the side silent for good. The limit of
    /// a dictation ends it, and so does the next key-down.
    #[test]
    fn a_dictation_with_no_end_is_over_all_the_same() {
        let dictating = Dictating::default();
        dictating.end(ms(5_000));
        assert!(silent(&dictating).is_empty());
        dictating.start(ms(10_000), LONGEST);
        assert_eq!(silent(&dictating), [(9_800, 310_300)]);
        dictating.start(ms(20_000), LONGEST);
        dictating.end(ms(25_000));
        // Nothing makes it longer again.
        dictating.end(ms(90_000));
        assert_eq!(silent(&dictating), [(9_800, 20_300), (19_800, 25_300)]);
    }

    /// R-23: however the dictation lets go of its microphone, it has ended for the meeting.
    #[test]
    fn every_way_a_microphone_is_let_go_is_an_end() {
        type Ends = fn(Beside<Mic>);
        let ways: [(&str, Ends); 3] = [
            ("a stop", |mut mic| {
                mic.start().unwrap();
                mic.stop();
                std::mem::forget(mic);
            }),
            ("a start that fails", |mut mic| {
                mic.mic.fails = true;
                assert!(mic.start().is_err());
                std::mem::forget(mic);
            }),
            ("the task that had it is gone", |mut mic| {
                mic.start().unwrap();
                drop(mic);
            }),
        ];
        for (way, ends) in ways {
            let dictating = Dictating::default();
            let mic = Mic::default();
            ends(Beside::new(
                mic,
                Some(dictating.clone()),
                LONGEST,
                ten_seconds,
            ));
            assert_eq!(silent(&dictating), [(9_800, 10_300)], "{way}");
        }
    }

    /// R-23: what is said around two dictations stays, each part at its own moment.
    #[test]
    fn only_the_dictated_samples_are_left_out() {
        let dictating = Dictating::default();
        dictating.start(ms(1_000), LONGEST);
        dictating.end(ms(1_100));
        // The next one begins inside the end of the last.
        dictating.start(ms(1_300), LONGEST);
        dictating.end(ms(1_400));
        let pcm = |range: Range<i16>| range.collect::<Vec<i16>>();
        let sound = |from, pcm| What::Sound { from, pcm };
        assert_eq!(
            dictating.leave_out(ms(0), true, pcm(0..1_600)),
            [sound(ms(0), pcm(0..1_600))]
        );
        let parts = dictating.leave_out(ms(700), true, pcm(0..20_000));
        let dictated = [(800, 600 * 16), (1_400, 300 * 16)].map(|(from, samples)| What::Dictated {
            from: ms(from),
            samples,
        });
        let [first, second] = dictated;
        let before = sound(ms(700), pcm(0..1_600));
        let after = sound(ms(1_700), pcm(16_000..20_000));
        assert_eq!(parts, [before, first, second, after]);
    }

    fn shown(recorded: bool) -> Shown {
        Shown {
            state: State::Recording,
            recording: recorded,
            meeting: recorded.then(|| Recorded {
                id: MeetingId("m1".into()),
                since: ms(0),
                sides: Vec::new(),
            }),
            card: None,
            call: None,
        }
    }

    /// AC-14, R-22: while a meeting is recorded a dictation mutes nothing; once it is over, or the
    /// recorder is gone, dictating mutes again.
    #[test]
    fn a_recorded_call_is_still_heard() {
        let (dictating, output) = (Dictating::default(), Output::default());
        let quiet = Heard::new(output.clone(), Some(dictating.clone()));
        let mut mic = Muting::new(
            Mic::default(),
            quiet,
            MuteSettings::new(true),
            Duration::ZERO,
        );
        for (seen, mutes) in [
            (Some(shown(true)), false),
            (Some(shown(false)), true),
            (Some(shown(true)), false),
            (None, true),
        ] {
            dictating.seen(seen.as_ref());
            mic.start().unwrap();
            assert_eq!(output.is_muted(), mutes, "{seen:?}");
            mic.stop();
            assert!(!output.is_muted());
        }
    }

    /// R-22, R-23: with meetings off no clock is read and nothing changes: the output is muted, and
    /// the own answers of the microphone and of the output come through.
    #[test]
    fn with_meetings_off_both_only_hand_on() {
        fn clock() -> At {
            panic!("nobody asks for the time")
        }
        let output = Output::default();
        let muting = Muting::new(
            Mic::default(),
            Heard::new(output.clone(), None),
            MuteSettings::new(true),
            Duration::ZERO,
        );
        let mut mic = Beside::new(muting, None, LONGEST, clock);
        mic.start().unwrap();
        assert!(output.is_muted());
        assert_eq!(mic.first_sample_ago(), Some(ms(7)));
        assert_eq!(mic.input_kind(), Some("usb"));
        mic.stop();
        assert!(!output.is_muted());

        let mut mic = Beside::new(Mic::default(), None, LONGEST, clock);
        assert!(!mic.hear_sound(ms(1)));

        let mut heard = Heard::new(output.clone(), None);
        assert!(heard.mute() && output.is_muted());
        assert!(heard.playing());
        assert_eq!(heard.info(), HDMI);
        assert!(heard.unmute() && !output.is_muted());
    }
}
