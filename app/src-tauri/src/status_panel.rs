//! What one dictation status does to the pill's panel (issue 838): the part of the app's state
//! the status loop changes for it, and the loop's handling of one status through a small trait,
//! so a test drives it with state it builds. The loop itself (`runtime::show_statuses`) only
//! calls [`one_status`] and acts on the change it returns.

use hyperme_core::dictation::Status;

use crate::pill::{Change, View};
use crate::sheet_panel::{BoxPhase, Target};

/// The part of the app's state the status loop changes for one status: where the dictation's
/// words go, the ask box's microphone, the microphone it recorded from, and the card's waiting
/// message. Held in the app's state (`runtime::Shared`), under its lock.
#[derive(Default)]
pub(crate) struct StatusPanel {
    /// Where the running dictation's words go, fixed at its first status (R-23, issue 561): the
    /// ask box or a draft's Edit form when one held the keyboard then, else the app in front.
    /// Until it is idle (review of PR 461).
    pub(crate) dictation_target: Target,
    /// The ask box's microphone sent the dictation's key-down (spec 391, R-16): a second click
    /// sends its key-up. Until the engine is idle again.
    pub(crate) box_mic: bool,
    /// The microphone the last dictation recorded from, which Settings reads (#645); a change
    /// reloads the open Settings line (#723 AC-5).
    pub(crate) last_microphone: hyperme_platform::microphone::LastUsed,
    /// A dictation's message that a card on the panel kept from showing (issue 561, Q-1): it
    /// shows as its pill once the card closes; the next dictation drops it.
    pub(crate) card_message: Option<View>,
}

