//! Slice 8: paste at the cursor through the clipboard, and its restore. Tests cite the spec's
//! requirements and acceptance criteria (`specs/25-dictation-core/spec.md`).

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use hyperme_core::traits::{Error, Inserter};
use hyperme_platform::paste::{
    CONCEALED, ClipboardInserter, Item, Keystrokes, Pasteboard, Reach, Restores,
};

/// A clipboard in memory: its items and macOS's change count.
#[derive(Default)]
struct FakeBoard {
    state: Mutex<(i64, Vec<Item>)>,
    log: Mutex<Vec<String>>,
    reaches: Mutex<Vec<Reach>>,
}

impl FakeBoard {
    fn holding(text: &str) -> Arc<Self> {
        let board = Arc::new(FakeBoard::default());
        board.set(text);
        board
    }

    /// Another app copies something.
    fn set(&self, text: &str) {
        let mut state = self.state.lock().unwrap();
        state.0 += 1;
        state.1 = vec![vec![(
            "public.utf8-plain-text".to_owned(),
            text.as_bytes().to_vec(),
        )]];
    }

    fn text(&self) -> Option<String> {
        let state = self.state.lock().unwrap();
        let item = state.1.first()?;
        item.iter()
            .find(|(t, _)| t == "public.utf8-plain-text")
            .map(|(_, data)| String::from_utf8(data.clone()).unwrap())
    }

    fn items(&self) -> Vec<Item> {
        self.state.lock().unwrap().1.clone()
    }
}

impl Pasteboard for FakeBoard {
    fn change_count(&self) -> i64 {
        self.state.lock().unwrap().0
    }

    fn save(&self) -> Vec<Item> {
        self.items()
    }

    fn write_text(&self, text: &str, reach: Reach) -> Result<i64, Error> {
        self.set(text);
        self.reaches.lock().unwrap().push(reach);
        self.log.lock().unwrap().push(format!("write: {text}"));
        Ok(self.change_count())
    }

    fn restore(&self, items: &[Item], reach: Reach) -> Result<(), Error> {
        self.reaches.lock().unwrap().push(reach);
        let mut state = self.state.lock().unwrap();
        state.0 += 1;
        state.1 = items.to_vec();
        self.log.lock().unwrap().push("restore".to_owned());
        Ok(())
    }
}

/// Records each paste shortcut with what the clipboard held at that moment.
struct FakeKeys {
    board: Arc<FakeBoard>,
    pasted: Pasted,
}

impl Keystrokes for FakeKeys {
    fn paste_shortcut(&self) -> Result<(), Error> {
        self.pasted.lock().unwrap().push(self.board.text());
        Ok(())
    }
}

/// What the clipboard held at each paste shortcut.
type Pasted = Arc<Mutex<Vec<Option<String>>>>;

const RESTORE_AFTER: Duration = Duration::from_millis(30);

fn inserter(board: &Arc<FakeBoard>) -> (ClipboardInserter<FakeBoard, FakeKeys>, Pasted) {
    let pasted = Arc::new(Mutex::new(Vec::new()));
    let keys = FakeKeys {
        board: board.clone(),
        pasted: pasted.clone(),
    };
    (
        ClipboardInserter::new(board.clone(), keys, RESTORE_AFTER),
        pasted,
    )
}

/// R-15, R-16: the text is put on the clipboard, the paste shortcut is sent, and afterwards
/// the clipboard gets back what it held, every item and type.
#[tokio::test]
async fn pastes_through_the_clipboard_and_restores_it() {
    let board = FakeBoard::holding("what the user copied");
    {
        let mut state = board.state.lock().unwrap();
        state.1[0].push(("public.rtf".to_owned(), b"{\\rtf1 what}".to_vec()));
        state
            .1
            .push(vec![("public.png".to_owned(), vec![0x89, 0x50])]);
    }
    let before = board.items();
    let (mut inserter, pasted) = inserter(&board);

    inserter.paste("Hello team.").await.unwrap();
    assert_eq!(*pasted.lock().unwrap(), [Some("Hello team.".to_owned())]);
    inserter.wait_for_restore();
    assert_eq!(board.items(), before);
}

