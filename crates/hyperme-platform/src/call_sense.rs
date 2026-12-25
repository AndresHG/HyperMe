//! Which apps use the microphone and which play sound (specs/1293-meetings, R-10, R-11): the
//! platform's side of [`hyperme_core::call_sense`]. It opens no stream and needs no permission.
//!
//! One thread waits for macOS's notices and reads the state again after each, so it costs nothing
//! while nothing changes. It has a timer only while a meeting asks for one, and for a few tries
//! after a reading that failed. The system's calls sit
//! behind [`AudioProcesses`], so tests run on a script; macOS's are in [`macos`], and there are
//! none for other systems yet.

#[cfg(target_os = "macos")]
pub mod macos;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use hyperme_core::call_sense::{At, CallSense, Cause, ProcessUse, Reading, Senses};
use tokio::sync::watch;

/// How often the state is read while a meeting asks for it (R-11).
const CHECK_EVERY: Duration = Duration::from_secs(2);

/// How many times it tries again by itself, with no meeting, when it cannot read: after
/// [`CHECK_EVERY`], then twice as long each time. Then only a notice wakes it, since on a macOS
/// that has no such list it would go on for ever.
const TRIES_AT_REST: u32 = 5;

/// The number the system gives a process that is a client of its sound service.
pub type ObjectId = u32;

/// Why the system did not answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// It says there is no such process any more.
    Gone,
    /// Its status code.
    Failed(i32),
}

/// What the system says has changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Notice {
    /// The list of processes.
    List,
    /// The sound service started again: its numbers and our listeners mean nothing now.
    Restarted,
    Process(ObjectId),
}

/// Hands a notice over. It may be called on any thread, also after its listener was dropped.
pub type Tell = Arc<dyn Fn(Notice) + Send + Sync>;

/// What does not change while a process lives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Who {
    pub pid: u32,
    pub bundle_id: Option<String>,
    /// HyperMe itself, or another copy of it.
    pub ours: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Use {
    pub microphone: bool,
    pub sound: bool,
}

/// The system's calls about the processes that use sound.
pub trait AudioProcesses: Send + 'static {
    /// Listens until it is dropped.
    type Listener: Send;

    /// A clock that goes on while the computer sleeps.
    fn now(&self) -> At;
    fn list(&self) -> Result<Vec<ObjectId>, Refusal>;
    fn who(&self, process: ObjectId) -> Result<Who, Refusal>;
    fn uses(&self, process: ObjectId) -> Result<Use, Refusal>;
    fn listen_to_list(&self, tell: Tell) -> Result<Self::Listener, Refusal>;
    fn listen_to(&self, process: ObjectId, tell: Tell) -> Result<Self::Listener, Refusal>;
}

enum Message {
    Notice(Notice),
    CheckOften,
    CheckLess,
    Stop,
}

/// The sensor. Its thread starts with the first reader, who gets "cannot read" until the first
/// reading, and ends when this is dropped. Readers that are left then get "cannot read" too.
pub struct ProcessSense<P: AudioProcesses> {
    inbox: Sender<Message>,
    readings: Arc<watch::Sender<Arc<Reading>>>,
    /// What the thread takes when it starts.
    waiting: Mutex<Option<(Watcher<P>, Receiver<Message>)>>,
}

impl<P: AudioProcesses> std::fmt::Debug for ProcessSense<P> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ProcessSense").finish_non_exhaustive()
    }
}

impl<P: AudioProcesses> ProcessSense<P> {
    pub fn over(processes: P) -> Self {
        Self::checking_every(processes, CHECK_EVERY)
    }

    fn checking_every(processes: P, every: Duration) -> Self {
        let (inbox, messages) = channel();
        let senses = Senses::new(processes.now());
        let readings = Arc::new(watch::Sender::new(Arc::new(senses.reading().clone())));
        let notices = inbox.clone();
        let watcher = Watcher {
            processes,
            every,
            tell: Arc::new(move |notice| {
                let _ = notices.send(Message::Notice(notice));
            }),
            list: None,
            known: BTreeMap::new(),
            holders: BTreeSet::new(),
            failure_logged: false,
            senses,
            readings: Arc::clone(&readings),
        };
        ProcessSense {
            inbox,
            readings,
            waiting: Mutex::new(Some((watcher, messages))),
        }
    }

