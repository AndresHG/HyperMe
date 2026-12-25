//! Paste at the cursor through the clipboard (R-15, R-16): save what the clipboard holds, put
//! the text on it, send the paste shortcut, and a moment later put the old contents back,
//! unless something else has changed the clipboard in the meantime.
//!
//! [`ClipboardInserter`] is pure and tested on every OS against fakes; on macOS,
//! [`macos`] provides the real pasteboard and the Cmd+V keystroke.

#[cfg(target_os = "macos")]
pub mod macos;

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use hyperme_core::traits::{Error, Inserter};

/// One clipboard item: each of its types with its data.
pub type Item = Vec<(String, Vec<u8>)>;

/// Which of the user's devices may paste what HyperMe writes: macOS offers ordinary clipboard
/// contents to the other ones nearby (Universal Clipboard).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reach {
    /// Words that are there only for the moment of a paste, and a password put back.
    ThisMac,
    /// Words left there for the user, as anything they copy is.
    Nearby,
}

/// The system clipboard.
pub trait Pasteboard: Send + Sync + 'static {
    /// Goes up every time the clipboard's contents change.
    fn change_count(&self) -> i64;
    /// Every item on the clipboard, with all its types.
    fn save(&self) -> Vec<Item>;
    /// Replaces the contents with `text`, for the devices `reach` says; returns the change count
    /// after the write.
    fn write_text(&self, text: &str, reach: Reach) -> Result<i64, Error>;
    /// Replaces the contents with `items` (none leaves the clipboard empty), for the devices
    /// `reach` says.
    fn restore(&self, items: &[Item], reach: Reach) -> Result<(), Error>;
}

/// Sends the paste shortcut, and the copy shortcut, to the frontmost app.
pub trait Keystrokes {
    fn paste_shortcut(&self) -> Result<(), Error>;

    /// The copy shortcut, for an edit in an app that does not say what is selected (spec 151,
    /// R-7). Keystrokes that cannot send it fail, so no selection is read.
    fn copy_shortcut(&self) -> Result<(), Error> {
        Err(Error {
            kind: hyperme_core::traits::ErrorKind::Device,
            message: "cannot send the copy shortcut".to_owned(),
        })
    }
}

/// The plain text of the first clipboard item that has one.
fn plain_text(items: &[Item]) -> Option<String> {
    items.iter().find_map(|item| {
        item.iter()
            .find(|(kind, _)| kind == PLAIN_TEXT)
            .and_then(|(_, data)| String::from_utf8(data.clone()).ok())
    })
}

/// The plain-text type, `NSPasteboardTypeString`.
pub const PLAIN_TEXT: &str = "public.utf8-plain-text";

/// The type password managers add to what they copy (nspasteboard.org). It may hold no data.
pub const CONCEALED: &str = "org.nspasteboard.ConcealedType";

/// How often the copy fallback looks at the clipboard while it waits (spec 151, design.md).
const COPY_POLL: Duration = Duration::from_millis(10);

/// The user's clipboard, kept while HyperMe's own words are on it.
struct Pending {
    saved: Vec<Item>,
    /// The change count right after the last write; any other value means someone else wrote.
    ours: i64,
    generation: u64,
    /// When the paste's timer puts it back; none when an edit's copy fallback keeps it.
    due: Option<Instant>,
}

#[derive(Default)]
struct State {
    pending: Option<Pending>,
    /// Goes up with each paste or copy fallback, so an older one's timer never ends a newer one's
    /// wait.
    generation: u64,
    /// A copy fallback that timed out, still watched for a late Cmd+C (spec 151, R-8): the
    /// generation it belongs to. Any write of ours cancels it, so ours is never undone.
    late: Option<u64>,
    /// HyperMe is ending: nothing would put the user's clipboard back any more, so the clipboard
    /// is left alone (#1498).
    ending: bool,
}

impl State {
    /// An error once HyperMe is ending. Asked under the lock of the write it guards, so a paste
    /// is either put back by [`Restores::put_back_now`] or never made.
    fn open(&self) -> Result<(), Error> {
        if self.ending {
            return Err(Error {
                kind: hyperme_core::traits::ErrorKind::Device,
                message: "HyperMe is ending".to_owned(),
            });
        }
        Ok(())
    }
}

/// What HyperMe still has to put back on the clipboard. One for all inserters of one clipboard
/// ([`ClipboardInserter::sharing`]): a paste from the menu during a dictation's wait must know
/// that the clipboard holds the dictation, not something of the user's (#1390 AC-4).
#[derive(Clone, Default)]
pub struct Restores(Arc<Mutex<State>>);

