//! Voice edits, slice 2: the copy fallback that reads a selection with Cmd+C when the app does
//! not say what is selected, and the clipboard put back afterwards
//! (`specs/151-voice-edits/spec.md`, R-7, R-8, R-20, AC-5). Fakes only: no real clipboard.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use hyperme_core::traits::{Error, Inserter};
use hyperme_platform::paste::{ClipboardInserter, Item, Keystrokes, PLAIN_TEXT, Pasteboard};

/// A clipboard in memory, with macOS's change count.
#[derive(Default)]
struct Board {
    state: Mutex<(i64, Vec<Item>)>,
}

impl Board {
    fn holding(items: Vec<Item>) -> Arc<Self> {
        let board = Arc::new(Board::default());
        *board.state.lock().unwrap() = (1, items);
        board
    }

    fn put(&self, items: Vec<Item>) {
        let mut state = self.state.lock().unwrap();
        state.0 += 1;
        state.1 = items;
    }

    fn items(&self) -> Vec<Item> {
        self.state.lock().unwrap().1.clone()
    }
}

fn text_item(text: &str) -> Item {
    vec![(PLAIN_TEXT.to_owned(), text.as_bytes().to_vec())]
}

/// What the user had copied: rich text with several types, and an image.
fn users_items() -> Vec<Item> {
    vec![
        vec![
            (PLAIN_TEXT.to_owned(), b"user's text".to_vec()),
            ("public.rtf".to_owned(), b"{\\rtf1 user's text}".to_vec()),
        ],
        vec![("public.png".to_owned(), vec![0x89, b'P', b'N', b'G'])],
    ]
}

impl Pasteboard for Board {
    fn change_count(&self) -> i64 {
        self.state.lock().unwrap().0
    }
    fn save(&self) -> Vec<Item> {
        self.items()
    }
    fn write_text(&self, text: &str) -> Result<i64, Error> {
        self.put(vec![text_item(text)]);
        Ok(self.change_count())
    }
    fn restore(&self, items: &[Item]) -> Result<(), Error> {
        self.put(items.to_vec());
        Ok(())
    }
}

/// The frontmost app: on Cmd+C it copies `selection`, if it has one; it records each shortcut.
struct App {
    board: Arc<Board>,
    selection: Option<Vec<Item>>,
    log: Arc<Mutex<Vec<String>>>,
    /// A slow app copies this long after Cmd+C.
    late: Option<Duration>,
}

impl Keystrokes for App {
    fn paste_shortcut(&self) -> Result<(), Error> {
        let pasted = self.board.items();
        self.log.lock().unwrap().push(format!(
            "paste {}",
            String::from_utf8_lossy(&pasted[0][0].1)
        ));
        Ok(())
    }
    fn copy_shortcut(&self) -> Result<(), Error> {
        self.log.lock().unwrap().push("copy".to_owned());
        if let Some(items) = &self.selection {
            match self.late {
                None => self.board.put(items.clone()),
                Some(after) => {
                    let (board, items) = (self.board.clone(), items.clone());
                    std::thread::spawn(move || {
                        std::thread::sleep(after);
                        board.put(items);
                    });
                }
            }
        }
        Ok(())
    }
}

type Log = Arc<Mutex<Vec<String>>>;

fn inserter(selection: Option<&str>) -> (ClipboardInserter<Board, App>, Arc<Board>, Log) {
    let board = Board::holding(users_items());
    let log = Log::default();
    let app = App {
        board: board.clone(),
        selection: selection.map(|s| vec![text_item(s)]),
        log: log.clone(),
        late: None,
    };
    (
        ClipboardInserter::new(board.clone(), app, Duration::from_millis(20)),
        board,
        log,
    )
}

const WAIT: Duration = Duration::from_millis(150);

/// AC-5 (R-7, R-20): Cmd+C reads the selection; after the edit is pasted, the clipboard holds
/// the user's original items, every type intact, not the copied selection nor the edit.
#[tokio::test]
async fn ac5_copy_reads_the_selection_and_the_paste_restores_the_users_clipboard() {
    let (mut inserter, board, log) = inserter(Some("A long selected sentence."));
    let text = inserter.copy_selection(WAIT).await;
    assert_eq!(text.as_deref(), Some("A long selected sentence."));
    inserter.paste("Short.").await.unwrap();
    inserter.wait_for_restore();
    assert_eq!(board.items(), users_items());
    assert_eq!(*log.lock().unwrap(), ["copy", "paste Short."]);
}