    fn start(&self) {
        let waiting = self
            .waiting
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        if let Some((watcher, messages)) = waiting {
            // With no thread the readers keep "cannot read".
            let _ = std::thread::Builder::new()
                .name("call-sense".to_owned())
                .spawn(move || watcher.run(&messages));
        }
    }
}

impl<P: AudioProcesses> CallSense for ProcessSense<P> {
    fn subscribe(&self) -> watch::Receiver<Arc<Reading>> {
        self.start();
        self.readings.subscribe()
    }

    fn check_often(&self) -> Box<dyn Send + Sync> {
        self.start();
        let _ = self.inbox.send(Message::CheckOften);
        Box::new(Checks(self.inbox.clone()))
    }
}

impl<P: AudioProcesses> Drop for ProcessSense<P> {
    fn drop(&mut self) {
        // Not waited for: the thread may be inside a call that the system is slow to answer.
        let _ = self.inbox.send(Message::Stop);
    }
}

/// Kept for as long as a meeting wants the readings every 2 seconds.
struct Checks(Sender<Message>);

impl Drop for Checks {
    fn drop(&mut self) {
        let _ = self.0.send(Message::CheckLess);
    }
}

/// A process whose changes we hear of.
struct Known<L> {
    who: Who,
    /// None for HyperMe's own: its use never counts, so a dictation wakes nothing here.
    _listener: Option<L>,
}

/// What came in since the last reading.
#[derive(Default)]
struct Heard {
    list: bool,
    pids: Vec<u32>,
}

/// The thread's side.
struct Watcher<P: AudioProcesses> {
    processes: P,
    every: Duration,
    tell: Tell,
    list: Option<P::Listener>,
    known: BTreeMap<ObjectId, Known<P::Listener>>,
    /// The processes that used the microphone at the last reading.
    holders: BTreeSet<u32>,
    failure_logged: bool,
    senses: Senses,
    readings: Arc<watch::Sender<Arc<Reading>>>,
}

impl<P: AudioProcesses> Watcher<P> {
    fn run(mut self, messages: &Receiver<Message>) {
        let mut meetings = 0_usize;
        let mut check_at: Option<Instant> = None;
        let mut tries = 0;
        let mut try_at: Option<Instant> = None;
        self.read(
            &Heard {
                list: true,
                ..Heard::default()
            },
            false,
        );
        loop {
            if meetings > 0 || matches!(self.senses.reading(), Reading::Apps(_)) {
                tries = 0;
                try_at = None;
            } else if try_at.is_none() && tries < TRIES_AT_REST {
                try_at = Some(Instant::now() + self.every * 2_u32.pow(tries));
                tries += 1;
            }
            let mut next = match check_at.or(try_at) {
                None => match messages.recv() {
                    Ok(message) => Some(message),
                    Err(_) => return,
                },
                Some(at) => {
                    match messages.recv_timeout(at.saturating_duration_since(Instant::now())) {
                        Ok(message) => Some(message),
                        Err(RecvTimeoutError::Timeout) => None,
                        Err(RecvTimeoutError::Disconnected) => return,
                    }
                }
            };
            // One change brings several notices: one reading answers all that are here.
            let mut heard = Heard::default();
            while let Some(message) = next {
                match message {
                    Message::Stop => return,
                    Message::CheckOften => {
                        meetings += 1;
                        check_at.get_or_insert_with(Instant::now);
                    }
                    Message::CheckLess => {
                        meetings -= 1;
                        if meetings == 0 {
                            check_at = None;
                        }
                    }
                    Message::Notice(notice) => {
                        if notice == Notice::Restarted {
                            // Our listeners go with it, so the tries are what is left.
                            tries = 0;
                            try_at = None;
                        }
                        self.hear(notice, &mut heard);
                    }
                }
                next = messages.try_recv().ok();
            }
            if try_at.is_some_and(|at| at <= Instant::now()) {
                try_at = None;
                heard.list = true;
            }
            let check = check_at.is_some_and(|at| at <= Instant::now());
            if check || heard.list || !heard.pids.is_empty() {
                self.read(&heard, check);
            }
            if check {
                check_at = Some(Instant::now() + self.every);
            }
        }
    }

