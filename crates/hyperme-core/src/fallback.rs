//! A fallback provider behind the main one (specs/96-provider-settings, design.md, "Fallback").
//! A wrapper, so the engine stays as it is: it calls one provider, and asks it afterwards
//! whether a fallback answered (R-27).

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use tokio::time::timeout;

use crate::audio::CAPTURE_RATE;
use crate::traits::{
    CleanupProvider, Error, ErrorKind, LiveSession, SpeechProvider, TextEditor, Transcript, Via,
};

/// The main provider, and a fallback with its name if one is set and ready (R-24a: a fallback
/// whose key is missing is never built, so it can neither block nor slow a dictation).
#[derive(Debug)]
pub struct Fallback<P> {
    main: P,
    fallback: Option<(P, Via)>,
    /// The fallback answered the last call.
    used: Mutex<Option<Via>>,
    /// The main provider answered the last cleanup with its limit (issue #1036).
    limited: AtomicBool,
}

impl<P> Fallback<P> {
    pub fn new(main: P, fallback: Option<(P, Via)>) -> Self {
        Fallback {
            main,
            fallback,
            used: Mutex::new(None),
            limited: AtomicBool::new(false),
        }
    }

    /// No fallback: the main provider alone.
    pub fn alone(main: P) -> Self {
        Self::new(main, None)
    }

    pub fn main(&self) -> &P {
        &self.main
    }

    /// The fallback's name, when one is set.
    pub fn fallback(&self) -> Option<&Via> {
        self.fallback.as_ref().map(|(_, via)| via)
    }

    fn mark(&self, via: Option<Via>) {
        *self.used.lock().unwrap_or_else(PoisonError::into_inner) = via;
    }
}

impl<C: CleanupProvider + Sync> Fallback<C> {
    /// Adds the user's dictionary to both prompts (spec 93, R-4).
    pub fn with_dictionary(self, line: &str) -> Self {
        self.set_dictionary(line);
        self
    }
}

impl<C: CleanupProvider + Sync> CleanupProvider for Fallback<C> {
    fn set_dictionary(&self, line: &str) {
        self.main.set_dictionary(line);
        if let Some((fallback, _)) = &self.fallback {
            fallback.set_dictionary(line);
        }
    }

    /// Only the main provider is warmed: the fallback is called only when needed (R-30). While
    /// the main provider's limit is on (issue #1036) the fallback is what answers, so it is the
    /// one warmed.
    async fn warm(&self) -> Result<(), Error> {
        match (self.main.warm().await, &self.fallback) {
            (Err(error), Some((fallback, _))) if error.kind == ErrorKind::Limited => {
                fallback.warm().await
            }
            (result, _) => result,
        }
    }

    /// R-24: an error from the main provider before its first piece of text sends the
    /// transcript to the fallback with the same `on_text`. The engine's deadline wraps this
    /// whole call, so the raw transcript stays the last resort (Phase 1 R-12, D-6).
    async fn clean(
        &self,
        raw: &str,
        app: Option<&str>,
        on_text: &mut (dyn FnMut(&str) + Send),
    ) -> Result<(), Error> {
        self.mark(None);
        self.limited.store(false, Ordering::Relaxed);
        let mut started = false;
        let result = {
            let mut first = |piece: &str| {
                if !piece.is_empty() {
                    started = true;
                }
                on_text(piece);
            };
            self.main.clean(raw, app, &mut first).await
        };
        if let Err(error) = &result {
            self.limited
                .store(error.kind == ErrorKind::Limited, Ordering::Relaxed);
        }
        match (result, &self.fallback) {
            (Err(_), Some((fallback, via))) if !started => {
                self.mark(Some(via.clone()));
                fallback.clean(raw, app, on_text).await
            }
            (result, _) => result,
        }
    }

