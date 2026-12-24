//! Paste at the cursor through the clipboard (R-15, R-16): save what the clipboard holds, put
//! the text on it, send the paste shortcut, and a moment later put the old contents back,
//! unless something else has changed the clipboard in the meantime.
//!
//! [`ClipboardInserter`] is pure and tested on every OS against fakes; on macOS,
//! [`macos`] provides the real pasteboard and the Cmd+V keystroke.

#[cfg(target_os = "macos")]
pub mod macos;

use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use hyperme_core::traits::{Error, Inserter};

/// One clipboard item: each of its types with its data.
pub type Item = Vec<(String, Vec<u8>)>;

/// The system clipboard.
pub trait Pasteboard: Send + Sync + 'static {
    /// Goes up every time the clipboard's contents change.
    fn change_count(&self) -> i64;
    /// Every item on the clipboard, with all its types.
    fn save(&self) -> Vec<Item>;
    /// Replaces the contents with `text`; returns the change count after the write.
    fn write_text(&self, text: &str) -> Result<i64, Error>;
    /// Replaces the contents with `items` (none leaves the clipboard empty).
    fn restore(&self, items: &[Item]) -> Result<(), Error>;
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

/// How often the copy fallback looks at the clipboard while it waits (spec 151, design.md).
const COPY_POLL: Duration = Duration::from_millis(10);

/// A restore waiting to happen.
struct Pending {
    saved: Vec<Item>,
    /// The change count right after our write; any other value means someone else wrote.
    ours: i64,
    generation: u64,
}

/// How long apps get to read the clipboard after the paste shortcut before it is restored.
/// Apps read it asynchronously; slow ones (Electron, browsers) need a few hundred ms.
pub const RESTORE_AFTER: Duration = Duration::from_millis(500);

