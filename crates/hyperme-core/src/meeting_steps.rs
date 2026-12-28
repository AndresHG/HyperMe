//! What is done with a meeting after it closes (specs/1293-meetings, R-25, R-55): its sound is
//! read on this Mac, and then a language model writes the notes. [`Steps`] runs what was asked for
//! by the yes or by the meeting's switch, when the meeting closes and again at the next launch, and
//! what the user presses.
//!
//! **The costly failure is other people's words sent to a service the user did not choose, or by
//! itself when he said no.** So [`crate::meeting_access`] is asked again right before each request,
//! with the settings and the words of that moment.
//!
//! Cleaning the text is not built: a [`Step::Clean`] that waits is passed over.
//!
//! Known, and left so:
//! - An error on one side fails the whole reading: half a call is not shown as the whole one.
//! - A side that has sound and gave no words fails it only when no side gave any. A level cannot
//!   tell a voice from keys or music, and somebody who only listened must not lose the text. What
//!   each side had is saved with the reading, or with its failure, for the page to say it.
//! - Whether a service may read by itself is asked only when the notes are about to run, so until
//!   then they wait, also when no service may.

use std::collections::HashSet;
use std::future::Future;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use time::{Date, OffsetDateTime, UtcOffset};
use tokio::sync::mpsc;

use crate::config::{Config, ResolvedTask};
use crate::llm::{Event, LanguageModel, Request};
use crate::meeting_access::{Button, MayRead, who_may_read};
use crate::meeting_notes::{self, Ask, Notes};
use crate::meeting_reader;
use crate::meeting_store::{
    Had, Meeting, MeetingId, MeetingStore, NewMeeting, NewTurn, ReadSide, Run, Saved, Sound, Step,
    StepLine, StepState, Turn, TurnSide,
};
use crate::traits::{Error, ErrorKind};

/// How long a service may take to answer one request, before the notes end as failed.
const LONGEST_ANSWER: Duration = Duration::from_secs(10 * 60);

/// A step the user can choose (R-55).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct After {
    pub step: Step,
    /// The key under `[meetings]` of the setting that says if it runs by itself.
    pub setting: &'static str,
}

/// Every step that can be chosen, in the order they run. One that is not built is not here.
pub const AFTER: &[After] = &[After {
    step: Step::Notes,
    setting: "make_notes",
}];

/// The steps to give [`MeetingStore::create`] at the yes: the reading, always, and those whose
/// setting is `on`.
pub fn by_themselves(on: impl Fn(&After) -> bool) -> Vec<Step> {
    let chosen = AFTER.iter().filter(|after| on(after));
    [Step::Read]
        .into_iter()
        .chain(chosen.map(|after| after.step))
        .collect()
}

/// Sound in pieces, mono at 16 kHz, as it comes: from a file, or from a call that goes on. It ends
/// when the sender is dropped, so a source that breaks off sends its error first.
pub type Pieces = mpsc::Receiver<Result<Vec<i16>, Error>>;

/// Some words, with their time from the first piece.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Heard {
    pub start_ms: i64,
    pub end_ms: i64,
    pub words: String,
    /// `false` while the reader may still change them: the next ones for this stretch take their
    /// place. Live text shows them; nothing keeps them.
    pub settled: bool,
}

/// Turns sound into words on this Mac, never anywhere else (R-26).
pub trait MeetingReader: Send + Sync {
    /// Who reads and with what, as the step writes it down.
    fn provider(&self) -> &str;
    fn model(&self) -> &str;

    /// Whether what it needs for this language (as in `es-ES`) is on the Mac.
    fn ready(&self, language: &str) -> impl Future<Output = Result<bool, Error>> + Send;

    /// Reads one side to its end. `on_heard` gets each stretch once with its settled words, and
    /// before that, from a reader for live text, as often as they change. An error's message is
    /// kept and shown, so it holds no words of the meeting.
    fn read(
        &self,
        language: &str,
        sound: Pieces,
        on_heard: &mut (dyn FnMut(Heard) + Send),
    ) -> impl Future<Output = Result<(), Error>> + Send;
}

/// What the steps need from the app, asked each time and never kept.
pub trait StepsHost: Send + Sync {
    type Model: LanguageModel + Send + Sync;

