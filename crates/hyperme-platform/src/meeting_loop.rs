//! The thread that records meetings (specs/1293-meetings, R-1, R-7, R-12, R-16). It owns the
//! [`Recorder`], gives it what comes to its [`Inbox`], and calls it again when it asked to be.
//! Portable code, over any [`MeetingCapture`].
//!
//! **The costly failure is going on after the Mac was left.** After a sleep, whatever is handled
//! first finds the hours that passed. So the clock is read before the inbox is looked at, and an
//! [`Input::MacLeft`] that waits there goes before the rest.
//!
//! Where nothing can record, the [`Waiting`] end is dropped: every yes is then refused, and there
//! is nothing for a sign to show.

use std::collections::VecDeque;
use std::fmt;
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};

use hyperme_core::call_sense::{At, Reading};
use hyperme_core::meeting_recorder::{
    DEADLINE, Input, MeetingCapture, MeetingFiles, Recorder, Shown, Told,
};
use hyperme_core::traits::{Error, ErrorKind};
use tokio::sync::watch;

use crate::meeting_capture::Dictating;

#[derive(Debug)]
struct Message {
    input: Input,
    done: Option<Sender<()>>,
}

type Seen = Arc<Mutex<Option<Shown>>>;

/// Where everybody gives the recorder what happened: the cards, the sign, the page, the streams,
/// the sensor and the Mac.
#[derive(Debug, Clone)]
pub struct Inbox {
    messages: Sender<Message>,
    seen: Seen,
}

/// The other end, until there is a recorder to [`Waiting::start`]. What is given before waits.
#[derive(Debug)]
pub struct Waiting {
    messages: Receiver<Message>,
    seen: Seen,
}

pub fn inbox() -> (Inbox, Waiting) {
    let (to, messages) = channel();
    let seen = Seen::default();
    let inbox = Inbox {
        messages: to,
        seen: seen.clone(),
    };
    (inbox, Waiting { messages, seen })
}

/// Gives the recorder what the call sensor reads: the reading there is, then each new one, so that a
/// hang-up reaches it (R-11, R-12). It never waits for the recorder. One reading may take the place of
/// another nobody took yet: the rules go by the state. Ends at the first reading with no recorder.
pub async fn follow(mut readings: watch::Receiver<Arc<Reading>>, inbox: Inbox) {
    loop {
        let reading = readings.borrow_and_update().clone();
        if inbox.give(Input::Sense(reading)).is_err() || readings.changed().await.is_err() {
            return;
        }
    }
}

/// Holds something for as long as anything is recorded: what keeps the Mac and its screen awake
/// (R-17). Dropped with the recorder's thread, however that ends.
pub struct Awake<T> {
    take: Box<dyn FnMut() -> Option<T> + Send>,
    held: Option<T>,
}

impl<T> fmt::Debug for Awake<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Awake")
            .field("held", &self.held.is_some())
            .finish_non_exhaustive()
    }
}

impl<T> Awake<T> {
    /// `take` gives what is held, which lets go when it is dropped; `None` when it cannot, and it
    /// is asked again at the next change.
    pub fn new(take: impl FnMut() -> Option<T> + Send + 'static) -> Self {
        Awake {
            take: Box::new(take),
            held: None,
        }
    }

    /// What the recorder shows changed; `None` when it is gone.
    pub fn seen(&mut self, shown: Option<&Shown>) {
        if !shown.is_some_and(|shown| shown.recording) {
            self.held = None;
        } else if self.held.is_none() {
            self.held = (self.take)();
        }
    }
}

fn failed(message: &str) -> Error {
    Error {
        kind: ErrorKind::Device,
        message: message.into(),
    }
}

fn not_ready() -> Error {
    failed("Recording is not ready yet.")
}

impl Inbox {
    /// An error when nothing can record: the card says it, and nothing starts.
    pub fn give(&self, input: Input) -> Result<(), Error> {
        self.send(input, None)
    }

    /// Comes back when it has been carried out. Not longer than the streams stay open with a
    /// recorder that hangs.
    pub fn give_and_wait(&self, input: Input) -> Result<(), Error> {
        let (done, carried_out) = channel();
        self.send(input, Some(done))?;
        carried_out.recv_timeout(DEADLINE).map_err(|e| match e {
            RecvTimeoutError::Timeout => failed("The recording did not answer in time."),
            RecvTimeoutError::Disconnected => not_ready(),
        })
    }

    fn send(&self, input: Input, done: Option<Sender<()>>) -> Result<(), Error> {
        self.messages
            .send(Message { input, done })
            .map_err(|_| not_ready())
    }

    /// What is to be seen now; `None` before anything happened, and once the recorder is gone.
    pub fn shown(&self) -> Option<Shown> {
        let seen = self.seen.lock().unwrap_or_else(PoisonError::into_inner);
        seen.clone()
    }
}