/// An [`Inserter`] that pastes through the clipboard and restores it afterwards.
pub struct ClipboardInserter<P, K> {
    board: Arc<P>,
    keys: K,
    restore_after: Duration,
    pending: Arc<Mutex<Option<Pending>>>,
    generation: u64,
    last_restore: Option<JoinHandle<()>>,
    /// A copy fallback that timed out, still watched for a late Cmd+C (spec 151, R-8): the
    /// generation it belongs to. Any write of ours cancels it, so ours is never undone.
    late: Arc<Mutex<Option<u64>>>,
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
            pending: Arc::default(),
            generation: 0,
            last_restore: None,
            late: Arc::default(),
        }
    }

    /// Blocks until the last scheduled restore has run or been skipped. For tests.
    pub fn wait_for_restore(&mut self) {
        if let Some(handle) = self.last_restore.take() {
            let _ = handle.join();
        }
    }

    /// What to put back after the next write: a pending restore's items if nothing else wrote
    /// since our last write, else what the clipboard holds now (R-16).
    fn users_clipboard(&self) -> Vec<Item> {
        let pending = self.pending.lock().unwrap_or_else(PoisonError::into_inner);
        match pending.as_ref() {
            Some(p) if self.board.change_count() == p.ours => p.saved.clone(),
            _ => self.board.save(),
        }
    }

    /// Spec 151, R-7, R-8: the copy fallback. See [`Inserter::copy_selection`].
    async fn copy_now(&mut self, wait: Duration) -> Option<String> {
        self.cancel_late();
        let saved = self.users_clipboard();
        let before = self.board.change_count();
        self.keys.copy_shortcut().ok()?;
        let until = Instant::now() + wait;
        while self.board.change_count() == before {
            if Instant::now() >= until {
                // R-8: nothing was written yet, so nothing is put back now. A slow app may
                // still copy late: for a grace period that copy is undone.
                self.watch_late(saved, before, wait * 2);
                return None;
            }
            tokio::time::sleep(COPY_POLL).await;
        }
        let ours = self.board.change_count();
        // The next paste, or `restore_clipboard`, puts the user's clipboard back. A new
        // generation stops an older restore that is still waiting.
        self.generation += 1;
        *self.pending.lock().unwrap_or_else(PoisonError::into_inner) = Some(Pending {
            saved,
            ours,
            generation: self.generation,
        });
        let text = plain_text(&self.board.save());
        if text.is_none() {
            // Something without text was copied (an image): not a selection to edit.
            self.restore_now();
        }
        text
    }

    /// Stops watching for a late copy, because we write to the clipboard now.
    fn cancel_late(&self) {
        self.late
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
    }

    /// Spec 151, R-8, R-20: after a copy fallback timed out, a Cmd+C the app answers within
    /// `grace` would leave the selection on the user's clipboard with nothing to restore it.
    /// A short thread watches for that change and puts `saved` back; it ends at the first
    /// change or after `grace`, and does nothing once any write of ours has cancelled it.
    fn watch_late(&mut self, saved: Vec<Item>, before: i64, grace: Duration) {
        self.generation += 1;
        let token = self.generation;
        *self.late.lock().unwrap_or_else(PoisonError::into_inner) = Some(token);
        let (board, late) = (self.board.clone(), self.late.clone());
        let mine = move |late: &Mutex<Option<u64>>| {
            let mut late = late.lock().unwrap_or_else(PoisonError::into_inner);
            (*late == Some(token)).then(|| late.take()).is_some()
        };
        let _ = std::thread::Builder::new()
            .name("late-copy".to_owned())
            .stack_size(64 * 1024)
            .spawn(move || {
                let until = Instant::now() + grace;
                while Instant::now() < until {
                    std::thread::sleep(COPY_POLL);
                    if board.change_count() != before {
                        if mine(&late) {
                            let _ = board.restore(&saved);
                        }
                        return;
                    }
                }
                mine(&late);
            });
    }

    /// Puts back a kept clipboard now, unless something else wrote to it since (R-20).
    fn restore_now(&mut self) {
        let taken = self
            .pending
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        if let Some(p) = taken
            && self.board.change_count() == p.ours
        {
            let _ = self.board.restore(&p.saved);
        }
    }

    fn paste_now(&mut self, text: &str) -> Result<(), Error> {
        self.cancel_late();
        // A restore still pending holds the user's own clipboard: keep that, not our last
        // dictation, unless the user has copied something since (R-16).
        let saved = {
            let mut pending = self.pending.lock().unwrap_or_else(PoisonError::into_inner);
            match pending.take() {
                Some(p) if self.board.change_count() == p.ours => p.saved,
                _ => self.board.save(),
            }
        };
        // Experiment #1299: which step of the paste waits.
        crate::perf_marks::mark("clipboard read");
        let ours = self.board.write_text(text)?;
        crate::perf_marks::mark("clipboard written");
        self.generation += 1;
        let generation = self.generation;
        *self.pending.lock().unwrap_or_else(PoisonError::into_inner) = Some(Pending {
            saved,
            ours,
            generation,
        });
        let sent = self.keys.paste_shortcut();
        crate::perf_marks::mark("shortcut sent");

        let (board, pending, wait) = (self.board.clone(), self.pending.clone(), self.restore_after);
        self.last_restore = Some(std::thread::spawn(move || {
            std::thread::sleep(wait);
            let mut pending = pending.lock().unwrap_or_else(PoisonError::into_inner);
            // A later paste took over this restore.
            if pending.as_ref().is_none_or(|p| p.generation != generation) {
                return;
            }
            let Some(p) = pending.take() else { return };
            // AC-13: if anything else wrote to the clipboard, leave it alone.
            if board.change_count() == p.ours {
                let _ = board.restore(&p.saved);
            }
        }));
        sent
    }
}

impl<P: Pasteboard, K: Keystrokes + Send + Sync> Inserter for ClipboardInserter<P, K> {
    async fn copy_selection(&mut self, wait: Duration) -> Option<String> {
        self.copy_now(wait).await
    }

    fn restore_clipboard(&mut self) {
        self.restore_now();
    }

    async fn paste(&mut self, text: &str) -> Result<(), Error> {
        self.paste_now(text)
    }

    /// R-31: the text stays on the clipboard; there is nothing to restore.
    async fn copy(&mut self, text: &str) -> Result<(), Error> {
        self.cancel_late();
        // A restore still pending would overwrite this copy.
        self.pending
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        self.board.write_text(text).map(|_| ())
    }
}