    /// The settings of this moment.
    fn config(&self) -> Result<Arc<Config>, Error>;
    /// The model of exactly this service, with its key and no fallback. No real one without issue
    /// 1407: the HTTP client must not take a proxy from the environment for a server on this Mac.
    /// It is written, and waits for its turn on a Mac (pull request 1443).
    fn model(&self, task: &ResolvedTask) -> Result<Self::Model, Error>;
    /// The user's name.
    fn me(&self) -> String;
    /// The kept sound of one side, from the start of the meeting; `None` when it has no file.
    fn sound(&self, id: &MeetingId, side: TurnSide) -> Result<Option<Pieces>, Error>;
    /// A step of this meeting began, ended or went back to waiting: an open page reads it again.
    /// Called with the store free, and not to be waited on.
    fn changed(&self, id: &MeetingId);
    /// The tokens of one answer, in and out.
    fn used(&self, _task: &ResolvedTask, _input: u64, _output: u64) {}
    /// Whether the user is being asked if this meeting is to be deleted. Until the answer no step
    /// begins and no request goes out; after a yes to keep it, [`Steps::after`] goes on.
    fn waits(&self, _: &MeetingId) -> bool {
        false
    }
}

/// What came of a press. How the step ended is in the store.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub enum Pressed {
    Ran,
    /// The same step of this meeting is running: nothing was started.
    AlreadyRunning,
    /// Another service, or none, would read now. Nothing was sent; the page asks
    /// [`who_may_read`] for the button of now.
    OtherButton,
    /// For the notes, no reading yet, or it is being done; for the reading, no closed meeting or
    /// no sound.
    NothingToRead,
    /// The language's model is not on this Mac yet (R-26).
    NoRecognizer,
    /// The notes were made again and were no better, so those of before stay (R-33).
    KeptNotes,
}

/// Runs the steps. One for the whole app, since it knows which are running.
///
/// Whoever calls [`Steps::after`] or [`Steps::make_notes`] spawns it, not tied to the page: a run
/// that is dropped is cut off, and one that came from a press shows as running until the next
/// launch.
#[derive(Debug)]
pub struct Steps<S, R, H> {
    store: Arc<S>,
    reader: Arc<R>,
    host: H,
    running: Mutex<HashSet<(MeetingId, Step)>>,
}

/// What the notes have to be made from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Words {
    Some,
    /// It was read and nobody spoke.
    None,
    NotYet,
}

/// While it lives, nobody else runs this step of this meeting.
struct Claim<'a> {
    running: &'a Mutex<HashSet<(MeetingId, Step)>>,
    what: (MeetingId, Step),
}

impl Drop for Claim<'_> {
    fn drop(&mut self) {
        let mut running = self.running.lock().unwrap_or_else(PoisonError::into_inner);
        running.remove(&self.what);
    }
}

impl<S: MeetingStore, R: MeetingReader, H: StepsHost> Steps<S, R, H> {
    pub fn new(store: Arc<S>, reader: Arc<R>, host: H) -> Self {
        Steps {
            store,
            reader,
            host,
            running: Mutex::default(),
        }
    }

    /// Runs what is left of a closed meeting and runs by itself. An error is that of the step that
    /// failed, for the page to say why; the step is written down as failed.
    pub async fn after(&self, id: &MeetingId) -> Result<(), Error> {
        while self.next(id).await? {}
        Ok(())
    }

    /// [`Steps::after`] for every meeting with something left: at launch, and when the model of a
    /// language arrives.
    pub async fn left(&self) -> Result<(), Error> {
        for id in self.store.left_to_do()? {
            if let Err(e) = self.after(&id).await {
                tracing::warn!("a step of a meeting failed: {:?}", e.kind);
            }
        }
        Ok(())
    }

    /// The user asks for the reading again. The notes follow if they run by themselves.
    pub async fn read_again(&self, id: &MeetingId) -> Result<Pressed, Error> {
        let done = {
            let Some(_claim) = self.claim(id, Step::Read) else {
                return Ok(Pressed::AlreadyRunning);
            };
            self.read(id).await?
        };
        if done == Pressed::Ran {
            self.after(id).await?;
        }
        Ok(done)
    }