impl std::fmt::Debug for Restores {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Restores").finish_non_exhaustive()
    }
}

impl Restores {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Puts the user's clipboard back at once, unless something else wrote to it since: HyperMe
    /// is quitting, and the wait would end with it (#1390 AC-6). From here on HyperMe pastes and
    /// copies nothing more, so call it only when it ends: a dictation still being written stays
    /// in History, to retry (#1498).
    pub fn put_back_now(&self, board: &impl Pasteboard) {
        let mut state = self.lock();
        state.ending = true;
        // A watch for a late copy would take this for one.
        state.late = None;
        put_back(state.pending.take(), board);
    }
}

/// Gives the user back what they had copied. macOS does not say whether their app kept it on this
/// Mac, so a password, known by its mark, goes back for this Mac only (#1473).
fn give_back(items: &[Item], board: &impl Pasteboard) {
    let concealed = items.iter().flatten().any(|(kind, _)| kind == CONCEALED);
    let reach = if concealed {
        Reach::ThisMac
    } else {
        Reach::Nearby
    };
    let _ = board.restore(items, reach);
}

/// AC-13: if anything else wrote to the clipboard, it is left alone.
fn put_back(pending: Option<Pending>, board: &impl Pasteboard) {
    if let Some(p) = pending
        && board.change_count() == p.ours
    {
        give_back(&p.saved, board);
    }
}

/// How long apps get to read the clipboard after the paste shortcut before it is restored.
/// A busy app acts on the shortcut late: 552 ms was seen in daily use, and at 500 ms the words
/// were lost (#1390). Until then a Cmd+V by hand pastes the dictation again.
pub const RESTORE_AFTER: Duration = Duration::from_secs(2);

/// An [`Inserter`] that pastes through the clipboard and restores it afterwards.
pub struct ClipboardInserter<P, K> {
    board: Arc<P>,
    keys: K,
    restore_after: Duration,
    restores: Restores,
    last_restore: Option<JoinHandle<()>>,
}

impl<P, K> std::fmt::Debug for ClipboardInserter<P, K> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ClipboardInserter")
            .field("restore_after", &self.restore_after)
            .finish_non_exhaustive()
    }
}

impl<P: Pasteboard, K: Keystrokes> ClipboardInserter<P, K> {
    pub fn new(board: Arc<P>, keys: K, restore_after: Duration) -> Self {
        ClipboardInserter {
            board,
            keys,
            restore_after,
            restores: Restores::default(),
            last_restore: None,
        }
    }

    /// Shares what is to be put back with every other inserter given the same `restores`.
    #[must_use]
    pub fn sharing(mut self, restores: &Restores) -> Self {
        self.restores = restores.clone();
        self
    }

    /// Blocks until the last scheduled restore has run or been skipped. For tests.
    pub fn wait_for_restore(&mut self) {
        if let Some(handle) = self.last_restore.take() {
            let _ = handle.join();
        }
    }

    /// Spec 151, R-7, R-8: the copy fallback. See [`Inserter::copy_selection`].
    async fn copy_now(&mut self, wait: Duration) -> Result<Option<String>, Error> {
        // Taken over from an earlier paste still waiting: its timer firing now would pass for
        // the app's copy, and the user's clipboard for the selection (#1390 AC-5).
        let (saved, before, generation, earlier, sent) = {
            let mut state = self.restores.lock();
            state.open()?;
            state.late = None;
            state.generation += 1;
            let before = self.board.change_count();
            let (saved, earlier) = match state.pending.take() {
                Some(p) if p.ours == before => (p.saved, Some((p.generation, p.due))),
                _ => (self.board.save(), None),
            };
            state.pending = Some(Pending {
                saved: saved.clone(),
                ours: before,
                generation: state.generation,
                due: None,
            });
            // Under the lock, so it never goes out after the end began (#1498).
            let sent = self.keys.copy_shortcut().is_ok();
            (saved, before, state.generation, earlier, sent)
        };
        let until = Instant::now() + wait;
        while sent && self.board.change_count() == before && Instant::now() < until {
            tokio::time::sleep(COPY_POLL).await;
        }

        let mut state = self.restores.lock();
        let Some(pending) = state.pending.take_if(|p| p.generation == generation) else {
            // The end began meanwhile, which is a refusal (#1498), or another paste of
            // HyperMe's came: the clipboard is its own now.
            state.open()?;
            return Ok(None);
        };
        let now = self.board.change_count();
        if now == before {
            // R-8: the app wrote nothing. A slow app may still copy late: for a grace period
            // that copy is undone.
            let mut seen = now;
            match earlier {
                // An earlier paste's words: its own timer has yet to run and ends its wait.
                Some((generation, Some(due))) if Instant::now() < due => {
                    state.pending = Some(Pending {
                        generation,
                        due: Some(due),
                        ..pending
                    });
                }
                Some(_) => {
                    put_back(Some(pending), &*self.board);
                    seen = self.board.change_count();
                }
                None => {}
            }
            if sent {
                self.watch_late(&mut state, saved, seen, wait * 2);
            }
            return Ok(None);
        }
        let pending = Pending {
            ours: now,
            ..pending
        };
        let text = plain_text(&self.board.save());
        if text.is_some() {
            // The next paste, or `restore_clipboard`, puts the user's clipboard back.
            state.pending = Some(pending);
        } else {
            // Something without text was copied (an image): not a selection to edit.
            put_back(Some(pending), &*self.board);
        }
        Ok(text)
    }

