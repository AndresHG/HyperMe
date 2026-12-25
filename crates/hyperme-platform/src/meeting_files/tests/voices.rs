//! AC-37 of specs/1293-meetings: the recorder with something that hears voices and no words, made
//! up here. It hears what the first sample of a piece says, and answers at once unless the test says
//! otherwise.

use hyperme_core::meeting_recorder::LISTEN_AGAIN;
use hyperme_core::meeting_voices::{ListenNo, Said, Voice, VoiceNews, Voices};

use super::*;

const VOICE: i16 = 30_001;
const PERHAPS: i16 = 30_002;
const BREAKS: i16 = 30_003;

#[derive(Default)]
struct Script {
    /// Whether it listens now, and for which time.
    on: Option<ListenNo>,
    /// How many times it was asked to.
    times: usize,
    /// It cannot begin.
    broken: bool,
    /// The side and the first sample of each piece it was given.
    given: Vec<(Side, i16)>,
    /// When what may be a voice began.
    began: Option<At>,
    /// Each answer, and when the sound it is about began.
    news: Vec<(At, VoiceNews)>,
    /// It answers this long after that.
    late: Duration,
}

/// Clones share the same script: one goes to the recorder, the other is the test's.
#[derive(Clone, Default)]
struct FakeVoices(Arc<Mutex<Script>>);

impl Voices for FakeVoices {
    fn listen(&mut self, no: ListenNo, sides: &[Side]) -> Result<(), Error> {
        let mut script = self.0.lock().unwrap();
        assert_eq!(sides, [Side::Me, Side::Them]);
        script.times += 1;
        if script.broken {
            return Err(failed("the test says so"));
        }
        script.on = Some(no);
        Ok(())
    }

    fn hear(&mut self, side: Side, from: At, pcm: &[i16]) -> Result<(), Error> {
        let mut script = self.0.lock().unwrap();
        let no = script.on.expect("it was stopped");
        script.given.push((side, pcm[0]));
        let voice = match pcm[0] {
            BREAKS => return Err(failed("the test says so")),
            VOICE => Voice::Yes { until: from },
            PERHAPS => Voice::Perhaps {
                from: *script.began.get_or_insert(from),
            },
            _ => Voice::No,
        };
        let said = Said::Voice(side, voice);
        script.news.push((from, VoiceNews { no, said }));
        Ok(())
    }

    fn stop(&mut self) {
        self.0.lock().unwrap().on = None;
    }
}

impl FakeVoices {
    fn listens(&self) -> bool {
        self.0.lock().unwrap().on.is_some()
    }

    fn times(&self) -> usize {
        self.0.lock().unwrap().times
    }

    fn breaks(&self, broken: bool) {
        self.0.lock().unwrap().broken = broken;
    }

    /// What it was given since it was last asked.
    fn given(&self) -> Vec<(Side, i16)> {
        std::mem::take(&mut self.0.lock().unwrap().given)
    }

    fn answers_after(&self, late: Duration) {
        self.0.lock().unwrap().late = late;
    }

    /// What it has said by now.
    fn news(&self, now: At) -> Vec<VoiceNews> {
        let mut script = self.0.lock().unwrap();
        let late = script.late;
        let said = |(from, _): &&(At, VoiceNews)| from.saturating_add(late) <= now;
        let count = script.news.iter().take_while(said).count();
        script.news.drain(..count).map(|(_, news)| news).collect()
    }
}

impl Rig {
    /// Chrome is in a call, and the recorder has something that hears voices.
    fn hearing(name: &str) -> (Rig, FakeVoices) {
        let mut rig = Rig::new(name);
        let voices = FakeVoices::default();
        rig.recorder = recorder(
            Hearing::Nothing,
            &rig.dir,
            &rig.store,
            &rig.health,
            &rig.often,
            &rig.capture,
        )
        .with_voices(Box::new(voices.clone()));
        rig.run(2_000);
        for side in [Side::Me, Side::Them] {
            rig.capture.act(Act::Quiet(side));
        }
        (rig, voices)
    }

    /// The same, in a meeting where nobody speaks.
    fn in_silence(name: &str) -> (Rig, FakeVoices) {
        let (mut rig, voices) = Rig::hearing(name);
        rig.yes().unwrap();
        assert!(voices.listens());
        (rig, voices)
    }