/// AC-5 (R-8): the clipboard does not change within the wait: no selection, and the clipboard is
/// untouched (no write, no restore).
#[tokio::test]
async fn ac5_no_change_within_the_wait_is_no_selection_and_touches_nothing() {
    let (mut inserter, board, log) = inserter(None);
    let before = board.change_count();
    let start = Instant::now();
    assert_eq!(inserter.copy_selection(WAIT).await, None);
    let waited = start.elapsed();
    assert!(waited >= WAIT, "{waited:?}");
    assert!(waited < WAIT * 3, "{waited:?}");
    inserter.restore_clipboard();
    assert_eq!(board.change_count(), before);
    assert_eq!(board.items(), users_items());
    assert_eq!(*log.lock().unwrap(), ["copy"]);
}

/// R-20, R-25: an edit that ends without a paste (error, Esc, not an edit) puts the user's
/// clipboard back.
#[tokio::test]
async fn an_edit_without_a_paste_puts_the_clipboard_back() {
    let (mut inserter, board, _) = inserter(Some("Selected."));
    inserter.copy_selection(WAIT).await.unwrap();
    assert_ne!(board.items(), users_items());
    inserter.restore_clipboard();
    assert_eq!(board.items(), users_items());
}

/// R-20 (Phase 1 AC-13): something else copied during the edit: it is left alone.
#[tokio::test]
async fn a_clipboard_written_by_another_app_meanwhile_is_left_alone() {
    let (mut inserter, board, _) = inserter(Some("Selected."));
    inserter.copy_selection(WAIT).await.unwrap();
    board.put(vec![text_item("copied elsewhere")]);
    inserter.restore_clipboard();
    assert_eq!(board.items(), vec![text_item("copied elsewhere")]);
}

/// A copy with no plain text (an image selected) is not a selection; the clipboard goes back.
#[tokio::test]
async fn a_copy_without_text_is_no_selection() {
    let board = Board::holding(users_items());
    let app = App {
        board: board.clone(),
        selection: Some(vec![vec![("public.png".to_owned(), vec![1, 2, 3])]]),
        log: Log::default(),
        late: None,
    };
    let mut inserter = ClipboardInserter::new(board.clone(), app, Duration::from_millis(20));
    assert_eq!(inserter.copy_selection(WAIT).await, None);
    assert_eq!(board.items(), users_items());
}

/// R-8, R-20 (review of PR 321): a slow app that answers Cmd+C after the wait must not leave
/// the selection on the user's clipboard: within the grace period the copy is undone.
#[tokio::test]
async fn a_late_copy_after_the_wait_is_put_back() {
    let board = Board::holding(users_items());
    let app = App {
        board: board.clone(),
        selection: Some(vec![text_item("late selection")]),
        log: Log::default(),
        late: Some(Duration::from_millis(200)),
    };
    let mut inserter = ClipboardInserter::new(board.clone(), app, Duration::from_millis(20));
    assert_eq!(inserter.copy_selection(WAIT).await, None);
    tokio::time::sleep(Duration::from_millis(250)).await;
    assert_eq!(board.items(), users_items());
}

/// R-8: a write of ours after the timeout (the next dictation's paste) is never undone by the
/// late-copy watch.
#[tokio::test]
async fn a_paste_after_the_timeout_is_not_undone() {
    let board = Board::holding(users_items());
    let app = App {
        board: board.clone(),
        selection: None,
        log: Log::default(),
        late: None,
    };
    // The paste's own restore waits a second, past the check below.
    let mut inserter = ClipboardInserter::new(board.clone(), app, Duration::from_secs(1));
    assert_eq!(inserter.copy_selection(WAIT).await, None);
    inserter.paste("Next dictation.").await.unwrap();
    tokio::time::sleep(Duration::from_millis(60)).await;
    assert_eq!(board.items(), vec![text_item("Next dictation.")]);
}