    /// Spec 151, R-8, R-20: after a copy fallback timed out, a Cmd+C the app answers within
    /// `grace` would leave the selection on the user's clipboard with nothing to restore it.
    /// A short thread watches for that change and puts `saved` back; it ends at the first
    /// change from `before` or after `grace`, and does nothing once any write of ours has
    /// cancelled it.
    fn watch_late(&self, state: &mut State, saved: Vec<Item>, before: i64, grace: Duration) {
        state.generation += 1;
        let token = state.generation;
        state.late = Some(token);
        let (board, restores) = (self.board.clone(), self.restores.clone());
        let _ = std::thread::Builder::new()
            .name("late-copy".to_owned())
            .stack_size(64 * 1024)
            .spawn(move || {
                let until = Instant::now() + grace;
                let mut changed = false;
                while !changed && Instant::now() < until {
                    std::thread::sleep(COPY_POLL);
                    changed = board.change_count() != before;
                }
                let mut state = restores.lock();
                if state.late.take_if(|late| *late == token).is_some() && changed {
                    give_back(&saved, &*board);
                }
            });
    }

    fn paste_now(&mut self, text: &str) -> Result<(), Error> {
        let (generation, sent) = {
            let mut state = self.restores.lock();
            state.open()?;
            state.late = None;
            // A restore still pending holds the user's own clipboard: keep that, not our last
            // dictation, unless the user has copied something since (R-16).
            let saved = match state.pending.take() {
                Some(p) if self.board.change_count() == p.ours => p.saved,
                _ => self.board.save(),
            };
            let ours = self.board.write_text(text, Reach::ThisMac)?;
            state.generation += 1;
            state.pending = Some(Pending {
                saved,
                ours,
                generation: state.generation,
                due: Some(Instant::now() + self.restore_after),
            });
            // Under the lock, so it never goes out after the end began (#1498).
            (state.generation, self.keys.paste_shortcut())
        };

        let (board, restores, wait) = (
            self.board.clone(),
            self.restores.clone(),
            self.restore_after,
        );
        self.last_restore = Some(std::thread::spawn(move || {
            std::thread::sleep(wait);
            let mut state = restores.lock();
            // `None` when a later paste or an edit's copy took over this restore.
            let pending = state.pending.take_if(|p| p.generation == generation);
            put_back(pending, &*board);
        }));
        sent
    }
}

impl<P: Pasteboard, K: Keystrokes + Send + Sync> Inserter for ClipboardInserter<P, K> {
    async fn copy_selection(&mut self, wait: Duration) -> Result<Option<String>, Error> {
        self.copy_now(wait).await
    }

    fn restore_clipboard(&mut self) {
        // Only what an edit's copy kept: a paste still waiting ends on its own time.
        // The lock is held until it is back: a paste in between would save the selection.
        let mut state = self.restores.lock();
        put_back(state.pending.take_if(|p| p.due.is_none()), &*self.board);
    }

    async fn paste(&mut self, text: &str) -> Result<(), Error> {
        self.paste_now(text)
    }

    /// R-31: the text stays on the clipboard; there is nothing to restore.
    async fn copy(&mut self, text: &str) -> Result<(), Error> {
        let mut state = self.restores.lock();
        state.open()?;
        state.late = None;
        // A restore still pending would overwrite this copy.
        state.pending = None;
        self.board.write_text(text, Reach::Nearby).map(|_| ())
    }
}