/// What the status loop does in the app for one status besides [`StatusPanel`]: the app's lock,
/// the field holding the keyboard, and the events to the pill's page. The app's is in
/// `runtime`; a test's records them.
pub(crate) trait StatusApp {
    /// Runs `f` under the app's lock with the panel's state, the kind of view on the panel, and
    /// `let_go`, which lets go of the keys a sheet or card on the panel holds and says whether it
    /// held any. The app's lock is not reentrant: inside `f` only [`StatusApp::held_field`] may
    /// be called, never a method that takes the lock.
    fn locked<T>(
        &self,
        f: impl FnOnce(&mut StatusPanel, Option<&'static str>, &mut dyn FnMut() -> bool) -> T,
    ) -> T;
    /// The field on the panel that holds the keyboard now (`Target::App` for none).
    fn held_field(&self) -> Target;
    /// The keys of a kept sheet or card were let go: its page shows clicks only.
    fn keys_released(&self);
    /// The ask box was used: the sheet's two quiet minutes start again (R-26).
    fn touch_sheet(&self);
    /// The line under the sheet's ask box; `failed`: it says why the dictation failed.
    fn ask_status(&self, line: String, failed: bool);
    /// How a dictation into the box or an Edit form goes.
    fn ask_phase(&self, phase: BoxPhase);
}

/// The status loop's handling of `status` on the panel. `idle_box`: at Idle, the target the
/// dictation had, taken when its flags cleared; `hyper_shown`: Hyper draws the dictation.
/// Returns the panel's change, for the loop to show, hide or keep.
pub(crate) fn one_status(
    app: &impl StatusApp,
    status: &Status,
    idle_box: Option<Target>,
    hyper_shown: bool,
) -> Change {
    // Spec 391, R-23, R-26, issue 561: the dictation's target is latched at Recording, so a
    // click elsewhere during the dictation never moves its words (review of PR 461).
    let (change, target, kind_is_sheet, released, line) = app.locked(|panel, kind, let_go| {
        if *status == Status::Recording {
            panel.dictation_target =
                crate::sheet_panel::latch(kind, app.held_field(), panel.box_mic);
        }
        let target = idle_box.unwrap_or(panel.dictation_target);
        let kind_is_sheet = kind == Some(crate::sheet_panel::KIND);
        // #1486 AC-9: Undo pastes into an app, so words meant for the box or an Edit form have
        // none; they wait in History.
        let status = match status {
            Status::CancelledKept { .. } if target != Target::App => &Status::Cancelled,
            status => status,
        };
        let (change, line) = crate::runtime::close_panel(
            status,
            kind,
            target == Target::AskBox,
            hyper_shown,
            &panel.last_microphone,
            &mut panel.card_message,
        );
        // Issue 561: the sheet or card stays, so the keys it holds let go at Recording: Esc
        // reaches only the engine and cancels the dictation, and a ↵ typed in the user's app
        // afterwards never acts on the card (spec 27 R-13). Clicks still work.
        let released = *status == Status::Recording && change == Change::Keep && let_go();
        (change, target, kind_is_sheet, released, line)
    });
    if released {
        app.keys_released();
    }
    if target == Target::AskBox && kind_is_sheet {
        app.touch_sheet();
    }
    if let Some(line) = line {
        app.ask_status(line, matches!(status, Status::Failed { .. }));
    }
    if target != Target::App {
        // The box's microphone and ↵, and the Edit form's Esc and ⌘↵, wait while words are on
        // their way into them (R-23, issue 561).
        app.ask_phase(crate::sheet_panel::box_phase(status));
    }
    change
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use hyperme_core::microphones::{Moved, Silent};

    use super::*;

    /// The app around the panel, as a test builds it: the view on the panel, whether its keys
    /// are held, the field with the keyboard, and what reached the page.
    struct FakeApp {
        panel: Mutex<StatusPanel>,
        kind: Option<&'static str>,
        keys_held: Mutex<bool>,
        held: Target,
        told: Mutex<Vec<String>>,
    }

    impl FakeApp {
        fn new(kind: &'static str, held: Target) -> Self {
            Self {
                panel: Mutex::default(),
                kind: Some(kind),
                keys_held: Mutex::new(true),
                held,
                told: Mutex::default(),
            }
        }

        fn tell(&self, what: String) {
            self.told.lock().unwrap().push(what);
        }

        fn told(&self) -> Vec<String> {
            self.told.lock().unwrap().clone()
        }
    }

    impl StatusApp for FakeApp {
        fn locked<T>(
            &self,
            f: impl FnOnce(&mut StatusPanel, Option<&'static str>, &mut dyn FnMut() -> bool) -> T,
        ) -> T {
            let mut panel = self.panel.lock().unwrap();
            f(&mut panel, self.kind, &mut || {
                std::mem::take(&mut *self.keys_held.lock().unwrap())
            })
        }
        fn held_field(&self) -> Target {
            self.held
        }
        fn keys_released(&self) {
            self.tell("keys released".to_owned());
        }
        fn touch_sheet(&self) {
            self.tell("sheet touched".to_owned());
        }
        fn ask_status(&self, line: String, _failed: bool) {
            self.tell(format!("line: {line}"));
        }
        fn ask_phase(&self, phase: BoxPhase) {
            self.tell(format!("phase: {phase:?}"));
        }
    }

    fn moved_to_headset(panel: &StatusPanel) {
        panel.last_microphone.tell_moved(Moved {
            from: Silent::Mac,
            to: "headset".into(),
            skipped: false,
        });
    }

    const MOVED: &str = "Mac mic silent · used headset";

    fn done() -> Status {
        Status::Done {
            raw: false,
            via: None,
        }
    }

    /// Issue 838 AC-1 (T-11 AC-1): a dictation that moved closes with a card kept on the panel;
    /// the loop's handling of that one status keeps the move's words as the card's waiting
    /// message, in the app's own state. Passing `&mut None` for `card_message` fails it.
    #[test]
    fn t11_ac1_a_kept_card_keeps_the_moves_message_in_the_apps_state() {
        let app = FakeApp::new("card", Target::App);
        moved_to_headset(&app.panel.lock().unwrap());
        let change = one_status(&app, &done(), None, true);
        assert_eq!(change, Change::Keep);
        let message = app.panel.lock().unwrap().card_message.take();
        assert_eq!(message.map(|view| view.label).as_deref(), Some(MOVED));
        assert_eq!(app.told(), Vec::<String>::new());
    }

    /// #1486 AC-9: a cancelled dictation that was meant for the box or an Edit form, or that ends
    /// under a card or the sheet, offers no Undo, now or once the card closes.
    #[test]
    fn undo_is_offered_only_for_a_dictation_into_an_app() {
        let cancelled = Status::CancelledKept { id: 7 };
        for target in [Target::AskBox, Target::EditForm] {
            let app = FakeApp::new("working", Target::App);
            let change = one_status(&app, &cancelled, Some(target), true);
            assert_eq!(change, Change::Hide, "{target:?}");
        }
        for kind in ["card", crate::sheet_panel::KIND] {
            let app = FakeApp::new(kind, Target::App);
            assert_eq!(one_status(&app, &cancelled, None, true), Change::Keep);
            assert_eq!(app.panel.lock().unwrap().card_message, None, "{kind}");
        }
        let app = FakeApp::new("working", Target::App);
        let Change::Show(view) = one_status(&app, &cancelled, None, true) else {
            panic!("no notice");
        };
        assert_eq!(view.undo, Some(7));
    }

    /// Issue 838 AC-1 (T-11 AC-1): the same close with the sheet kept and the dictation going
    /// into its ask box: the move's words reach the sheet's line, the sheet's quiet minutes start
    /// again, and the box hears the dictation is done, in that order. Dropping the returned line
    /// fails it.
    #[test]
    fn t11_ac1_a_kept_sheet_gets_the_moves_line() {
        let app = FakeApp::new(crate::sheet_panel::KIND, Target::App);
        moved_to_headset(&app.panel.lock().unwrap());
        let change = one_status(&app, &done(), Some(Target::AskBox), true);
        assert_eq!(change, Change::Keep);
        assert_eq!(
            app.told(),
            vec![
                "sheet touched".to_owned(),
                format!("line: {MOVED}"),
                format!("phase: {:?}", crate::sheet_panel::box_phase(&done())),
            ]
        );
        assert_eq!(app.panel.lock().unwrap().card_message, None);
    }

    /// Issue 561, through the loop's handling of Recording: with the sheet's box holding the
    /// keyboard, the dictation latches the box as its target, the sheet stays, and its keys let
    /// go (clicks only), before the sheet's line and the box say it listens.
    #[test]
    fn t11_ac1_recording_latches_the_box_and_lets_the_kept_keys_go() {
        let app = FakeApp::new(crate::sheet_panel::KIND, Target::AskBox);
        let change = one_status(&app, &Status::Recording, None, true);
        assert_eq!(change, Change::Keep);
        assert_eq!(app.panel.lock().unwrap().dictation_target, Target::AskBox);
        assert!(!*app.keys_held.lock().unwrap());
        assert_eq!(
            app.told(),
            [
                "keys released",
                "sheet touched",
                "line: Listening…",
                "phase: Listening"
            ]
        );
    }
}