/// AC-13: when the clipboard changes between the paste and the restore, the app does not
/// overwrite it.
#[tokio::test]
async fn a_clipboard_changed_after_the_paste_is_left_alone() {
    let board = FakeBoard::holding("old");
    let (mut inserter, _) = inserter(&board);
    inserter.paste("Dictated text.").await.unwrap();
    board.set("copied by the user meanwhile");
    inserter.wait_for_restore();
    assert_eq!(
        board.text().as_deref(),
        Some("copied by the user meanwhile")
    );
    assert!(!board.log.lock().unwrap().contains(&"restore".to_owned()));
}

/// R-16: a second paste before the first restore keeps the user's original clipboard, not the
/// first dictation, and restores it once.
#[tokio::test]
async fn back_to_back_pastes_restore_the_original() {
    let board = FakeBoard::holding("original");
    let (mut inserter, pasted) = inserter(&board);
    inserter.paste("First.").await.unwrap();
    inserter.paste("Second.").await.unwrap();
    inserter.wait_for_restore();
    std::thread::sleep(RESTORE_AFTER * 2);
    assert_eq!(
        *pasted.lock().unwrap(),
        [Some("First.".to_owned()), Some("Second.".to_owned())]
    );
    assert_eq!(board.text().as_deref(), Some("original"));
    let restores = board
        .log
        .lock()
        .unwrap()
        .iter()
        .filter(|l| *l == "restore")
        .count();
    assert_eq!(restores, 1);
}

/// An empty clipboard is restored as empty.
#[tokio::test]
async fn an_empty_clipboard_stays_empty() {
    let board = Arc::new(FakeBoard::default());
    let (mut inserter, _) = inserter(&board);
    inserter.paste("Text.").await.unwrap();
    inserter.wait_for_restore();
    assert!(board.items().is_empty());
}

/// R-31: a retry in another app copies; the text stays on the clipboard, and a restore still
/// pending from an earlier paste does not overwrite it.
#[tokio::test]
async fn copy_leaves_the_text_and_cancels_a_pending_restore() {
    let board = FakeBoard::holding("original");
    let (mut inserter, pasted) = inserter(&board);
    inserter.paste("Pasted first.").await.unwrap();
    inserter.copy("Copied after a retry.").await.unwrap();
    inserter.wait_for_restore();
    assert_eq!(board.text().as_deref(), Some("Copied after a retry."));
    assert_eq!(
        pasted.lock().unwrap().len(),
        1,
        "copy sends no paste shortcut"
    );
}

/// #1467 AC-1, AC-2: a dictation is on the clipboard only to be pasted here, so the user's other
/// devices are not offered it; words left there for the user are theirs everywhere.
#[tokio::test]
async fn only_what_is_pasted_stays_on_this_mac() {
    let board = FakeBoard::holding("original");
    let (mut inserter, _) = inserter(&board);
    inserter.paste("Pasted.").await.unwrap();
    inserter.copy("Copied, not pasted.").await.unwrap();
    let reaches = board.reaches.lock().unwrap().clone();
    assert_eq!(reaches, [Reach::ThisMac, Reach::Nearby]);
}

/// #1473 AC-1, AC-3: a password goes back for this Mac only, with its mark; anything else the
/// user had copied goes back as they copied it.
#[tokio::test]
async fn only_a_password_is_put_back_for_this_mac_only() {
    for (mark, reach) in [
        (CONCEALED, Reach::ThisMac),
        ("org.nspasteboard.source", Reach::Nearby),
    ] {
        let board = FakeBoard::holding("copied before");
        // The mark may be on any item, and hold nothing.
        let marked = vec![(mark.to_owned(), Vec::new())];
        board.state.lock().unwrap().1.push(marked);
        let before = board.items();
        let (mut inserter, _) = inserter(&board);
        inserter.paste("Dictated.").await.unwrap();
        inserter.wait_for_restore();
        assert_eq!(board.items(), before);
        assert_eq!(board.reaches.lock().unwrap().last(), Some(&reach), "{mark}");
    }
}