impl Waiting {
    /// Records from now on, on a thread of its own that ends with the last [`Inbox`]. `now` is the
    /// clock of [`At`]. `on` is called there after each change, so it must not wait for the inbox;
    /// the last time with `None`, when the recorder is gone, after a panic too. Before each call
    /// `dictating` is told whether a meeting is recorded (R-22).
    pub fn start<C, F>(
        self,
        recorder: Recorder<C, F>,
        dictating: Dictating,
        now: impl Fn() -> At + Send + 'static,
        on: impl FnMut(Option<&Shown>, Vec<Told>) + Send + 'static,
    ) -> Result<(), Error>
    where
        C: MeetingCapture + Send + 'static,
        F: MeetingFiles + Send + 'static,
    {
        std::thread::Builder::new()
            .name("hyperme-meeting".into())
            .spawn(move || self.run(recorder, dictating, now, on))
            .map(|_| ())
            .map_err(|_| not_ready())
    }

    pub(crate) fn run<C: MeetingCapture, F: MeetingFiles>(
        self,
        mut recorder: Recorder<C, F>,
        dictating: Dictating,
        now: impl Fn() -> At,
        mut on: impl FnMut(Option<&Shown>, Vec<Told>),
    ) {
        let mut on = |shown: Option<&Shown>, told: Vec<Told>| {
            dictating.seen(shown);
            on(shown, told);
        };
        let record = AssertUnwindSafe(|| self.record(&mut recorder, now, &mut on));
        let ended = catch_unwind(record);
        // In this order: the sign shows for as long as a stream may be open (R-7).
        // Letting go may panic too, and the sign must still go out.
        let ended = ended.and(catch_unwind(AssertUnwindSafe(|| drop(recorder))));
        *self.seen.lock().unwrap_or_else(PoisonError::into_inner) = None;
        on(None, vec![]);
        if let Err(panic) = ended {
            resume_unwind(panic);
        }
    }

    fn record<C: MeetingCapture, F: MeetingFiles>(
        &self,
        recorder: &mut Recorder<C, F>,
        now: impl Fn() -> At,
        on: &mut impl FnMut(Option<&Shown>, Vec<Told>),
    ) {
        let mut waiting = VecDeque::new();
        let mut last = None;
        loop {
            if waiting.is_empty() {
                let next = match recorder.next_at() {
                    Some(at) => self.messages.recv_timeout(at.saturating_sub(now())),
                    None => self.messages.recv().map_err(RecvTimeoutError::from),
                };
                match next {
                    Ok(message) => waiting.push_back(message),
                    Err(RecvTimeoutError::Timeout) => {}
                    Err(RecvTimeoutError::Disconnected) => return,
                }
            }
            // In this order: whatever is given this time had no notice waiting before it.
            let at = now();
            waiting.extend(self.messages.try_iter());
            let left = waiting
                .iter()
                .position(|message| matches!(message.input, Input::MacLeft { .. }));
            let Message { input, done } = waiting.remove(left.unwrap_or(0)).unwrap_or(Message {
                input: Input::Tick,
                done: None,
            });
            let told = recorder.handle(at, input);
            let shown = recorder.shown();
            if last.as_ref() != Some(&shown) || !told.is_empty() {
                let mut seen = self.seen.lock().unwrap_or_else(PoisonError::into_inner);
                *seen = Some(shown.clone());
                drop(seen);
                on(Some(&shown), told);
                last = Some(shown);
            }
            if let Some(done) = done {
                // Whoever asked may have stopped waiting.
                let _ = done.send(());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    /// #1588 AC-1, AC-2: the reading there is at the start and each one after it reach the recorder's
    /// inbox though nobody takes them, and it ends when the recorder is gone.
    #[tokio::test]
    async fn the_recorder_gets_what_the_sensor_reads() {
        let reading = |s| {
            Arc::new(Reading::Unreadable {
                since: Duration::from_secs(s),
            })
        };
        let (sensor, readings) = watch::channel(reading(0));
        let (inbox, waiting) = inbox();
        let following = tokio::spawn(follow(readings, inbox));
        for n in 0..3 {
            if n > 0 {
                sensor.send_replace(reading(n));
            }
            // The only other task: it runs until it waits.
            tokio::task::yield_now().await;
        }
        for n in 0..3 {
            let given = waiting.messages.try_recv().map(|message| message.input);
            assert!(
                matches!(given, Ok(Input::Sense(r)) if r == reading(n)),
                "{n}"
            );
        }
        assert!(!following.is_finished());
        drop(waiting);
        sensor.send_replace(reading(3));
        let ended = tokio::time::timeout(Duration::from_secs(5), following).await;
        ended.expect("it goes on with no recorder").unwrap();
    }
}