    /// The user pressed Make notes, on the page that showed `button` (R-28).
    pub async fn make_notes(&self, id: &MeetingId, button: &Button) -> Result<Pressed, Error> {
        // A reading that failed after one that did not leaves the words of the first.
        let has_words = match self.state(id, Step::Read)? {
            Some(StepState::Done) => true,
            Some(StepState::Failed | StepState::CutOff) => self
                .store
                .meeting(id)?
                .is_some_and(|meeting| meeting.reading.is_some()),
            _ => false,
        };
        if !has_words {
            return Ok(Pressed::NothingToRead);
        }
        let Some(_claim) = self.claim(id, Step::Notes) else {
            return Ok(Pressed::AlreadyRunning);
        };
        self.notes(id, Some(button)).await
    }

    /// Runs the next step that is due. `true` when there may be another: also the same one, when
    /// the meeting changed while it ran.
    async fn next(&self, id: &MeetingId) -> Result<bool, Error> {
        if self.host.waits(id) {
            return Ok(false);
        }
        for step in [Step::Read, Step::Notes] {
            if !self.due(id, step)? {
                continue;
            }
            // Whoever runs it looks again after it, so nothing is left behind.
            let Some(_claim) = self.claim(id, step) else {
                return Ok(false);
            };
            // It may have ended just before the claim.
            if !self.due(id, step)? {
                return Ok(true);
            }
            let done = match (step, self.words_for_notes(id)?) {
                (Step::Read, _) => self.read(id).await?,
                (_, Words::Some) => self.notes(id, None).await?,
                (_, Words::None) => self.no_notes(id)?,
                (_, Words::NotYet) => return Ok(true),
            };
            return Ok(done == Pressed::Ran);
        }
        Ok(false)
    }

    fn line(&self, id: &MeetingId, step: Step) -> Result<Option<StepLine>, Error> {
        let lines = self.store.steps(id)?;
        Ok(lines.into_iter().find(|line| line.step == step))
    }

    fn state(&self, id: &MeetingId, step: Step) -> Result<Option<StepState>, Error> {
        Ok(self.line(id, step)?.map(|line| line.state))
    }

    fn by_itself(&self, id: &MeetingId, step: Step) -> Result<bool, Error> {
        Ok(self.line(id, step)?.is_some_and(|line| line.by_itself))
    }

    /// Whether it runs by itself, has not ended, and has what it needs. One written down as running
    /// counts: if somebody does run it, they hold its [`Claim`]; if not, its run was dropped.
    fn due(&self, id: &MeetingId, step: Step) -> Result<bool, Error> {
        let left = self.line(id, step)?.is_some_and(|line| {
            let ended = matches!(
                line.state,
                StepState::Done
                    | StepState::Empty
                    | StepState::Unmended
                    | StepState::Failed
                    | StepState::TooLong
            );
            line.by_itself && !ended
        });
        if !left {
            return Ok(false);
        }
        Ok(match step {
            Step::Read => !self.last_reading(id)?,
            _ => self.words_for_notes(id)? != Words::NotYet,
        })
    }

    /// Whether the reading shown is the last one there can be: its sound is gone.
    fn last_reading(&self, id: &MeetingId) -> Result<bool, Error> {
        let meeting = self.store.meeting(id)?;
        Ok(meeting.is_some_and(|m| m.sound == Sound::Gone && m.reading.is_some()))
    }

    /// The words that notes made by themselves would use. They wait while a reading can be done.
    fn words_for_notes(&self, id: &MeetingId) -> Result<Words, Error> {
        Ok(match self.state(id, Step::Read)? {
            Some(StepState::Done) => Words::Some,
            Some(StepState::Empty) => Words::None,
            Some(StepState::Waiting | StepState::Failed | StepState::CutOff)
                if self.last_reading(id)? =>
            {
                Words::Some
            }
            _ => Words::NotYet,
        })
    }