    fn listen(&mut self, voices: &FakeVoices, length: u64) {
        for _ in 0..length / STEP {
            self.run(STEP);
            for news in voices.news(ms(self.now)) {
                self.send(Input::Voice(news));
            }
        }
    }

    fn assert_open(&self) {
        assert_eq!(self.shown().state, State::Recording);
    }

    /// Open, and with nothing to answer.
    fn assert_goes_on(&self) {
        let shown = self.shown();
        assert_eq!((shown.state, shown.card), (State::Recording, None));
    }
}

/// AC-37, R-53: a voice on either side takes the notice away and keeps the meeting. From then on
/// nothing listens, and no piece is handed on.
#[test]
fn a_voice_ends_the_listening() {
    for (name, side) in [("voice-me", Side::Me), ("voice-them", Side::Them)] {
        let (mut rig, voices) = Rig::in_silence(name);
        rig.listen(&voices, 290_000);
        assert_eq!(rig.shown().card.unwrap().kind, CardKind::NobodyYet);
        rig.capture.act(Act::Says(side, VOICE));
        rig.listen(&voices, 1_000);
        rig.assert_goes_on();
        assert!(!voices.listens());
        voices.given();
        rig.listen(&voices, 60_000);
        rig.assert_goes_on();
        assert_eq!((voices.given(), voices.times()), (vec![], 1));
    }
}

/// AC-37, 12.1: with nobody heard it closes at 5 minutes and lets go of the detector. The next
/// meeting listens from the beginning, and what is still said of the one before counts for nothing.
#[test]
fn each_meeting_listens_anew() {
    let (mut rig, voices) = Rig::in_silence("voice-anew");
    let old = voices.0.lock().unwrap().on.unwrap();
    rig.listen(&voices, 299_000);
    rig.assert_open();
    rig.listen(&voices, 2_000);
    rig.assert_closed(Why::NobodyHeard);
    assert!(!voices.listens());

    rig.yes().unwrap();
    assert_eq!((voices.listens(), voices.times()), (true, 2));
    let until = ms(rig.now);
    let said = Said::Voice(Side::Me, Voice::Yes { until });
    rig.send(Input::Voice(VoiceNews { no: old, said }));
    assert!(voices.listens());
    rig.listen(&voices, 301_000);
    rig.assert_closed(Why::NobodyHeard);
}

/// AC-37, R-23: what is dictated is never handed on, so dictated words keep nothing open.
#[test]
fn dictated_words_are_not_a_voice() {
    let (mut rig, voices) = Rig::in_silence("voice-dictated");
    rig.listen(&voices, 60_000);
    voices.given();
    rig.capture.act(Act::Dictates(Side::Me));
    rig.capture.act(Act::Says(Side::Me, VOICE));
    rig.listen(&voices, 1_000);
    let given = voices.given();
    assert!(!given.is_empty() && given.iter().all(|(side, _)| *side == Side::Them));
    rig.listen(&voices, 240_000);
    rig.assert_closed(Why::NobodyHeard);
}

/// AC-37: what may be a voice, begun before the 5 minutes, is waited for.
#[test]
fn what_may_be_a_voice_is_waited_for() {
    let (mut rig, voices) = Rig::in_silence("voice-perhaps");
    rig.listen(&voices, 299_500);
    rig.capture.act(Act::Says(Side::Them, PERHAPS));
    rig.listen(&voices, 1_000);
    rig.assert_open();
    rig.capture.act(Act::Says(Side::Them, VOICE));
    rig.listen(&voices, 1_000);
    rig.assert_goes_on();
}

/// AC-37, R-53: a voice that begins just before the 5 minutes and is told after them keeps the
/// meeting. With none, the end waits for the answers and no longer.
#[test]
fn an_answer_that_comes_late_is_waited_for() {
    for (name, side) in [("late-me", Side::Me), ("late-them", Side::Them)] {
        let (mut rig, voices) = Rig::in_silence(name);
        voices.answers_after(ms(1_000));
        rig.listen(&voices, 299_500);
        rig.capture.act(Act::Says(side, VOICE));
        rig.listen(&voices, 700);
        rig.assert_open();
        rig.listen(&voices, 2_000);
        rig.assert_goes_on();
        assert!(!voices.listens());
    }

    let (mut rig, voices) = Rig::in_silence("late-nobody");
    voices.answers_after(ms(1_000));
    rig.listen(&voices, 300_500);
    rig.assert_open();
    rig.listen(&voices, 1_000);
    rig.assert_closed(Why::NobodyHeard);
}