    fn fallback_used(&self) -> Option<Via> {
        self.used
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn main_limited(&self) -> bool {
        self.limited.load(Ordering::Relaxed)
    }
}

/// Spec 151, R-25, R-26: an edit is pasted whole or not at all, so unlike a cleanup it can fall
/// back even after the main provider streamed part of an answer: the main provider's pieces are
/// kept here and passed on only when it finishes; if it fails at any point, they are dropped and
/// the fallback answers from the start. Reported through [`CleanupProvider::fallback_used`]. The
/// engine's edit deadline wraps the whole call.
impl<C: TextEditor + Sync> TextEditor for Fallback<C> {
    async fn edit(
        &self,
        instruction: &str,
        selection: &str,
        app: Option<&str>,
        on_text: &mut (dyn FnMut(&str) + Send),
    ) -> Result<(), Error> {
        self.mark(None);
        let Some((fallback, via)) = &self.fallback else {
            return self.main.edit(instruction, selection, app, on_text).await;
        };
        let mut kept = String::new();
        let result = self
            .main
            .edit(instruction, selection, app, &mut |piece: &str| {
                kept.push_str(piece);
            })
            .await;
        match result {
            Ok(()) => {
                on_text(&kept);
                Ok(())
            }
            Err(_) => {
                self.mark(Some(via.clone()));
                fallback.edit(instruction, selection, app, on_text).await
            }
        }
    }
}

/// A shared speech provider, so a fallback session can open the fallback itself on release
/// (R-26) without borrowing the providers it came from.
impl<S: SpeechProvider + Send + Sync> SpeechProvider for Arc<S> {
    type Session = S::Session;

    fn open(&self) -> impl std::future::Future<Output = Result<S::Session, Error>> + Send {
        (**self).open()
    }

    fn set_terms(&self, terms: &[String]) {
        (**self).set_terms(terms);
    }
}

impl<S> SpeechProvider for Fallback<S>
where
    S: SpeechProvider + Clone + Send + Sync,
    S::Session: Send,
{
    type Session = FallbackSession<S>;

    /// Both get the terms, so a fallback session that opens instead has them too (#1043).
    fn set_terms(&self, terms: &[String]) {
        self.main.set_terms(terms);
        if let Some((fallback, _)) = &self.fallback {
            fallback.set_terms(terms);
        }
    }

    /// R-25: if the main session cannot open, the fallback opens at once. The engine buffers
    /// the audio captured meanwhile and sends it to whichever session it gets, so none is lost.
    /// If both fail, the main provider's error is the one shown (Phase 1 R-19).
    async fn open(&self) -> Result<FallbackSession<S>, Error> {
        let spare = self.fallback.clone();
        match self.main.open().await {
            Ok(session) => Ok(FallbackSession {
                state: State::Main(session),
                sent: 0,
                saved: Vec::new(),
                spare,
            }),
            Err(error) => match spare {
                Some((fallback, via)) => match fallback.open().await {
                    Ok(session) => Ok(FallbackSession {
                        state: State::Fallback(session, via),
                        sent: 0,
                        saved: Vec::new(),
                        spare: None,
                    }),
                    Err(_) => Err(error),
                },
                None => Err(error),
            },
        }
    }
}

enum State<L> {
    Main(L),
    /// The session dropped mid-dictation: the audio is saved for the fallback (R-26), or, with
    /// none, the engine's history has it for Retry (#1481).
    Dropped(Error),
    Fallback(L, Via),
}

/// One dictation on the main speech provider, or on its fallback.
pub struct FallbackSession<S: SpeechProvider> {
    state: State<S::Session>,
    /// Samples given to the session so far.
    sent: usize,
    /// Every frame sent since key-down, kept only while a fallback is waiting: bounded by the
    /// maximum dictation length (design.md, "Budgets").
    saved: Vec<i16>,
    spare: Option<(S, Via)>,
}

impl<S: SpeechProvider> std::fmt::Debug for FallbackSession<S> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FallbackSession")
            .field("saved", &self.saved.len())
            .finish_non_exhaustive()
    }
}