    fn claim(&self, id: &MeetingId, step: Step) -> Option<Claim<'_>> {
        let what = (id.clone(), step);
        let mut running = self.running.lock().unwrap_or_else(PoisonError::into_inner);
        // Lazily: a claim that was refused must not be made, or its drop would free the other's.
        running.insert(what.clone()).then(|| Claim {
            running: &self.running,
            what,
        })
    }

    async fn read(&self, id: &MeetingId) -> Result<Pressed, Error> {
        // The text of before stays good when its sound is gone.
        if self.last_reading(id)? {
            return Ok(Pressed::NothingToRead);
        }
        let Some(meeting) = self.store.meeting(id)? else {
            return Ok(Pressed::NothingToRead);
        };
        let language = &meeting.start.language;
        // The step goes on waiting, and the page can say for what.
        match meeting_reader::ready(&*self.reader, language).await {
            Ok(true) => {}
            Ok(false) => {
                let why = "the language's model is not on this Mac";
                self.store.say_not_read(id, why)?;
                self.host.changed(id);
                return Ok(Pressed::NoRecognizer);
            }
            Err(e) => {
                self.store.say_not_read(id, &e.message)?;
                self.host.changed(id);
                return Err(e);
            }
        }
        // A press does not take this from it: reading sends nothing, so one that a crash cuts
        // goes on at the next launch.
        let by_itself = self.by_itself(id, Step::Read)?;
        let (provider, model) = (self.reader.provider(), self.reader.model());
        let begun = self
            .store
            .begin(id, Step::Read, provider, model, by_itself, now_ms())?;
        let Some(run) = begun else {
            return Ok(Pressed::NothingToRead);
        };
        self.host.changed(id);
        // The language may have changed while the recognizer answered; from here on it cannot.
        let heard = match self.store.meeting(id) {
            Ok(Some(meeting)) => {
                let found = self.hear(&meeting).await;
                found.map(|found| (meeting.start.language, found))
            }
            Ok(None) => return Ok(Pressed::NothingToRead),
            Err(e) => Err(e),
        };
        let settled = match heard {
            Ok((
                _,
                Found {
                    sides,
                    problem: Some(why),
                    ..
                },
            )) => match self.store.save_not_read(&run, &sides, why) {
                Ok(Saved::Yes) => Err(failed(why)),
                saved => self.settle(&run, saved),
            },
            Ok((language, Found { sides, turns, .. })) => {
                let saved = self.store.save_reading(&run, &language, &sides, &turns);
                self.settle(&run, saved)
            }
            Err(e) => {
                let why = e.message.clone();
                let settled = self.settle(&run, Err(e));
                if settled.is_err() {
                    self.store.say_not_read(id, &why)?;
                }
                settled
            }
        };
        if matches!(settled, Ok(true)) {
            // Notes of the reading before are made again, if they run by themselves.
            self.store.wait(id, Step::Notes)?;
        }
        self.host.changed(id);
        settled?;
        Ok(Pressed::Ran)
    }

    /// Hears every side, one at a time. An error knows nothing of the sides.
    async fn hear(&self, meeting: &Meeting) -> Result<Found, Error> {
        let (mut turns, mut sides, mut missing) = (vec![], vec![], false);
        let expected = meeting.start.started_by.sides();
        // All three are looked for: sound that nobody expected is not left out.
        for side in [TurnSide::Me, TurnSide::Them, TurnSide::Room] {
            let Some(sound) = self.host.sound(&meeting.id, side)? else {
                if !expected.contains(&side) {
                    continue;
                }
                tracing::warn!("a side of a meeting has no sound: {side:?}");
                missing = true;
                let had = Had::NoFile;
                sides.push(ReadSide { side, had });
                continue;
            };
            let mut keep = |heard: Heard| {
                if !heard.settled {
                    return;
                }
                turns.push(NewTurn {
                    side,
                    start_ms: heard.start_ms,
                    end_ms: heard.end_ms,
                    words: heard.words,
                });
            };
            let language = &meeting.start.language;
            let read = meeting_reader::read_side(&*self.reader, language, sound, &mut keep).await?;
            let had = match read {
                read if read.words => Had::Words,
                read if read.sounds => Had::SoundNoWords,
                read if read.any => Had::Silence,
                // Nothing was recorded, as after a permission question nobody answered.
                _ => Had::NoFile,
            };
            if had == Had::SoundNoWords {
                tracing::warn!("a side of a meeting has sound and no words: {side:?}");
            }
            sides.push(ReadSide { side, had });
        }
        let any = |had: Had| sides.iter().any(|side: &ReadSide| side.had == had);
        let problem = if any(Had::Words) {
            None
        } else if any(Had::SoundNoWords) {
            // Speech read in another language can give no words at all.
            Some("there is sound and no words: the language may be another")
        } else if any(Had::NoFile) && (missing || any(Had::Silence) || !meeting.is_short()) {
            // Not an empty reading, which would say that nobody spoke, and offer to delete it. It
            // is one when every side has its file and nothing in it, and the meeting was short.
            Some("a side has no sound, and nobody was heard")
        } else if self.has_text(&meeting.id)? {
            // Speech that is quiet passes for silence, and in another language it gives no words.
            Some("no words were found, and there is a text from before")
        } else {
            None
        };
        Ok(Found {
            sides,
            turns,
            problem,
        })
    }

    /// Whether the reading shown now has words, which one without any must not hide.
    fn has_text(&self, id: &MeetingId) -> Result<bool, Error> {
        let turns = self.store.turns(id)?;
        Ok(turns.iter().any(|turn| !turn.words().trim().is_empty()))
    }

    /// Nobody spoke: the notes end as empty, those of a reading before go, and nobody is asked.
    fn no_notes(&self, id: &MeetingId) -> Result<Pressed, Error> {
        if let Some(run) = self.store.begin(id, Step::Notes, "", "", true, now_ms())? {
            let saved = self.store.save_notes(&run, &Notes::default());
            let settled = self.settle(&run, saved);
            self.host.changed(id);
            settled?;
        }
        Ok(Pressed::Ran)
    }

    async fn notes(&self, id: &MeetingId, press: Option<&Button>) -> Result<Pressed, Error> {
        let Some(task) = self.service(id, press)? else {
            return Ok(Pressed::OtherButton);
        };
        let by_itself = press.is_none();
        let begun = self.store.begin(
            id,
            Step::Notes,
            &task.provider,
            &task.model,
            by_itself,
            now_ms(),
        )?;
        let Some(run) = begun else {
            return Ok(Pressed::NothingToRead);
        };
        self.host.changed(id);
        let made = self.write(id, press, &task).await;
        if matches!(made, Ok(None)) && self.by_itself(id, Step::Notes)? {
            // Not failed: they are made whole if the user keeps the meeting.
            self.store.wait(id, Step::Notes)?;
            self.host.changed(id);
            return Ok(Pressed::Ran);
        }
        if matches!(&made, Err(e) if e.kind == ErrorKind::TooLong) {
            // Not an error of the press: the page says it for as long as it is so.
            let ended = self.store.end_step(&run, StepState::TooLong);
            self.host.changed(id);
            // When the meeting changed under it, the store has said what comes next.
            let _ = ended?;
            return Ok(Pressed::Ran);
        }
        let saved = made
            .and_then(|notes| notes.ok_or_else(|| failed("the user is asked whether to delete it")))
            .and_then(|notes| self.store.save_notes(&run, &notes));
        let kept = saved == Ok(Saved::Kept);
        let settled = self.settle(&run, saved);
        self.host.changed(id);
        settled?;
        Ok(if kept {
            Pressed::KeptNotes
        } else {
            Pressed::Ran
        })
    }

    /// `None` when a request was held back because [`StepsHost::waits`].
    async fn write(
        &self,
        id: &MeetingId,
        press: Option<&Button>,
        task: &ResolvedTask,
    ) -> Result<Option<Notes>, Error> {
        let meeting = self
            .store
            .meeting(id)?
            .ok_or_else(|| failed("the meeting is gone"))?;
        let turns = self.store.turns(id)?;
        let guests = self.store.guests(id)?;
        let config = self.host.config()?;
        let ask = Ask {
            turns: &turns,
            day: day(&meeting.start)?,
            me: &self.host.me(),
            guests: &guests,
            reasoning: &config.wire_of(task),
            form: config
                .listed_model(&task.provider, &task.model)
                .is_some_and(|m| m.json_schema),
        };
        let held_back = AtomicBool::new(false);
        let model = Guarded {
            model: self.host.model(task)?,
            steps: self,
            id,
            press,
            task,
            turns: &turns,
            held_back: &held_back,
        };
        let mut used = |input, output| self.host.used(task, input, output);
        let made = meeting_notes::make(&model, &ask, &mut used).await;
        // Whatever `make` says: it keeps the notes of the first request when the second fails.
        if held_back.load(Ordering::Relaxed) {
            return Ok(None);
        }
        made.map(Some)
    }

    /// The service that may read the text at this moment: by the press, or by itself. One that may
    /// no longer read by itself never will: the step is turned off, so that putting the setting
    /// back sends nothing old.
    fn service(
        &self,
        id: &MeetingId,
        press: Option<&Button>,
    ) -> Result<Option<ResolvedTask>, Error> {
        let Some(Meeting { start, .. }) = self.store.meeting(id)? else {
            return Ok(None);
        };
        let config = self.host.config()?;
        if let Some(button) = press {
            return Ok(button.pressed(&start, &config));
        }
        match who_may_read(&start, &config, self.by_itself(id, Step::Notes)?) {
            MayRead::ByItself(task) => Ok(Some(task)),
            MayRead::IfPressed(_) | MayRead::NoServerHere => {
                self.store.set_by_itself(id, Step::Notes, false)?;
                self.host.changed(id);
                Ok(None)
            }
        }
    }

    /// Ends a step that could not save as failed; `true` when it saved. When the meeting changed
    /// under it, the store has said what comes next, and the error was about words that are no
    /// longer there.
    fn settle(&self, run: &Run, saved: Result<Saved, Error>) -> Result<bool, Error> {
        let error = match saved {
            Ok(saved) => return Ok(saved == Saved::Yes),
            Err(error) => error,
        };
        match self.store.end_step(run, StepState::Failed)? {
            Saved::Yes => Err(error),
            Saved::WaitsAgain | Saved::No | Saved::Kept => Ok(false),
        }
    }
}