/// AC-37, 6.5: a detector that stops answering just before the 5 minutes is one that failed: it
/// closes nothing, and is let go.
#[test]
fn a_detector_that_never_answers_closes_nothing() {
    let (mut rig, voices) = Rig::in_silence("voice-mute");
    rig.listen(&voices, 299_000);
    voices.answers_after(Duration::MAX);
    rig.listen(&voices, 4_000);
    rig.assert_open();
    assert!(voices.listens());
    rig.listen(&voices, 4_000);
    rig.assert_goes_on();
    assert!(!voices.listens());
    // The question of 6.5 comes 10 minutes after it failed, and nothing before.
    rig.listen(&voices, 580_000);
    rig.assert_goes_on();
}

/// AC-37, 6.5: a detector that fails closes nothing. It is tried again some seconds apart, the
/// question comes 10 minutes after it failed, and a voice heard once it is back ends that.
#[test]
fn a_detector_that_fails_closes_nothing() {
    for comes_back in [false, true] {
        let (mut rig, voices) = Rig::in_silence(&format!("voice-fails-{comes_back}"));
        rig.listen(&voices, 60_000);
        voices.breaks(true);
        rig.capture.act(Act::Says(Side::Me, BREAKS));
        rig.listen(&voices, 60_000);
        assert!(!voices.listens());
        let tries = voices.times() - 1;
        let most = 60 / LISTEN_AGAIN.as_secs() as usize;
        assert!((most - 1..=most).contains(&tries), "tried {tries} times");

        if comes_back {
            voices.breaks(false);
            rig.listen(&voices, 11_000);
            assert!(voices.listens());
            rig.capture.act(Act::Says(Side::Me, VOICE));
            rig.listen(&voices, 1_000);
            assert!(!voices.listens());
        }
        // Up to 9 minutes and 50 seconds after it failed, and then past the 10.
        rig.listen(&voices, if comes_back { 518_000 } else { 530_000 });
        rig.assert_goes_on();
        rig.listen(&voices, 20_000);
        let card = rig.shown().card.map(|card| card.kind);
        let asks = (!comes_back).then_some(CardKind::StillThere);
        assert_eq!(card, asks);
    }
}

/// AC-37, 6.5: a detector that never begins closes nothing either.
#[test]
fn a_detector_that_cannot_begin_closes_nothing() {
    let (mut rig, voices) = Rig::hearing("voice-none");
    voices.breaks(true);
    rig.yes().unwrap();
    rig.listen(&voices, 310_000);
    rig.assert_goes_on();
}

/// R-13: what comes after the end of the call is held, and nothing listens to it.
#[test]
fn what_is_held_is_not_handed_on() {
    let (mut rig, voices) = Rig::in_silence("voice-held");
    rig.listen(&voices, 10_000);
    rig.calls(&[]);
    assert_eq!(rig.shown().state, State::Closing);
    voices.given();
    rig.listen(&voices, 5_000);
    assert!(voices.given().is_empty());
    rig.keep_going();
    rig.listen(&voices, 1_000);
    assert!(!voices.listens(), "it was answered: nobody is waited for");
}

/// #1384: the others' side gives only zeros, as when macOS refuses it, while they may be talking. No
/// notice and no end at 5 minutes; the sign's own state says that they are not heard. From their
/// first sound on the rule holds.
#[test]
fn only_zeros_of_theirs_close_nothing() {
    let (mut rig, voices) = Rig::hearing("voice-zeros");
    rig.capture.act(Act::Zeros(Side::Them));
    rig.yes().unwrap();
    rig.listen(&voices, 360_000);
    rig.assert_goes_on();
    let sides = rig.shown().meeting.unwrap().sides;
    assert_eq!(
        sides,
        [(Side::Me, Hears::Sound), (Side::Them, Hears::NothingYet)]
    );

    rig.capture.act(Act::Quiet(Side::Them));
    rig.listen(&voices, 119_000);
    rig.assert_goes_on();
    rig.listen(&voices, 2_000);
    assert_eq!(rig.shown().card.unwrap().kind, CardKind::NobodyYet);
    rig.listen(&voices, 180_000);
    rig.assert_closed(Why::NobodyHeard);
}