    fn hear(&mut self, notice: Notice, heard: &mut Heard) {
        match notice {
            Notice::Process(id) => match self.known.get(&id) {
                Some(known) => heard.pids.push(known.who.pid),
                None => heard.list = true,
            },
            Notice::List => heard.list = true,
            Notice::Restarted => {
                self.known.clear();
                self.list = None;
                heard.list = true;
            }
        }
    }

    fn read(&mut self, heard: &Heard, check: bool) {
        // Taken before the reading: whoever has let go by now did so before this.
        let now = self.processes.now();
        // One failure is not an answer: a meeting would end, or ask, for nothing.
        let processes = self.try_read().or_else(|| self.try_read());
        let holders: BTreeSet<u32> = processes
            .iter()
            .flatten()
            .filter(|p| p.microphone)
            .map(|p| p.pid)
            .collect();
        // Of several notices, the one of a process that has just let go says the most.
        let let_go = |pid: &&u32| self.holders.contains(pid) && !holders.contains(pid);
        let cause = match heard.pids.iter().find(let_go).or(heard.pids.first()) {
            Some(&pid) => Cause::Notice { pid },
            None if heard.list => Cause::ListChanged,
            None => Cause::Check,
        };
        let changed = self.senses.read(now, cause, processes.as_deref());
        self.holders = holders;
        if changed || check {
            self.readings
                .send_replace(Arc::new(self.senses.reading().clone()));
        }
    }

    /// Every process now, or `None` if the system could not say it of all of them.
    fn try_read(&mut self) -> Option<Vec<ProcessUse>> {
        // Each listener is there before what it watches is read, so no change falls in between.
        if self.list.is_none() {
            self.list = Some(self.processes.listen_to_list(self.tell.clone()).ok()?);
        }
        let listed = self.processes.list().ok()?;
        self.known.retain(|id, _| listed.contains(id));
        let mut alive = Vec::with_capacity(listed.len());
        let mut failure = None;
        for id in listed {
            match self.read_one(id) {
                Ok(process) => alive.push(process),
                Err(Refusal::Gone) => {
                    self.known.remove(&id);
                }
                // The others are still read, so that each has its listener.
                Err(Refusal::Failed(status)) => failure = Some(status),
            }
        }
        if let Some(status) = failure {
            if !self.failure_logged {
                self.failure_logged = true;
                tracing::warn!(status, "call sense: a process could not be read");
            }
            return None;
        }
        // We are on the list ourselves, so with nobody on it the service is down. That is not
        // "nobody is calling".
        (!alive.is_empty()).then_some(alive)
    }

    fn read_one(&mut self, id: ObjectId) -> Result<ProcessUse, Refusal> {
        if !self.known.contains_key(&id) {
            let who = self.processes.who(id)?;
            let listener = if who.ours {
                None
            } else {
                Some(self.processes.listen_to(id, self.tell.clone())?)
            };
            let known = Known {
                who,
                _listener: listener,
            };
            self.known.insert(id, known);
        }
        let Use { microphone, sound } = self.processes.uses(id)?;
        let Who {
            pid,
            bundle_id,
            ours,
        } = self.known[&id].who.clone();
        Ok(ProcessUse {
            pid,
            bundle_id,
            ours,
            microphone,
            sound,
        })
    }
}

impl<P: AudioProcesses> Drop for Watcher<P> {
    /// Also when the thread panics: nobody may be left with an old reading that looks true.
    fn drop(&mut self) {
        self.known.clear();
        self.list = None;
        let since = self.processes.now();
        if self.senses.read(since, Cause::Check, None) {
            self.readings
                .send_replace(Arc::new(self.senses.reading().clone()));
        }
    }
}

#[cfg(test)]
mod tests;