/// What was heard in the sound of a meeting.
struct Found {
    /// What each side it should have had.
    sides: Vec<ReadSide>,
    turns: Vec<NewTurn>,
    /// Why this is no reading to show, though every sound was heard to its end.
    problem: Option<&'static str>,
}

/// The model of the notes, which asks right before each request if it may still be sent: the same
/// service, and the same words. The notes make two, and the first can take a minute.
struct Guarded<'a, S, R, H: StepsHost> {
    model: H::Model,
    steps: &'a Steps<S, R, H>,
    id: &'a MeetingId,
    press: Option<&'a Button>,
    task: &'a ResolvedTask,
    turns: &'a [Turn],
    held_back: &'a AtomicBool,
}

impl<S: MeetingStore, R: MeetingReader, H: StepsHost> LanguageModel for Guarded<'_, S, R, H> {
    fn provider(&self) -> &str {
        self.model.provider()
    }

    fn model(&self) -> &str {
        self.model.model()
    }

    async fn stream(
        &self,
        request: &Request<'_>,
        on_event: &mut (dyn FnMut(Event) + Send),
    ) -> Result<(), Error> {
        if self.steps.host.waits(self.id) {
            self.held_back.store(true, Ordering::Relaxed);
            return Err(failed("the user is asked whether to delete it"));
        }
        if self.steps.service(self.id, self.press)?.as_ref() != Some(self.task) {
            return Err(failed("the service that may read has changed"));
        }
        if self.steps.store.turns(self.id)? != self.turns {
            return Err(failed("the text has changed"));
        }
        let answer = self.model.stream(request, on_event);
        tokio::time::timeout(LONGEST_ANSWER, answer)
            .await
            .unwrap_or_else(|_| {
                Err(Error {
                    kind: ErrorKind::Network,
                    message: format!("{} did not answer in time", self.model.provider()),
                })
            })
    }

    fn forces_call(&self, request: &Request<'_>) -> bool {
        self.model.forces_call(request)
    }

    async fn warm(&self) -> Result<(), Error> {
        self.model.warm().await
    }

    async fn check(&self) -> Result<(), Error> {
        self.model.check().await
    }
}

/// The day of the meeting, where it was held.
fn day(start: &NewMeeting) -> Result<Date, Error> {
    let at = OffsetDateTime::from_unix_timestamp(start.started_ms.div_euclid(1000));
    let offset = UtcOffset::from_whole_seconds(start.utc_offset_min.saturating_mul(60));
    match (at, offset) {
        (Ok(at), Ok(offset)) => Ok(at.to_offset(offset).date()),
        _ => Err(failed("the meeting has no real date")),
    }
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}

fn failed(what: &str) -> Error {
    Error {
        kind: ErrorKind::Other,
        message: format!("meeting: {what}"),
    }
}