/// #1390 AC-1: an app too busy to answer the paste shortcut at once, which reads the clipboard
/// 1.5 s later and is still pasting when it checks that nothing changed, gets the dictation.
/// With the delay the app itself uses.
#[tokio::test]
async fn a_busy_app_still_reads_the_dictation() {
    let board = FakeBoard::holding("old");
    let keys = FakeKeys {
        board: board.clone(),
        pasted: Pasted::default(),
    };
    let mut inserter =
        ClipboardInserter::new(board.clone(), keys, hyperme_platform::paste::RESTORE_AFTER);
    inserter.paste("Dictated text.").await.unwrap();
    let sent = board.change_count();

    std::thread::sleep(Duration::from_millis(1500));
    assert_eq!(board.text().as_deref(), Some("Dictated text."));
    assert_eq!(board.change_count(), sent, "changed while the app pasted");

    // AC-2: and the user's clipboard still comes back, within 2.5 s.
    inserter.wait_for_restore();
    assert!(hyperme_platform::paste::RESTORE_AFTER <= Duration::from_millis(2500));
    assert_eq!(board.text().as_deref(), Some("old"));
}

/// #1390 AC-4: a paste from another of HyperMe's actions while a dictation's restore still waits
/// ends with the user's own clipboard, and the first wait does not cut the second one short.
#[tokio::test]
async fn pastes_of_two_inserters_restore_the_users_clipboard() {
    const WAIT: Duration = Duration::from_millis(300);
    let board = FakeBoard::holding("the user's own");
    let restores = Restores::default();
    let shared = || {
        let keys = FakeKeys {
            board: board.clone(),
            pasted: Pasted::default(),
        };
        ClipboardInserter::new(board.clone(), keys, WAIT).sharing(&restores)
    };
    let (mut dictation, mut menu) = (shared(), shared());
    dictation.paste("Dictated text.").await.unwrap();
    std::thread::sleep(WAIT / 2);
    menu.paste("Pasted again.").await.unwrap();
    let sent = Instant::now();

    dictation.wait_for_restore();
    // On a very slow runner the second wait may be over too: then this moment says nothing.
    if sent.elapsed() < WAIT {
        assert_eq!(board.text().as_deref(), Some("Pasted again."), "too soon");
    }
    menu.wait_for_restore();
    assert_eq!(board.text().as_deref(), Some("the user's own"));
}

/// #1390 AC-3: dictate, copy something, dictate again, all inside the wait: the user's new copy
/// comes back, not the older one.
#[tokio::test]
async fn a_copy_between_two_pastes_is_what_comes_back() {
    let board = FakeBoard::holding("old");
    let (mut inserter, _) = inserter(&board);
    inserter.paste("First.").await.unwrap();
    board.set("new");
    inserter.paste("Second.").await.unwrap();
    inserter.wait_for_restore();
    assert_eq!(board.text().as_deref(), Some("new"));
}

/// #1390 AC-6: HyperMe quitting during the wait puts the user's clipboard back at once, unless
/// the user has copied something since.
#[tokio::test]
async fn quitting_during_the_wait_puts_the_clipboard_back() {
    for (copied, left) in [(None, "old"), (Some("new"), "new")] {
        let board = FakeBoard::holding("old");
        let restores = Restores::default();
        let keys = FakeKeys {
            board: board.clone(),
            pasted: Pasted::default(),
        };
        let mut inserter =
            ClipboardInserter::new(board.clone(), keys, Duration::from_secs(60)).sharing(&restores);
        inserter.paste("Dictated text.").await.unwrap();
        if let Some(text) = copied {
            board.set(text);
        }
        restores.put_back_now(&*board);
        assert_eq!(board.text().as_deref(), Some(left));
    }
}

/// #1498 AC-1, AC-2: a dictation that finishes once HyperMe is ending is neither pasted nor
/// copied: nothing would be left to put the user's clipboard back.
#[tokio::test]
async fn nothing_is_pasted_or_copied_once_hyperme_is_ending() {
    let board = FakeBoard::holding("old");
    let restores = Restores::default();
    let (inserter, pasted) = inserter(&board);
    let mut inserter = inserter.sharing(&restores);
    restores.put_back_now(&*board);
    let before = board.change_count();

    assert!(inserter.paste("Dictated text.").await.is_err());
    assert!(inserter.copy("Dictated text.").await.is_err());
    inserter.wait_for_restore();
    assert_eq!(board.text().as_deref(), Some("old"));
    assert_eq!(board.change_count(), before, "the clipboard was written to");
    assert!(pasted.lock().unwrap().is_empty(), "a paste was sent");
}