/// How long 100 ms of audio may wait for the connection to take it (#1481). It waits only once the
/// system's buffer is full, so this is ten seconds in which next to nothing moved.
const STALLED: Duration = Duration::from_secs(10);
/// 100 ms, the most the providers put in one message.
const PIECE_SAMPLES: usize = SAMPLE_RATE / 10;
const SAMPLE_RATE: usize = CAPTURE_RATE as usize;
/// How long a session may take to finish, on top of the time its audio lasts (#1481). The
/// providers' own wait for the last words is shorter (30 s and up to 0.8 of that time), so this
/// ends only a closing message that is stuck.
const FINISH: Duration = Duration::from_secs(45);

/// A send that failed: the provider's error, or the connection took nothing for [`STALLED`].
enum Unsent {
    Failed(Error),
    Stalled,
}

fn stalled() -> Error {
    Error {
        kind: ErrorKind::Network,
        message: "the connection dropped: nothing more went through".to_owned(),
    }
}

/// Sends `pcm` in pieces, each within [`STALLED`]. A send cut there may be half out, so the
/// session is then only dropped, never used again.
async fn send_within<L: LiveSession>(session: &mut L, pcm: &[i16]) -> Result<(), Unsent> {
    for piece in pcm.chunks(PIECE_SAMPLES) {
        match timeout(STALLED, session.send_audio(piece)).await {
            Ok(sent) => sent.map_err(Unsent::Failed)?,
            Err(_) => return Err(Unsent::Stalled),
        }
    }
    Ok(())
}

fn lasts(samples: usize) -> Duration {
    Duration::from_secs((samples / SAMPLE_RATE) as u64)
}

/// Finishes a session that was sent `samples`, within [`FINISH`] and the time they last.
async fn finish_within<L: LiveSession>(session: L, samples: usize) -> Result<Transcript, Error> {
    timeout(FINISH + lasts(samples), session.finish())
        .await
        .unwrap_or_else(|_| Err(stalled()))
}

impl<S> LiveSession for FallbackSession<S>
where
    S: SpeechProvider + Send + Sync,
    S::Session: Send,
{
    async fn send_audio(&mut self, pcm: &[i16]) -> Result<(), Error> {
        if self.spare.is_some() {
            self.saved.extend_from_slice(pcm);
        }
        self.sent += pcm.len();
        let sent = match &mut self.state {
            State::Main(session) | State::Fallback(session, _) => send_within(session, pcm).await,
            State::Dropped(_) => Ok(()),
        };
        match sent {
            Ok(()) => Ok(()),
            // R-26: keep listening; the saved audio goes to the fallback on release.
            Err(Unsent::Failed(error)) if self.spare.is_some() => {
                self.state = State::Dropped(error);
                Ok(())
            }
            Err(Unsent::Failed(error)) => Err(error),
            // #1481: an outage never cuts off someone who is still talking, fallback or not:
            // without one the release then fails at once, with Retry.
            Err(Unsent::Stalled) => {
                self.state = State::Dropped(stalled());
                Ok(())
            }
        }
    }

    /// R-26: a main session that dropped, or failed on finish, hands the saved audio to the
    /// fallback as one stream. If the fallback fails too, the main error is the one shown.
    async fn finish(self) -> Result<Transcript, Error> {
        let FallbackSession {
            state,
            sent,
            saved,
            spare,
        } = self;
        let error = match state {
            State::Fallback(session, via) => {
                return finish_within(session, sent).await.map(|t| Transcript {
                    via: Some(via),
                    ..t
                });
            }
            State::Main(session) => match finish_within(session, sent).await {
                Ok(transcript) => return Ok(transcript),
                Err(error) => error,
            },
            State::Dropped(error) => error,
        };
        let Some((fallback, via)) = spare else {
            return Err(error);
        };
        let replay = async {
            let mut session = fallback.open().await?;
            let sending = send_within(&mut session, &saved);
            // Twice the length: a network at half the speed the audio needs still gets through.
            match timeout(FINISH + 2 * lasts(saved.len()), sending).await {
                Ok(Ok(())) => {}
                Ok(Err(Unsent::Failed(error))) => return Err(error),
                Ok(Err(Unsent::Stalled)) | Err(_) => return Err(stalled()),
            }
            finish_within(session, saved.len()).await
        };
        match replay.await {
            Ok(transcript) => Ok(Transcript {
                via: Some(via),
                ..transcript
            }),
            Err(_) => Err(error),
        }
    }
}

/// Counts fallbacks in a row per role, from finished dictation traces, for the notice that the
/// main provider keeps failing (R-28). It lives in the app, not the engine, and never changes a
/// setting.
#[derive(Debug, Default)]
pub struct FallbackStreak {
    speech: u32,
    cleanup: u32,
}

/// How many fallbacks in a row bring the notice.
pub const STREAK: u32 = 3;

impl FallbackStreak {
    /// Feeds one finished dictation or retry. Returns the roles whose fallback has just been
    /// used [`STREAK`] times in a row, once per streak.
    pub fn observe(&mut self, trace: &crate::trace::FinishedTrace) -> Vec<crate::config::Role> {
        use crate::config::Role;
        let root = trace.root();
        if !matches!(root.name("outcome"), Some("pasted" | "copied")) {
            return Vec::new();
        }
        let mut notice = Vec::new();
        let mut count = |n: &mut u32, used: Option<bool>, role| match used {
            Some(true) => {
                *n += 1;
                if *n == STREAK {
                    notice.push(role);
                }
            }
            Some(false) => *n = 0,
            None => {}
        };
        // Every pasted dictation had speech; cleanup only when it ran and did not end in the raw
        // transcript with no fallback, which says nothing about the main provider.
        count(
            &mut self.speech,
            Some(root.name("speech_via").is_some()),
            Role::Speech,
        );
        // A cleanup that met the main provider's limit is told by its own notice
        // ([`LimitSpell`], issue #1036), not as a provider that keeps failing.
        let cleanup = if root.bool("cleanup_limited") == Some(true) {
            None
        } else if root.name("cleanup_via").is_some() {
            Some(true)
        } else if trace.span(crate::trace::CLEANUP).is_some() && root.bool("fallback") != Some(true)
        {
            Some(false)
        } else {
            None
        };
        count(&mut self.cleanup, cleanup, Role::Cleanup);
        notice
    }
}

/// Issue #1036: a spell of the main cleanup provider's limit, from the first pasted dictation
/// whose cleanup met it until a cleanup by the main provider succeeds again. One notice per
/// spell. It lives in the app, as [`FallbackStreak`] does, and never changes a setting.
#[derive(Debug, Default)]
pub struct LimitSpell {
    on: bool,
}

/// The notice a limit spell brings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LimitNotice {
    /// A fallback cleaned the text.
    Fallback,
    /// No fallback did: the raw transcript was pasted.
    Raw,
}

impl LimitSpell {
    /// Feeds one finished dictation or retry. Returns the notice when a spell has just begun.
    pub fn observe(&mut self, trace: &crate::trace::FinishedTrace) -> Option<LimitNotice> {
        let root = trace.root();
        if !matches!(root.name("outcome"), Some("pasted" | "copied")) {
            return None;
        }
        if root.bool("cleanup_limited") == Some(true) {
            if std::mem::replace(&mut self.on, true) {
                return None;
            }
            return Some(if root.name("cleanup_via").is_some() {
                LimitNotice::Fallback
            } else {
                LimitNotice::Raw
            });
        }
        // The main provider cleaned this one: the spell is over.
        if trace.span(crate::trace::CLEANUP).is_some()
            && root.name("cleanup_via").is_none()
            && root.bool("fallback") != Some(true)
        {
            self.on = false;
        }
        None
    }
}
