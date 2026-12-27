//! Voice edits, slice 3: the engine routes "Hyper, …" over a selection to an edit and replaces
//! it (`specs/151-voice-edits/spec.md`). Every trait is faked; tokio's clock is paused, except
//! where a real thread blocks (the selection probe).

mod common;

use std::time::{Duration, Instant};

use common::*;
use hyperme_core::commands::handler::{CommandHandler, Ran};
use hyperme_core::commands::questions::Asked;
use hyperme_core::dictation::{Event, Status};
use hyperme_core::traits::{ErrorKind, Focus, Probe};

const SELECTED: &str = "A rather long sentence that says very little.";

/// One dictation: key-down, a few frames, key-up after the minimum hold.
async fn dictate(h: &Harness) {
    h.send(Event::KeyDown).await;
    h.frames(0, 3).await;
    tokio::time::sleep(ms(400)).await;
    h.send(Event::KeyUp).await;
}

fn engine(log: &Log, said: &str, edits: FakeEdits) -> Harness {
    engine_with(
        log,
        said,
        FakeCleanup::new(log, "Cleaned dictation."),
        edits,
    )
}

fn engine_with(log: &Log, said: &str, cleanup: FakeCleanup, edits: FakeEdits) -> Harness {
    Harness::with_edits(
        log,
        FakeSpeech::new(log, said),
        cleanup,
        FakeFocus::textedit(),
        edits,
    )
}

fn edits_requested(log: &Log) -> Vec<String> {
    log.entries()
        .into_iter()
        .filter(|e| e.starts_with("edit: "))
        .collect()
}

fn replaced() -> Status {
    Status::Replaced { via: None }
}

/// AC-2 (R-2, R-17, R-21): "Hyper, make this shorter" over a selection edits it with the
/// instruction, and replaces it in one paste.
#[tokio::test(start_paused = true)]
async fn ac2_hyper_over_a_selection_edits_and_replaces_it_in_one_paste() {
    let log = Log::new();
    let mut h = engine(
        &log,
        "Hyper, make this shorter",
        FakeEdits::on(FakeSelection::text(&log, SELECTED)),
    );
    dictate(&h).await;
    let seen = h.until(&replaced()).await;
    assert!(seen.contains(&Status::Editing), "{seen:?}");
    assert_eq!(
        edits_requested(&log),
        [format!("edit: make this shorter | {SELECTED} [TextEdit]")]
    );
    // AC-12, fake half: exactly one paste, of the edited text; no cleanup of the instruction.
    assert_eq!(log.pasted(), ["Edited."]);
    assert!(!log.entries().iter().any(|e| e.starts_with("clean: ")));
    // AC-4: the Accessibility path sends no keystroke and leaves the clipboard alone.
    assert!(!log.has("copy selection"));
    assert!(log.index("focus check") < log.index("paste: Edited."));
}

/// AC-2 (R-3): the same words without the name over a selection are a plain dictation.
#[tokio::test(start_paused = true)]
async fn ac2_no_name_over_a_selection_is_a_dictation() {
    let log = Log::new();
    let mut h = engine(
        &log,
        "make this shorter please now",
        FakeEdits::on(FakeSelection::text(&log, SELECTED)),
    );
    dictate(&h).await;
    h.until(&Status::Done {
        raw: false,
        via: None,
    })
    .await;
    assert!(edits_requested(&log).is_empty());
    assert_eq!(log.pasted(), ["Cleaned dictation."]);
}

/// AC-2 (R-4): "Hyper, make this shorter" with nothing selected: "Select text first", nothing
/// pasted, no request.
#[tokio::test(start_paused = true)]
async fn ac2_an_edit_with_nothing_selected_says_select_text_first() {
    let log = Log::new();
    let mut h = engine(
        &log,
        "Hyper, make this shorter",
        FakeEdits::on(FakeSelection::with(&log, Probe::Empty)),
    );
    dictate(&h).await;
    h.until(&Status::SelectTextFirst).await;
    h.settle().await;
    assert!(log.pasted().is_empty());
    assert!(edits_requested(&log).is_empty());
}

/// R-4, interim (coordinator, 29 November 2026): a "Hyper, …" that does not read as an edit,
/// with nothing selected, is pasted as a dictation so nothing said is lost, until spec 27's
/// command path takes it.
#[tokio::test(start_paused = true)]
async fn interim_a_command_with_nothing_selected_is_pasted_as_dictation() {
    let log = Log::new();
    let mut h = engine(
        &log,
        "Hyper, add milk to the shopping list",
        FakeEdits::on(FakeSelection::with(&log, Probe::Empty)),
    );
    dictate(&h).await;
    h.until(&Status::Done {
        raw: false,
        via: None,
    })
    .await;
    assert!(edits_requested(&log).is_empty());
    assert_eq!(log.pasted(), ["Cleaned dictation."]);
}

/// AC-3 (R-5): a heard form of the name, through the default dictionary, routes to an edit.
#[tokio::test(start_paused = true)]
async fn ac3_a_heard_form_of_the_name_edits() {
    let log = Log::new();
    let speech = FakeSpeech::new(&log, "Háiper, hazlo más corto");
    let mut settings = settings();
    settings.dictionary =
        hyperme_core::dictionary::Dictionary::new(vec![hyperme_core::dictionary::name_term()]);
    let mut h = Harness::with_edits_settings(
        &log,
        speech,
        FakeCleanup::new(&log, "x"),
        settings,
        FakeEdits::on(FakeSelection::text(&log, SELECTED)),
    );
    dictate(&h).await;
    h.until(&replaced()).await;
    assert_eq!(
        edits_requested(&log),
        [format!("edit: hazlo más corto | {SELECTED} [TextEdit]")]
    );
}

/// AC-1 (R-1, R-31): a selection reader that takes 200 ms does not delay recording: the probe
/// runs on its own thread and finishes after `Recording`.
#[tokio::test(flavor = "multi_thread")]
async fn ac1_a_slow_selection_read_stays_off_the_recording_path() {
    let log = Log::new();
    let mut selection = FakeSelection::text(&log, SELECTED);
    selection.probe_delay = ms(200);
    let mut h = engine(&log, "Hyper, make this shorter", FakeEdits::on(selection));
    let start = Instant::now();
    h.send(Event::KeyDown).await;
    h.until(&Status::Recording).await;
    let to_recording = start.elapsed();
    assert!(to_recording < ms(50), "{to_recording:?}");
    assert!(!log.has("probe done"), "{:?}", log.entries());
    tokio::time::sleep(ms(400)).await;
    assert!(log.has("probe done"));
    assert!(log.index("mic start") < log.index("probe start"));
    h.send(Event::KeyUp).await;
    h.until(&replaced()).await;
}

/// AC-5, engine half (R-7, R-8): an app that does not say what is selected gets Cmd+C only
/// after the transcript asks for an edit; with nothing copied, "Select text first".
#[tokio::test(start_paused = true)]
async fn ac5_the_copy_fallback_runs_only_for_an_edit() {
    let log = Log::new();
    let mut edits = FakeEdits::on(FakeSelection::with(&log, Probe::Unknown { pid: Some(7) }));
    edits.selection.focus = Focus::CannotTell;
    edits.copies = Some(SELECTED.to_owned());
    let mut h = engine(&log, "Hyper, make this shorter", edits);
    dictate(&h).await;
    h.until(&replaced()).await;
    assert!(
        log.index("copy selection")
            < log.index(
                "edit: make this shorter | A rather long sentence that says very little. [TextEdit]"
            )
    );
    assert_eq!(log.pasted(), ["Edited."]);

    // A plain dictation in the same app never copies.
    let log = Log::new();
    let mut h = engine(
        &log,
        "just a normal sentence here",
        FakeEdits::on(FakeSelection::with(&log, Probe::Unknown { pid: Some(7) })),
    );
    dictate(&h).await;
    h.until(&Status::Done {
        raw: false,
        via: None,
    })
    .await;
    assert!(!log.has("copy selection"));

    // Nothing copied within the wait.
    let log = Log::new();
    let mut h = engine(
        &log,
        "Hyper, make this shorter",
        FakeEdits::on(FakeSelection::with(&log, Probe::Unknown { pid: Some(7) })),
    );
    dictate(&h).await;
    h.until(&Status::SelectTextFirst).await;
    assert!(log.pasted().is_empty());
}

/// #1498 AC-3: a copy refused because HyperMe is ending is not "nothing selected": the row and
/// its sound stay for the next start, and the words go to nobody, whether or not they read as an
/// edit.
#[tokio::test(start_paused = true)]
async fn a_refused_copy_keeps_the_dictation() {
    for said in [
        "Hyper, make this shorter",
        "Hyper, the dentist on Friday at ten",
    ] {
        let log = Log::new();
        let mut edits = with_commands(&log, Some(Ran::Taken), None);
        edits.selection = FakeSelection::with(&log, Probe::Unknown { pid: Some(7) });
        edits.copy_refused = true;
        let mut h = engine(&log, said, edits);
        dictate(&h).await;
        h.until(&Status::Idle).await;
        h.settle().await;
        let entries = log.entries();
        assert!(log.has("copy selection"), "{said}: {entries:?}");
        for never in ["history discard", "history done", "command: ", "paste: "] {
            assert!(
                position(&log, never).is_none(),
                "{said}: {never}: {entries:?}"
            );
        }
    }
}

/// AC-6 (R-9): a secure field gives no selection and no Cmd+C.
#[tokio::test(start_paused = true)]
async fn ac6_a_secure_field_is_never_read_or_copied() {
    let log = Log::new();
    let mut h = engine(
        &log,
        "Hyper, make this shorter",
        FakeEdits::on(FakeSelection::with(&log, Probe::Secure)),
    );
    dictate(&h).await;
    h.until(&Status::SelectTextFirst).await;
    assert!(!log.has("copy selection"));
    assert!(edits_requested(&log).is_empty());
}

/// AC-7 (R-10): a 2,001-word selection sends no request and names the limit.
#[tokio::test(start_paused = true)]
async fn ac7_a_selection_over_the_limit_is_not_sent() {
    let log = Log::new();
    let long = "word ".repeat(2001);
    let mut h = engine(
        &log,
        "Hyper, make this shorter",
        FakeEdits::on(FakeSelection::text(&log, &long)),
    );
    dictate(&h).await;
    h.until(&Status::SelectionTooLong { limit: 2000 }).await;
    assert!(edits_requested(&log).is_empty());
    assert!(log.pasted().is_empty());
}

/// AC-10 (R-16): the marker leaves the selection untouched and says "Not an edit".
#[tokio::test(start_paused = true)]
async fn ac10_not_an_edit_touches_nothing() {
    let log = Log::new();
    let mut cleanup = FakeCleanup::new(&log, "x");
    cleanup.edit_reply = Ok(hyperme_core::edit::MARKER.to_owned());
    let mut h = engine_with(
        &log,
        "Hyper, what does this mean",
        cleanup,
        FakeEdits::on(FakeSelection::text(&log, SELECTED)),
    );
    dictate(&h).await;
    h.until(&Status::NotAnEdit).await;
    assert!(log.pasted().is_empty());
}

/// AC-11 (R-18, R-19): focus moved, or a read-only element: nothing pasted, the card has the
/// text to copy.
#[tokio::test(start_paused = true)]
async fn ac11_moved_focus_or_read_only_shows_the_card_instead() {
    for focus in [Focus::Moved, Focus::ReadOnly] {
        let log = Log::new();
        let mut selection = FakeSelection::text(&log, SELECTED);
        selection.focus = focus;
        let mut h = engine(&log, "Hyper, make this shorter", FakeEdits::on(selection));
        dictate(&h).await;
        h.until(&Status::Edited {
            text: "Edited.".to_owned(),
        })
        .await;
        assert!(log.pasted().is_empty(), "{focus:?}");
    }
}

/// AC-13 (R-23): Esc while editing pastes nothing and puts the clipboard back.
#[tokio::test(start_paused = true)]
async fn ac13_esc_while_editing_pastes_nothing() {
    let log = Log::new();
    let mut cleanup = FakeCleanup::new(&log, "x");
    cleanup.edit_delay = ms(1000);
    let mut h = engine_with(
        &log,
        "Hyper, make this shorter",
        cleanup,
        FakeEdits::on(FakeSelection::text(&log, SELECTED)),
    );
    dictate(&h).await;
    h.until(&Status::Editing).await;
    h.send(Event::Esc).await;
    h.until(&Status::Cancelled).await;
    tokio::time::sleep(ms(2000)).await;
    assert!(log.pasted().is_empty());
    assert!(log.has("restore clipboard"));
}

/// AC-13 (R-24, R-27): slower than the deadline gives "Edit took too long" with Retry and no
/// paste; Retry runs the edit again without recording, and pastes.
#[tokio::test(start_paused = true)]
async fn ac13_the_deadline_offers_retry_which_reruns_without_recording() {
    let log = Log::new();
    let mut cleanup = FakeCleanup::new(&log, "x");
    // The deadline for an 8-word selection is 3,080 ms.
    cleanup.edit_delay = ms(5000);
    let mut h = engine_with(
        &log,
        "Hyper, make this shorter",
        cleanup,
        FakeEdits::on(FakeSelection::text(&log, SELECTED)),
    );
    dictate(&h).await;
    h.until(&Status::Failed {
        message: "Edit took too long".to_owned(),
        retry: true,
    })
    .await;
    assert!(log.pasted().is_empty());
    let mics = log.entries().iter().filter(|e| *e == "mic start").count();

    // The provider is faster now.
    let fast = FakeCleanup::new(&log, "x");
    h.switch.send_modify(|p| {
        let speech = p.speech.clone();
        *p = std::sync::Arc::new(hyperme_core::dictation::Providers {
            speech,
            cleanup: fast,
        });
    });
    h.send(Event::Retry(None)).await;
    h.until(&replaced()).await;
    assert_eq!(log.pasted(), ["Edited."]);
    assert_eq!(
        log.entries().iter().filter(|e| *e == "mic start").count(),
        mics
    );
    assert_eq!(edits_requested(&log).len(), 2);
}

/// AC-13 (R-25): a rejected key names the provider and pastes nothing, never the instruction.
#[tokio::test(start_paused = true)]
async fn ac13_a_rejected_key_names_the_provider_and_pastes_nothing() {
    let log = Log::new();
    let mut cleanup = FakeCleanup::new(&log, "x");
    cleanup.edit_reply = Err(err(
        ErrorKind::Auth,
        "groq: the key was rejected. Check it in Settings",
    ));
    let mut h = engine_with(
        &log,
        "Hyper, make this shorter",
        cleanup,
        FakeEdits::on(FakeSelection::text(&log, SELECTED)),
    );
    dictate(&h).await;
    h.until(&Status::Failed {
        message: "Edit: groq: the key was rejected. Check it in Settings".to_owned(),
        retry: true,
    })
    .await;
    assert!(log.pasted().is_empty());
}

/// AC-14 (R-26): an edit a fallback answered says "via" it.
#[tokio::test(start_paused = true)]
async fn ac14_an_edit_by_the_fallback_says_via() {
    let log = Log::new();
    let mut cleanup = FakeCleanup::new(&log, "x");
    cleanup.via = Some(hyperme_core::traits::Via {
        provider: "openai".to_owned(),
        model: "m".to_owned(),
        name: "OpenAI".to_owned(),
    });
    let mut h = engine_with(
        &log,
        "Hyper, make this shorter",
        cleanup,
        FakeEdits::on(FakeSelection::text(&log, SELECTED)),
    );
    dictate(&h).await;
    h.until(&Status::Replaced {
        via: Some("OpenAI".to_owned()),
    })
    .await;
}

/// AC-16 (R-30): a plain dictation over a selection never sends the selection: the only model
/// call is the cleanup of what was said.
#[tokio::test(start_paused = true)]
async fn ac16_a_plain_dictation_never_sends_the_selection() {
    let log = Log::new();
    let mut h = engine(
        &log,
        "this replaces the selected words as typing would",
        FakeEdits::on(FakeSelection::text(&log, SELECTED)),
    );
    dictate(&h).await;
    h.until(&Status::Done {
        raw: false,
        via: None,
    })
    .await;
    assert!(edits_requested(&log).is_empty());
    assert!(
        !log.entries().iter().any(|e| e.contains(SELECTED)),
        "{:?}",
        log.entries()
    );
}

/// R-20 (review of PR 324): the clipboard kept by a copy is put back on every path that does
/// not paste (too long, not an edit, empty answer, deadline, error, Esc, focus moved), and not
/// after a paste, whose own restore does it.
#[tokio::test(start_paused = true)]
async fn the_clipboard_is_put_back_on_every_path_that_does_not_paste() {
    enum Case {
        TooLong,
        NotAnEdit,
        EmptyAnswer,
        Deadline,
        Error,
        Esc,
        Moved,
        Replaced,
    }
    for case in [
        Case::TooLong,
        Case::NotAnEdit,
        Case::EmptyAnswer,
        Case::Deadline,
        Case::Error,
        Case::Esc,
        Case::Moved,
        Case::Replaced,
    ] {
        let log = Log::new();
        let mut cleanup = FakeCleanup::new(&log, "x");
        let mut edits = FakeEdits::on(FakeSelection::with(&log, Probe::Unknown { pid: Some(7) }));
        edits.selection.focus = Focus::CannotTell;
        edits.copies = Some(SELECTED.to_owned());
        let end = match case {
            Case::TooLong => {
                edits.copies = Some("word ".repeat(2001));
                Status::SelectionTooLong { limit: 2000 }
            }
            Case::NotAnEdit => {
                cleanup.edit_reply = Ok(hyperme_core::edit::MARKER.to_owned());
                Status::NotAnEdit
            }
            Case::EmptyAnswer => {
                cleanup.edit_reply = Ok("  ".to_owned());
                Status::Failed {
                    message: "Edit: the model gave no text".to_owned(),
                    retry: true,
                }
            }
            Case::Deadline => {
                cleanup.edit_delay = ms(30_000);
                Status::Failed {
                    message: "Edit took too long".to_owned(),
                    retry: true,
                }
            }
            Case::Error => {
                cleanup.edit_reply = Err(err(ErrorKind::Network, "groq: down"));
                Status::Failed {
                    message: "Edit: groq: down".to_owned(),
                    retry: true,
                }
            }
            Case::Esc => {
                cleanup.edit_delay = ms(1000);
                Status::Cancelled
            }
            Case::Moved => {
                edits.selection.focus = Focus::Moved;
                Status::Edited {
                    text: "Edited.".to_owned(),
                }
            }
            Case::Replaced => replaced(),
        };
        let mut h = engine_with(&log, "Hyper, make this shorter", cleanup, edits);
        dictate(&h).await;
        if matches!(case, Case::Esc) {
            h.until(&Status::Editing).await;
            h.send(Event::Esc).await;
        }
        h.until(&end).await;
        h.settle().await;
        let restores = log
            .entries()
            .iter()
            .filter(|e| *e == "restore clipboard")
            .count();
        let want = usize::from(!matches!(case, Case::Replaced));
        assert_eq!(restores, want, "{end:?}: {:?}", log.entries());
        assert!(log.has("copy selection"), "{end:?}");
    }
}

/// R-9, AC-6 (review of PR 324): secure input that comes on after key-down stops the Cmd+C at
/// release.
#[tokio::test(start_paused = true)]
async fn secure_input_at_release_stops_the_copy() {
    let log = Log::new();
    let focus = FakeFocus::textedit();
    let secure = focus.secure_now.clone();
    let mut edits = FakeEdits::on(FakeSelection::with(&log, Probe::Unknown { pid: Some(7) }));
    edits.copies = Some(SELECTED.to_owned());
    let mut h = Harness::with_edits(
        &log,
        FakeSpeech::new(&log, "Hyper, make this shorter"),
        FakeCleanup::new(&log, "x"),
        focus,
        edits,
    );
    h.send(Event::KeyDown).await;
    h.until(&Status::Recording).await;
    secure.store(true, std::sync::atomic::Ordering::SeqCst);
    h.frames(0, 3).await;
    tokio::time::sleep(ms(400)).await;
    h.send(Event::KeyUp).await;
    h.until(&Status::SelectTextFirst).await;
    assert!(!log.has("copy selection"));
    assert!(edits_requested(&log).is_empty());
}

/// R-4 (review of PR 320): a selection of only white space is no selection.
#[tokio::test(start_paused = true)]
async fn a_white_space_selection_is_no_selection() {
    let log = Log::new();
    let mut h = engine(
        &log,
        "Hyper, make this shorter",
        FakeEdits::on(FakeSelection::text(&log, " \n\t ")),
    );
    dictate(&h).await;
    h.until(&Status::SelectTextFirst).await;
    assert!(edits_requested(&log).is_empty());
    assert!(log.pasted().is_empty());
}

/// R-18 (review of PR 324): a focus check that takes 400 ms in a slow app runs off the engine's
/// task, so Esc still cancels during it and nothing is pasted.
#[tokio::test(flavor = "multi_thread")]
async fn a_slow_focus_check_stays_cancellable() {
    let log = Log::new();
    let mut selection = FakeSelection::text(&log, SELECTED);
    selection.focus_delay = ms(400);
    let mut h = engine(&log, "Hyper, make this shorter", FakeEdits::on(selection));
    dictate(&h).await;
    h.until(&Status::Editing).await;
    while !log.has("focus check") {
        tokio::time::sleep(ms(5)).await;
    }
    let esc = std::time::Instant::now();
    h.send(Event::Esc).await;
    h.until(&Status::Cancelled).await;
    assert!(esc.elapsed() < ms(100), "{:?}", esc.elapsed());
    tokio::time::sleep(ms(500)).await;
    assert!(log.pasted().is_empty());
}

/// Answers part of an edit, then fails, as a stream that drops would.
struct Partial;

impl hyperme_core::traits::CleanupProvider for Partial {
    async fn warm(&self) -> Result<(), hyperme_core::traits::Error> {
        Ok(())
    }
    async fn clean(
        &self,
        _: &str,
        _: Option<&str>,
        _: &mut (dyn FnMut(&str) + Send),
    ) -> Result<(), hyperme_core::traits::Error> {
        Ok(())
    }
}

impl hyperme_core::traits::TextEditor for Partial {
    async fn edit(
        &self,
        _: &str,
        _: &str,
        _: Option<&str>,
        on_text: &mut (dyn FnMut(&str) + Send),
    ) -> Result<(), hyperme_core::traits::Error> {
        on_text("Half an ans");
        Err(err(ErrorKind::Network, "the stream broke off"))
    }
}

/// Answers a whole edit.
struct Whole(&'static str);

impl hyperme_core::traits::TextEditor for Whole {
    async fn edit(
        &self,
        _: &str,
        _: &str,
        _: Option<&str>,
        on_text: &mut (dyn FnMut(&str) + Send),
    ) -> Result<(), hyperme_core::traits::Error> {
        on_text(self.0);
        Ok(())
    }
}

enum Either {
    Partial(Partial),
    Whole(Whole),
}

impl hyperme_core::traits::CleanupProvider for Either {
    async fn warm(&self) -> Result<(), hyperme_core::traits::Error> {
        Ok(())
    }
    async fn clean(
        &self,
        _: &str,
        _: Option<&str>,
        _: &mut (dyn FnMut(&str) + Send),
    ) -> Result<(), hyperme_core::traits::Error> {
        Ok(())
    }
}

impl hyperme_core::traits::TextEditor for Either {
    async fn edit(
        &self,
        i: &str,
        s: &str,
        a: Option<&str>,
        on_text: &mut (dyn FnMut(&str) + Send),
    ) -> Result<(), hyperme_core::traits::Error> {
        match self {
            Either::Partial(p) => p.edit(i, s, a, on_text).await,
            Either::Whole(w) => w.edit(i, s, a, on_text).await,
        }
    }
}

/// R-25, R-26 (review of PR 324): a main provider that fails after part of its answer leaves no
/// partial text, and the fallback still answers the whole edit.
#[tokio::test]
async fn a_main_provider_failing_mid_stream_still_falls_back_with_nothing_partial() {
    use hyperme_core::traits::{CleanupProvider, TextEditor, Via};
    let via = Via {
        provider: "spare".into(),
        model: "m".into(),
        name: "Spare".into(),
    };
    let both = hyperme_core::fallback::Fallback::new(
        Either::Partial(Partial),
        Some((Either::Whole(Whole("Whole answer.")), via)),
    );
    let mut text = String::new();
    both.edit("shorter", "A long text.", None, &mut |p| text.push_str(p))
        .await
        .unwrap();
    assert_eq!(text, "Whole answer.");
    assert_eq!(
        both.fallback_used().map(|v| v.name),
        Some("Spare".to_owned())
    );

    // A main provider that finishes passes its whole answer on, and no fallback is named.
    let fine = hyperme_core::fallback::Fallback::new(
        Either::Whole(Whole("Fine.")),
        Some((
            Either::Partial(Partial),
            Via {
                provider: "spare".into(),
                model: "m".into(),
                name: "Spare".into(),
            },
        )),
    );
    let mut text = String::new();
    fine.edit("x", "y", None, &mut |p| text.push_str(p))
        .await
        .unwrap();
    assert_eq!(text, "Fine.");
    assert_eq!(fine.fallback_used(), None);
}

/// R-17, R-25 (review of PR 324): a paste that fails does not lose the edit: the card shows it
/// with Copy, and the clipboard kept by a copy goes back.
#[tokio::test(start_paused = true)]
async fn a_failed_paste_shows_the_edited_text_in_the_card() {
    let log = Log::new();
    let mut edits = FakeEdits::on(FakeSelection::with(&log, Probe::Unknown { pid: Some(7) }));
    edits.selection.focus = Focus::CannotTell;
    edits.copies = Some(SELECTED.to_owned());
    edits.paste_fails = true;
    let mut h = engine(&log, "Hyper, make this shorter", edits);
    dictate(&h).await;
    h.until(&Status::Edited {
        text: "Edited.".to_owned(),
    })
    .await;
    h.settle().await;
    assert!(log.has("paste failed: Edited."));
    assert!(log.has("restore clipboard"));
}

/// AC-15 (R-28): a replaced edit is kept in the history with its instruction, original and
/// result; one that changes nothing is discarded.
#[tokio::test(start_paused = true)]
async fn ac15_an_edit_is_kept_in_the_history_and_a_non_edit_is_not() {
    let log = Log::new();
    let mut h = engine(
        &log,
        "Hyper, make this shorter",
        FakeEdits::on(FakeSelection::text(&log, SELECTED)),
    );
    dictate(&h).await;
    h.until(&replaced()).await;
    h.settle().await;
    assert!(
        log.has(&format!(
            "history edit 1: make this shorter | {SELECTED} -> Edited."
        )),
        "{:?}",
        log.entries()
    );
    assert!(!log.has("history discard 1"));

    let log = Log::new();
    let mut cleanup = FakeCleanup::new(&log, "x");
    cleanup.edit_reply = Ok(hyperme_core::edit::MARKER.to_owned());
    let mut h = engine_with(
        &log,
        "Hyper, what does this mean",
        cleanup,
        FakeEdits::on(FakeSelection::text(&log, SELECTED)),
    );
    dictate(&h).await;
    h.until(&Status::NotAnEdit).await;
    h.settle().await;
    assert!(log.has("history discard 1"));
    assert!(!log.entries().iter().any(|e| e.starts_with("history edit")));
}

/// AC-15 (R-27, R-28): a failed edit keeps its history row for Retry; a successful Retry keeps
/// it as an edit, and a new dictation instead drops it.
#[tokio::test(start_paused = true)]
async fn ac15_a_failed_edit_keeps_its_row_until_retry_or_the_next_dictation() {
    let log = Log::new();
    let mut cleanup = FakeCleanup::new(&log, "x");
    cleanup.edit_reply = Err(err(ErrorKind::Network, "groq: could not reach it"));
    let mut h = engine_with(
        &log,
        "Hyper, make this shorter",
        cleanup,
        FakeEdits::on(FakeSelection::text(&log, SELECTED)),
    );
    dictate(&h).await;
    h.until(&Status::Failed {
        message: "Edit: groq: could not reach it".to_owned(),
        retry: true,
    })
    .await;
    assert!(!log.has("history discard 1"));
    // R-27 (review of PR 326): the row is marked as a failed edit, never left recording.
    assert!(log.has("history edit failed 1: make this shorter | Edit: groq: could not reach it"));
    // The next dictation starts: the failed edit is no longer offered, and its row goes.
    dictate(&h).await;
    h.until(&Status::Failed {
        message: "Edit: groq: could not reach it".to_owned(),
        retry: true,
    })
    .await;
    assert!(log.has("history discard 1"));
}

/// AC-15 (R-29): the trace of an edit carries how the selection was read, its words and the
/// read time, so its timing line has them; never the text.
#[tokio::test(start_paused = true)]
async fn ac15_the_timing_line_has_the_edit_fields() {
    let log = Log::new();
    let mut h = engine(
        &log,
        "Hyper, make this shorter",
        FakeEdits::on(FakeSelection::text(&log, SELECTED)),
    );
    dictate(&h).await;
    h.until(&replaced()).await;
    h.until(&Status::Idle).await;
    h.settle().await;
    let traces = h.traces.all();
    let line = traces
        .iter()
        .find_map(hyperme_core::traits::TimingLine::from_trace)
        .expect("a timing line for the pasted edit");
    let edit = line.edit.expect("edit fields");
    assert_eq!((edit.read.as_str(), edit.words), ("ax", 8));
    assert!(line.first_ms.is_some());
    assert!(line.paste_ms >= line.total_ms);
}

fn with_questions(log: &Log, selection: FakeSelection, answer: Option<Asked>) -> FakeEdits {
    FakeEdits {
        questions: Some(FakeQuestions {
            log: log.clone(),
            answer,
            holds: false,
            takes: Duration::ZERO,
        }),
        ..FakeEdits::on(selection)
    }
}

/// Builds the edits for one case from its log.
type EditsFor = fn(&Log) -> FakeEdits;

fn nothing_selected(log: &Log, answer: Option<Asked>) -> FakeEdits {
    with_questions(log, FakeSelection::with(log, Probe::Empty), answer)
}

fn position(log: &Log, entry: &str) -> Option<usize> {
    log.entries().iter().position(|e| e.starts_with(entry))
}

/// Spec 27 AC-1 and AC-13 (R-13 "Read", R-18, R-28 as amended): "Hyper, what's on today?" goes
/// to the question handler with the words, the history entry and the app; the pill names the
/// route, then says "Answered"; nothing is pasted, and the entry is discarded only after the
/// handler, which kept the question, returns.
#[tokio::test(start_paused = true)]
async fn a_question_goes_to_the_question_handler() {
    let log = Log::new();
    let mut h = engine(
        &log,
        "Hyper, what's on today?",
        nothing_selected(&log, Some(Asked::Answered)),
    );
    dictate(&h).await;
    let seen = h.until(&Status::Answered).await;
    assert!(seen.contains(&Status::Question), "{seen:?}");
    h.settle().await;
    assert!(
        log.has(
            "question: what's on today? | id Some(1) | selection None | app Some(\"TextEdit\")"
        ),
        "{:?}",
        log.entries()
    );
    assert!(log.pasted().is_empty());
    assert!(!log.entries().iter().any(|e| e.starts_with("clean: ")));
    assert!(position(&log, "question: ") < position(&log, "history discard 1"));
    assert!(position(&log, "history discard 1").is_some());
}

/// Spec 27 AC-3 (R-5, R-17): over a selection the app reports, a question takes it along as
/// "this"; "make this shorter" over a selection is still an edit with a handler set, since no
/// read row takes an edit instruction.
#[tokio::test(start_paused = true)]
async fn a_question_takes_the_selection_and_an_edit_stays_an_edit() {
    let log = Log::new();
    let mut h = engine(
        &log,
        "Hyper, what does this mean?",
        with_questions(
            &log,
            FakeSelection::text(&log, SELECTED),
            Some(Asked::Answered),
        ),
    );
    dictate(&h).await;
    h.until(&Status::Answered).await;
    assert!(
        log.has(&format!(
            "question: what does this mean? | id Some(1) | selection Some({SELECTED:?}) | app Some(\"TextEdit\")"
        )),
        "{:?}",
        log.entries()
    );

    let log = Log::new();
    let mut h = engine(
        &log,
        "Hyper, make this shorter",
        with_questions(
            &log,
            FakeSelection::text(&log, SELECTED),
            Some(Asked::Answered),
        ),
    );
    dictate(&h).await;
    h.until(&replaced()).await;
    assert!(
        position(&log, "question: ").is_none(),
        "{:?}",
        log.entries()
    );
    assert_eq!(log.pasted(), ["Edited."]);
}

/// Spec 27 AC-9 (R-21), spec 271 AC-12: a failure the handler did not keep stays in History
/// with its audio and offers Retry, which pastes the words as text; nothing is lost.
#[tokio::test(start_paused = true)]
async fn a_failure_the_handler_did_not_keep_offers_retry_as_text() {
    let log = Log::new();
    let failed = Asked::Failed {
        message: "groq: the key was rejected. Check it in Settings".to_owned(),
        kept: false,
    };
    let mut h = engine(
        &log,
        "Hyper, what's on today?",
        nothing_selected(&log, Some(failed)),
    );
    dictate(&h).await;
    h.until(&Status::Failed {
        message: "groq: the key was rejected. Check it in Settings".to_owned(),
        retry: true,
    })
    .await;
    assert!(log.has("history failed 1"));
    assert!(position(&log, "history discard 1").is_none());
    assert!(log.pasted().is_empty());

    h.send(Event::Retry(None)).await;
    h.until(&Status::Done {
        raw: false,
        via: None,
    })
    .await;
    assert_eq!(log.pasted(), ["Cleaned dictation."]);
}

/// Spec 27 AC-13 (R-28 as amended): a failure or a cancel the handler kept in its thread is
/// discarded from History, with no Retry on the pill.
#[tokio::test(start_paused = true)]
async fn what_the_handler_kept_is_discarded() {
    let log = Log::new();
    let failed = Asked::Failed {
        message: "The answer stopped".to_owned(),
        kept: true,
    };
    let mut h = engine(
        &log,
        "Hyper, what's on today?",
        nothing_selected(&log, Some(failed)),
    );
    dictate(&h).await;
    h.until(&Status::Failed {
        message: "The answer stopped".to_owned(),
        retry: false,
    })
    .await;
    h.settle().await;
    assert!(log.has("history discard 1"));

    let log = Log::new();
    let mut h = engine(
        &log,
        "Hyper, what's on today?",
        nothing_selected(&log, Some(Asked::Cancelled { kept: true })),
    );
    dictate(&h).await;
    h.until(&Status::Cancelled).await;
    h.settle().await;
    assert!(log.has("history discard 1"));
}

/// Spec 27 AC-9 (R-19, R-20): Esc while a handler never answers cancels at once and keeps the
/// entry; a handler that never answers and is left alone ends at the engine's backstop with
/// "Took too long" and Retry.
#[tokio::test(start_paused = true)]
async fn a_hung_handler_ends_on_esc_or_at_the_backstop() {
    let log = Log::new();
    let mut h = engine(
        &log,
        "Hyper, what's on today?",
        nothing_selected(&log, None),
    );
    dictate(&h).await;
    h.until(&Status::Question).await;
    h.send(Event::Esc).await;
    h.until(&Status::Cancelled).await;
    h.settle().await;
    assert!(log.has("history failed 1"));
    assert!(position(&log, "history discard 1").is_none());

    let log = Log::new();
    let mut h = engine(
        &log,
        "Hyper, what's on today?",
        nothing_selected(&log, None),
    );
    dictate(&h).await;
    h.until(&Status::Question).await;
    let started = tokio::time::Instant::now();
    h.until(&Status::Failed {
        message: "Took too long".to_owned(),
        retry: true,
    })
    .await;
    assert!(started.elapsed() >= hyperme_core::commands::questions::BACKSTOP);
}

/// Spec 27 AC-13 (review of PR 338): a handler whose thread already holds the question (its
/// kept flag set) and is then dropped, on Esc or at the backstop, has its history entry
/// discarded: the question is in one place, its thread, with no Retry on the pill.
#[tokio::test(start_paused = true)]
async fn a_dropped_handler_that_holds_the_question_discards_the_entry() {
    let holding = |log: &Log| {
        let mut edits = nothing_selected(log, None);
        if let Some(q) = edits.questions.as_mut() {
            q.holds = true;
        }
        edits
    };
    let log = Log::new();
    let mut h = engine(&log, "Hyper, what's on today?", holding(&log));
    dictate(&h).await;
    h.until(&Status::Question).await;
    h.send(Event::Esc).await;
    h.until(&Status::Cancelled).await;
    h.settle().await;
    let gone_first = |log: &Log| {
        // Review of PR 1413: the handler goes, and closes its card, before the end is told.
        let (dropped, told) = (
            position(log, "question dropped"),
            position(log, "history discard 1"),
        );
        assert!(dropped.is_some() && dropped < told, "{:?}", log.entries());
    };
    gone_first(&log);
    assert!(!log.has("history failed 1"));

    let log = Log::new();
    let mut h = engine(&log, "Hyper, what's on today?", holding(&log));
    dictate(&h).await;
    h.until(&Status::Failed {
        message: "Took too long".to_owned(),
        retry: false,
    })
    .await;
    h.settle().await;
    gone_first(&log);
}

/// Spec 27 R-23: with no handler, a question is pasted; a command that is not a question is
/// pasted until the command path takes it.
#[tokio::test(start_paused = true)]
async fn questions_need_a_handler() {
    let cases: [(&str, EditsFor); 2] = [
        ("Hyper, what's on today?", |log| {
            FakeEdits::on(FakeSelection::with(log, Probe::Empty))
        }),
        ("Hyper, remind me to call the dentist", |log| {
            nothing_selected(log, Some(Asked::Answered))
        }),
    ];
    for (said, edits) in cases {
        let log = Log::new();
        let mut h = engine(&log, said, edits(&log));
        dictate(&h).await;
        h.until(&Status::Done {
            raw: false,
            via: None,
        })
        .await;
        assert_eq!(log.pasted(), ["Cleaned dictation."], "{said}");
        assert!(position(&log, "question: ").is_none(), "{said}");
    }
}

fn with_commands(log: &Log, ran: Option<Ran>, answer: Option<Asked>) -> FakeEdits {
    FakeEdits {
        commands: Some(FakeCommands {
            log: log.clone(),
            ran,
        }),
        ..nothing_selected(log, answer)
    }
}

/// AC-B1 (spec 27 AC-1, R-18): a named command goes to the command handler with its words, the
/// whole transcript, the history entry and the app; the pill says "Action", then the engine ends
/// with nothing pasted and the entry discarded once the handler took it.
#[tokio::test(start_paused = true)]
async fn a_command_goes_to_the_command_handler() {
    let log = Log::new();
    let mut h = engine(
        &log,
        "Hyper, remind me to call the dentist tomorrow",
        with_commands(&log, Some(Ran::Taken), Some(Asked::Answered)),
    );
    dictate(&h).await;
    let seen = h.until(&Status::Acted).await;
    assert!(seen.contains(&Status::Action), "{seen:?}");
    h.settle().await;
    assert!(
        log.has("command: remind me to call the dentist tomorrow | words Hyper, remind me to call the dentist tomorrow | id Some(1) | app Some(\"TextEdit\")"),
        "{:?}",
        log.entries()
    );
    assert!(log.pasted().is_empty());
    assert!(position(&log, "clean: ").is_none());
    // The words wait with the card: kept, marked not finished, until the app finishes it.
    assert!(log.has("history failed 1"));
    assert!(position(&log, "history discard 1").is_none());
    assert!(position(&log, "question: ").is_none());
}

/// AC-B2 (R-23 as amended 5 December 2026): a command the handler reads as a question goes to
/// the question handler. The handler can never hand a named command back to be pasted: `Ran`
/// has no such answer, so the "didn't understand" card is the app's, and nothing is pasted.
#[tokio::test(start_paused = true)]
async fn a_command_handed_back_is_asked_never_pasted() {
    let log = Log::new();
    let mut h = engine(
        &log,
        "Hyper, is the dentist open on Monday",
        with_commands(&log, Some(Ran::Question), Some(Asked::Answered)),
    );
    dictate(&h).await;
    h.until(&Status::Answered).await;
    h.settle().await;
    assert!(log.has("question: is the dentist open on Monday | id Some(1) | selection None | app Some(\"TextEdit\")"), "{:?}", log.entries());
    assert!(log.pasted().is_empty());
}

/// AC-B3 (R-21): a failure keeps the dictation for Retry, which pastes the words; Esc while the
/// handler works cancels and keeps the entry.
#[tokio::test(start_paused = true)]
async fn a_failed_or_cancelled_command_keeps_the_words() {
    let log = Log::new();
    let mut h = engine(
        &log,
        "Hyper, remind me to call the dentist",
        with_commands(&log, Some(Ran::Failed("groq: HTTP 500".to_owned())), None),
    );
    dictate(&h).await;
    h.until(&Status::Failed {
        message: "groq: HTTP 500".to_owned(),
        retry: true,
    })
    .await;
    assert!(log.has("history failed 1"));
    h.send(Event::Retry(None)).await;
    h.until(&Status::Done {
        raw: false,
        via: None,
    })
    .await;
    assert_eq!(log.pasted(), ["Cleaned dictation."]);

    let log = Log::new();
    let mut h = engine(
        &log,
        "Hyper, remind me to call the dentist",
        with_commands(&log, None, None),
    );
    dictate(&h).await;
    h.until(&Status::Action).await;
    h.send(Event::Esc).await;
    h.until(&Status::Cancelled).await;
    h.settle().await;
    assert!(log.has("history failed 1"));
    assert!(position(&log, "history discard 1").is_none());
}

/// AC-B1: a stage 1 question and an edit with nothing selected never reach the command handler.
#[tokio::test(start_paused = true)]
async fn questions_and_edits_stay_apart_from_commands() {
    let log = Log::new();
    let mut h = engine(
        &log,
        "Hyper, what's on today?",
        with_commands(&log, Some(Ran::Taken), Some(Asked::Answered)),
    );
    dictate(&h).await;
    h.until(&Status::Answered).await;
    assert!(position(&log, "command: ").is_none());

    let log = Log::new();
    let mut h = engine(
        &log,
        "Hyper, make this shorter",
        with_commands(&log, Some(Ran::Taken), None),
    );
    dictate(&h).await;
    h.until(&Status::SelectTextFirst).await;
    assert!(position(&log, "command: ").is_none());
}

/// AC-2b (spec 27 R-4, slice 6): the name's entry joins the live dictionary once, and cleanup
/// gets it.
#[tokio::test(start_paused = true)]
async fn the_name_entry_is_live() {
    use hyperme_core::dictionary::{Dictionary, Term, live, name_term};
    let mine = Term {
        written: "LangChain".to_owned(),
        heard: vec!["lang chain".to_owned()],
    };
    let stored = Dictionary::new(vec![mine.clone()]);
    let with_name = Dictionary::new(vec![mine.clone(), name_term()]);
    // The default entry joins, and is not doubled when the stored one already has its forms.
    assert_eq!(live(&stored), with_name);
    assert_eq!(live(&with_name), with_name);

    let said = "el hiper mercado de lang chain abre a las diez y cierra tarde hoy";
    let cleaned = |dictionary: Dictionary| async move {
        let log = Log::new();
        let mut settings = settings();
        settings.dictionary = dictionary;
        let mut h = Harness::with_edits_settings(
            &log,
            FakeSpeech::new(&log, said),
            FakeCleanup::new(&log, "Cleaned dictation."),
            settings,
            FakeEdits::on(FakeSelection::with(&log, Probe::Empty)),
        );
        dictate(&h).await;
        h.until(&Status::Done {
            raw: false,
            via: None,
        })
        .await;
        log.entries()
            .into_iter()
            .find(|e| e.starts_with("clean: "))
            .unwrap()
    };
    let without = cleaned(Dictionary::new(vec![mine.clone()])).await;
    assert!(without.contains("el hiper mercado"), "{without}");
    let with = cleaned(live(&stored)).await;
    assert!(with.contains("Hyper mercado"), "{with}");
}

/// AC-3 (spec 27 R-5, R-17; review of PR 355): over a selection, "create a ticket for this" is
/// a command with the selection as "this", not an edit; "make this shorter" over a selection is
/// still an edit with a command handler set.
#[tokio::test(start_paused = true)]
async fn a_command_over_a_selection_takes_it_as_this() {
    let log = Log::new();
    let edits = FakeEdits {
        commands: Some(FakeCommands {
            log: log.clone(),
            ran: Some(Ran::Taken),
        }),
        ..FakeEdits::on(FakeSelection::text(&log, SELECTED))
    };
    let mut h = engine(&log, "Hyper, create a ticket for this", edits);
    dictate(&h).await;
    h.until(&Status::Acted).await;
    assert!(
        log.has(&format!(
            "command: create a ticket for this | words Hyper, create a ticket for this | id Some(1) | app Some(\"TextEdit\") | selection {SELECTED:?}"
        )),
        "{:?}",
        log.entries()
    );
    assert!(edits_requested(&log).is_empty());

    let log = Log::new();
    let edits = FakeEdits {
        commands: Some(FakeCommands {
            log: log.clone(),
            ran: Some(Ran::Taken),
        }),
        ..FakeEdits::on(FakeSelection::text(&log, SELECTED))
    };
    let mut h = engine(&log, "Hyper, make this shorter", edits);
    dictate(&h).await;
    h.until(&replaced()).await;
    assert!(position(&log, "command: ").is_none());
}

/// Issue 1567 AC-1 (spec 27 R-30, spec 271 R-14): with text selected, a command or a question
/// whose words do not refer to it takes none of it, in both languages; words that may mean it
/// take none either, and a command says so. Words that do refer to it still take it.
#[tokio::test(start_paused = true)]
async fn the_selection_goes_only_with_words_that_refer_to_it() {
    let sent = format!(" | selection {SELECTED:?}");
    let left_out = " | selection left out".to_owned();
    for (said, want) in [
        ("remind me to call the dentist this Friday", String::new()),
        ("recuérdame llamar al dentista esta tarde", String::new()),
        ("create a ticket for that", left_out.clone()),
        ("crea un ticket con eso", left_out),
        ("create a ticket for this paragraph", sent.clone()),
        ("crea un ticket con lo seleccionado", sent),
    ] {
        let log = Log::new();
        let edits = FakeEdits {
            commands: Some(FakeCommands {
                log: log.clone(),
                ran: Some(Ran::Taken),
            }),
            ..FakeEdits::on(FakeSelection::text(&log, SELECTED))
        };
        let mut h = engine(&log, &format!("Hyper, {said}"), edits);
        dictate(&h).await;
        h.until(&Status::Acted).await;
        assert!(
            log.has(&format!(
                "command: {said} | words Hyper, {said} | id Some(1) | app Some(\"TextEdit\"){want}"
            )),
            "{said}: {:?}",
            log.entries()
        );
    }
    for (said, want) in [
        ("what's on today?", None),
        ("¿qué tengo hoy?", None),
        ("what does that mean?", None),
        ("what does this mean?", Some(SELECTED)),
        ("¿qué significa esto?", Some(SELECTED)),
    ] {
        let log = Log::new();
        let edits = with_questions(
            &log,
            FakeSelection::text(&log, SELECTED),
            Some(Asked::Answered),
        );
        let mut h = engine(&log, &format!("Hyper, {said}"), edits);
        dictate(&h).await;
        h.until(&Status::Answered).await;
        assert!(
            log.has(&format!(
                "question: {said} | id Some(1) | selection {want:?} | app Some(\"TextEdit\")"
            )),
            "{said}: {:?}",
            log.entries()
        );
    }
}

/// Issue 1567 AC-1: a selection of only white space is none for a command either: "this" sends
/// nothing, and with "that" nobody is told that selected text was left out.
#[tokio::test(start_paused = true)]
async fn a_command_over_white_space_has_no_selection() {
    for said in ["create a ticket for this", "create a ticket for that"] {
        let log = Log::new();
        let edits = FakeEdits {
            commands: Some(FakeCommands {
                log: log.clone(),
                ran: Some(Ran::Taken),
            }),
            ..FakeEdits::on(FakeSelection::text(&log, " \n\t "))
        };
        let mut h = engine(&log, &format!("Hyper, {said}"), edits);
        dictate(&h).await;
        h.until(&Status::Acted).await;
        assert!(
            log.has(&format!(
                "command: {said} | words Hyper, {said} | id Some(1) | app Some(\"TextEdit\")"
            )),
            "{:?}",
            log.entries()
        );
    }
}

/// Issue 1567: the selected text that was left out stays out of anything that prints the command.
#[test]
fn the_text_left_out_is_never_printed() {
    let left_out = hyperme_core::commands::handler::LeftOut::new(SELECTED);
    assert_eq!(format!("{left_out:?}"), "LeftOut(…)");
}

/// Issue 1567 AC-1: a question found out only after the first model call follows the same rule,
/// as a command and as the question it turns out to be.
#[tokio::test(start_paused = true)]
async fn a_command_found_to_be_a_question_follows_the_same_rule() {
    for (said, want) in [
        ("remind me what is on this Friday", None),
        ("remind me what this paragraph means", Some(SELECTED)),
    ] {
        let log = Log::new();
        let edits = FakeEdits {
            commands: Some(FakeCommands {
                log: log.clone(),
                ran: Some(Ran::Question),
            }),
            ..with_questions(
                &log,
                FakeSelection::text(&log, SELECTED),
                Some(Asked::Answered),
            )
        };
        let mut h = engine(&log, &format!("Hyper, {said}"), edits);
        dictate(&h).await;
        h.until(&Status::Answered).await;
        let entries = log.entries();
        let as_command = entries.iter().find(|e| e.starts_with("command: ")).unwrap();
        assert_eq!(
            as_command.contains(SELECTED),
            want.is_some(),
            "{as_command}"
        );
        assert!(
            log.has(&format!(
                "question: {said} | id Some(1) | selection {want:?} | app Some(\"TextEdit\")"
            )),
            "{entries:?}"
        );
    }
}

/// AC-B1 (review of PR 355): when the app cannot say what is selected, a command with a keyword
/// goes to the handler with no ⌘C; one without a keyword goes once the copy finds nothing.
#[tokio::test(start_paused = true)]
async fn a_command_reaches_the_handler_when_the_app_cannot_say_what_is_selected() {
    let unknown = |log: &Log| FakeEdits {
        commands: Some(FakeCommands {
            log: log.clone(),
            ran: Some(Ran::Taken),
        }),
        ..FakeEdits::on(FakeSelection::with(log, Probe::Unknown { pid: None }))
    };
    let log = Log::new();
    let mut h = engine(&log, "Hyper, remind me to call the dentist", unknown(&log));
    dictate(&h).await;
    h.until(&Status::Acted).await;
    assert!(position(&log, "command: remind me to call the dentist").is_some());
    assert!(!log.has("copy selection"), "{:?}", log.entries());

    let log = Log::new();
    let mut h = engine(&log, "Hyper, the dentist on Friday at ten", unknown(&log));
    dictate(&h).await;
    h.until(&Status::Acted).await;
    let entries = log.entries();
    let copied = entries.iter().position(|e| e == "copy selection");
    let handed = entries
        .iter()
        .position(|e| e.starts_with("command: the dentist"));
    assert!(copied.is_some() && copied < handed, "{entries:?}");
}

/// AC-B3 (R-20): a handler that never answers ends at the backstop with "Took too long" and
/// Retry, the words kept.
#[tokio::test(start_paused = true)]
async fn a_hung_command_handler_ends_at_the_backstop() {
    let log = Log::new();
    let mut h = engine(
        &log,
        "Hyper, remind me to call the dentist",
        with_commands(&log, None, None),
    );
    dictate(&h).await;
    h.until(&Status::Action).await;
    let started = tokio::time::Instant::now();
    h.until(&Status::Failed {
        message: "Took too long".to_owned(),
        retry: true,
    })
    .await;
    assert!(started.elapsed() >= hyperme_core::commands::questions::BACKSTOP);
    assert!(log.has("history failed 1"));
}

/// AC-B3 (R-20, R-21): with no history entry to keep them, a failed command's words go to the
/// clipboard and the pill says so.
#[tokio::test(start_paused = true)]
async fn a_failure_without_history_copies_the_words() {
    let log = Log::new();
    let mut h = Harness::with_edits_history(
        &log,
        FakeSpeech::new(&log, "Hyper, remind me to call the dentist"),
        FakeCleanup::new(&log, "Cleaned dictation."),
        with_commands(&log, Some(Ran::Failed("groq: HTTP 500".to_owned())), None),
        FakeHistory::broken(&log),
    );
    dictate(&h).await;
    h.until(&Status::Failed {
        message: "groq: HTTP 500 · words copied".to_owned(),
        retry: false,
    })
    .await;
    assert!(
        log.has("copy: Hyper, remind me to call the dentist"),
        "{:?}",
        log.entries()
    );
}

/// Spec 27 AC-1 (R-1, R-26, slice 5b): held, the command key makes a dictation a command without
/// the name; the same words with the dictation key are pasted.
#[tokio::test(start_paused = true)]
async fn the_command_key_routes_without_the_name() {
    let log = Log::new();
    let mut h = engine(
        &log,
        "remind me to call the dentist",
        with_commands(&log, Some(Ran::Taken), None),
    );
    h.send(Event::CommandKeyDown).await;
    h.frames(0, 3).await;
    tokio::time::sleep(ms(400)).await;
    h.send(Event::KeyUp).await;
    h.until(&Status::Acted).await;
    assert!(
        position(
            &log,
            "command: remind me to call the dentist | words remind me to call the dentist"
        )
        .is_some(),
        "{:?}",
        log.entries()
    );

    let log = Log::new();
    let mut h = engine(
        &log,
        "remind me to call the dentist",
        with_commands(&log, Some(Ran::Taken), None),
    );
    dictate(&h).await;
    h.until(&Status::Done {
        raw: false,
        via: None,
    })
    .await;
    assert!(position(&log, "command: ").is_none());
}

/// #1486 AC-1: Esc while a slow app still says what is selected: the words are heard and not yet
/// known to be an edit, so they can be undone.
#[tokio::test(flavor = "multi_thread")]
async fn esc_during_a_slow_selection_read_can_be_undone() {
    let log = Log::new();
    let mut selection = FakeSelection::text(&log, SELECTED);
    selection.probe_delay = ms(1500);
    let mut h = engine(&log, "hello there", FakeEdits::on(selection));
    dictate(&h).await;
    while !log.has("final transcript") {
        tokio::time::sleep(ms(5)).await;
    }
    h.send(Event::Esc).await;
    h.until(&Status::CancelledKept { id: 1 }).await;
    assert!(log.pasted().is_empty());
}

/// #1486 AC-4: Esc after the command key deletes the dictation, as before: its words were a
/// command, and Undo would paste them.
#[tokio::test(start_paused = true)]
async fn esc_after_the_command_key_offers_no_undo() {
    let log = Log::new();
    let mut speech = FakeSpeech::new(&log, "remind me to call the dentist");
    speech.finish_delay = ms(300);
    let mut h = Harness::with_edits(
        &log,
        speech,
        FakeCleanup::new(&log, "x"),
        FakeFocus::textedit(),
        with_commands(&log, Some(Ran::Taken), None),
    );
    h.send(Event::CommandKeyDown).await;
    h.frames(0, 3).await;
    tokio::time::sleep(ms(400)).await;
    h.send(Event::KeyUp).await;
    h.until(&Status::Transcribing).await;
    h.send(Event::Esc).await;
    let seen = h.until(&Status::Idle).await;
    assert_eq!(seen, [Status::Cancelled, Status::Idle]);
    assert!(log.has("history discard 1"), "{:?}", log.entries());
}

/// Spec 381 slice 5 (R-21, R-23; second review of PR 521): with nothing selected, "summarize
/// the mail from …" in English and Spanish reaches the command handler although it opens with
/// an edit's verb; a draft's words do too while a mail thread's answer card is open. With text
/// selected they stay edits.
#[tokio::test(start_paused = true)]
async fn spec381_mail_rows_win_over_an_edit_with_nothing_selected() {
    let mail = |log: &Log, in_mail: bool| FakeEdits {
        in_mail,
        ..with_commands(log, Some(Ran::Taken), Some(Asked::Answered))
    };
    for said in [
        "Hyper, summarize the mail from Alex",
        "Hyper, resume el correo de Álex",
        // Issue 644 AC-9: the topic phrasings, spoken.
        "Hyper, summarize the email about the invoice",
        "Hyper, resume el correo sobre la factura",
    ] {
        let log = Log::new();
        let mut h = engine(&log, said, mail(&log, false));
        dictate(&h).await;
        h.until(&Status::Acted).await;
        assert!(
            position(&log, "command: ").is_some(),
            "{said}: {:?}",
            log.entries()
        );
    }
    // A draft's words: only while a mail thread's answer card is open.
    for said in ["Hyper, make it shorter", "Hyper, hazlo más corto"] {
        let log = Log::new();
        let mut h = engine(&log, said, mail(&log, true));
        dictate(&h).await;
        h.until(&Status::Acted).await;
        assert!(
            position(&log, "command: ").is_some(),
            "{said}: {:?}",
            log.entries()
        );

        let log = Log::new();
        let mut h = engine(&log, said, mail(&log, false));
        dictate(&h).await;
        h.until(&Status::SelectTextFirst).await;
        assert!(
            position(&log, "command: ").is_none(),
            "{said}: no mail card"
        );
    }
    // With text selected, an edit stays an edit.
    let log = Log::new();
    let edits = FakeEdits {
        in_mail: true,
        commands: Some(FakeCommands {
            log: log.clone(),
            ran: Some(Ran::Taken),
        }),
        ..FakeEdits::on(FakeSelection::text(&log, SELECTED))
    };
    let mut h = engine(&log, "Hyper, make it shorter", edits);
    dictate(&h).await;
    h.until(&replaced()).await;
    assert!(position(&log, "command: ").is_none(), "{:?}", log.entries());
    // Second dictation review of PR 521: when the app cannot say what is selected and the copy
    // finds nothing (it may have timed out over a real selection), every edit's words still
    // say "Select text first", a mail card open or not, in both languages.
    let unknown = |log: &Log| FakeEdits {
        in_mail: true,
        commands: Some(FakeCommands {
            log: log.clone(),
            ran: Some(Ran::Taken),
        }),
        ..FakeEdits::on(FakeSelection::with(log, Probe::Unknown { pid: None }))
    };
    for said in [
        "Hyper, make it shorter",
        "Hyper, hazlo más corto",
        "Hyper, summarize the mail from Alex",
        "Hyper, resume el correo de Álex",
    ] {
        let log = Log::new();
        let mut h = engine(&log, said, unknown(&log));
        dictate(&h).await;
        h.until(&Status::SelectTextFirst).await;
        assert!(
            position(&log, "command: ").is_none(),
            "{said}: {:?}",
            log.entries()
        );
    }

    // Without the name, the words are a dictation: pasted, never a command. Issue 644 AC-9: a
    // dictated sentence about a mail on a topic too.
    for said in [
        "summarize the mail from Alex",
        "resume el correo sobre la factura",
        "I read the email about the invoice yesterday",
    ] {
        let log = Log::new();
        let mut h = engine(&log, said, mail(&log, true));
        dictate(&h).await;
        h.until(&Status::Done {
            raw: false,
            via: None,
        })
        .await;
        assert!(
            position(&log, "command: ").is_none(),
            "{said}: {:?}",
            log.entries()
        );
        assert_eq!(log.pasted(), ["Cleaned dictation."], "{said}");
    }

    // With text selected, the summary's words are an edit too, in both languages.
    for said in [
        "Hyper, summarize the mail from Alex",
        "Hyper, resume el correo de Álex",
        "Hyper, hazlo más corto",
    ] {
        let log = Log::new();
        let edits = FakeEdits {
            in_mail: true,
            commands: Some(FakeCommands {
                log: log.clone(),
                ran: Some(Ran::Taken),
            }),
            ..FakeEdits::on(FakeSelection::text(&log, SELECTED))
        };
        let mut h = engine(&log, said, edits);
        dictate(&h).await;
        h.until(&replaced()).await;
        assert!(
            position(&log, "command: ").is_none(),
            "{said}: {:?}",
            log.entries()
        );
    }
}

/// Spec 391 issue 561, AC-12: words the inserter only copied (their field went, or a paste would
/// have landed in HyperMe's own panel) end as copied, not pasted, so the user is told.
#[tokio::test(start_paused = true)]
async fn words_only_copied_end_as_copied() {
    let log = Log::new();
    let mut edits = FakeEdits::on(FakeSelection::text(&log, SELECTED));
    edits.only_copies = true;
    let mut h = engine(&log, "see you at noon", edits);
    dictate(&h).await;
    h.until(&Status::Copied { raw: false }).await;
}

/// Spec 391 issue 561 (review of PR 568): an edit the inserter only copied replaced nothing, so
/// it ends on the card with Copy, never as "Replaced".
#[tokio::test(start_paused = true)]
async fn an_edit_only_copied_goes_to_the_card() {
    let log = Log::new();
    let mut edits = FakeEdits::on(FakeSelection::text(&log, SELECTED));
    edits.only_copies = true;
    let mut h = engine(&log, "Hyper, make this shorter", edits);
    dictate(&h).await;
    h.until(&Status::Edited {
        text: "Edited.".to_owned(),
    })
    .await;
}

// Spec 922, R-2a: with the agent's door open, a question meets the router first.

const LAST_LUNCH: &str = "Hyper, when did I last have lunch with Alex?";

/// AC-12 (R-2, R-2a): the router's answer decides who is asked. Given to the agent, the question
/// is marked as the agent's; anything else that is no command (its `answer`, a refusal, a
/// failure) is asked in Chat as today, with no error and nothing pasted.
#[tokio::test(start_paused = true)]
async fn a_question_meets_the_router_first_while_the_door_is_open() {
    for (ran, agent) in [
        (Ran::WorkItOut, " | agent"),
        (Ran::Question, ""),
        (Ran::Failed("Commands have no key".to_owned()), ""),
    ] {
        let log = Log::new();
        let edits = FakeEdits {
            door: true,
            ..with_commands(&log, Some(ran.clone()), Some(Asked::Answered))
        };
        let mut h = engine(&log, LAST_LUNCH, edits);
        dictate(&h).await;
        let seen = h.until(&Status::Answered).await;
        assert!(
            !seen.iter().any(|s| matches!(s, Status::Failed { .. })),
            "{ran:?}: {seen:?}"
        );
        h.settle().await;
        let command = position(&log, "command: when did I last have lunch with Alex?");
        let question = position(&log, "question: ");
        assert!(command.is_some() && command < question, "{ran:?}");
        let asked = format!(
            "question: when did I last have lunch with Alex? | id Some(1) | selection None \
             | app Some(\"TextEdit\"){agent}"
        );
        assert!(log.has(&asked), "{ran:?}: {:?}", log.entries());
        assert!(log.pasted().is_empty(), "{ran:?}");
        assert!(position(&log, "history failed").is_none(), "{ran:?}");
    }
}

/// R-2a: a router that never answers does not keep the question: Chat has it after the backstop.
#[tokio::test(start_paused = true)]
async fn a_question_a_late_router_holds_is_asked_in_chat() {
    let log = Log::new();
    let edits = FakeEdits {
        door: true,
        ..with_commands(&log, None, Some(Asked::Answered))
    };
    let mut h = engine(&log, LAST_LUNCH, edits);
    dictate(&h).await;
    h.until(&Status::Answered).await;
    assert!(position(&log, "question: ").is_some());
}

/// AC-11 (R-7, R-48): with the door closed a question never reaches the router.
#[tokio::test(start_paused = true)]
async fn a_question_skips_the_router_while_the_door_is_closed() {
    let log = Log::new();
    let edits = with_commands(&log, Some(Ran::WorkItOut), Some(Asked::Answered));
    let mut h = engine(&log, LAST_LUNCH, edits);
    dictate(&h).await;
    h.until(&Status::Answered).await;
    assert!(position(&log, "command: ").is_none(), "{:?}", log.entries());
    assert!(!log.entries().iter().any(|e| e.ends_with("| agent")));
    // A handler that says nothing of questions is not asked them.
    let handler = FakeCommands {
        log: Log::new(),
        ran: None,
    };
    assert!(!CommandHandler::routes_question(&handler, LAST_LUNCH));
}

/// R-2a: over a selection the question goes to the router with it, and to Chat with it, as
/// today; no copy with Cmd+C is spent on it.
#[tokio::test(start_paused = true)]
async fn a_question_over_a_selection_keeps_it() {
    let log = Log::new();
    let edits = FakeEdits {
        door: true,
        selection: FakeSelection::text(&log, "Quarterly report"),
        ..with_commands(&log, Some(Ran::Question), Some(Asked::Answered))
    };
    let mut h = engine(&log, "Hyper, what does this mean?", edits);
    dictate(&h).await;
    h.until(&Status::Answered).await;
    let has = |start: &str| {
        let entries = log.entries();
        let entry = entries.iter().find(|e| e.starts_with(start));
        entry.is_some_and(|e| e.contains("Quarterly report"))
    };
    assert!(has("command: ") && has("question: "), "{:?}", log.entries());
}

/// R-2a (spec 151, R-4): with only white space selected, the question goes to the router with no
/// selection, as it goes to Chat.
#[tokio::test(start_paused = true)]
async fn a_question_over_white_space_has_no_selection() {
    let log = Log::new();
    let edits = FakeEdits {
        door: true,
        selection: FakeSelection::text(&log, " \n\t"),
        ..with_commands(&log, Some(Ran::Question), Some(Asked::Answered))
    };
    let mut h = engine(&log, LAST_LUNCH, edits);
    dictate(&h).await;
    h.until(&Status::Answered).await;
    let command = position(&log, "command: ").expect("the router has it");
    let command = &log.entries()[command];
    assert!(!command.contains("| selection"), "{command}");
}

/// Spec 922, R-2: an answer that takes 20 s, the question kept at once, as the app does.
fn slow_answer(log: &Log, ran: Ran) -> FakeEdits {
    let edits = with_commands(log, Some(ran), None);
    FakeEdits {
        door: true,
        questions: Some(FakeQuestions {
            log: log.clone(),
            answer: Some(Asked::Answered),
            holds: true,
            takes: ms(20_000),
        }),
        ..edits
    }
}

/// R-2 (review of PR 1413): once the agent's request is kept, the engine is free while the answer
/// is worked out: a plain dictation is recorded and pasted meanwhile, its audio not lost, and the
/// answer still comes.
#[tokio::test(start_paused = true)]
async fn a_dictation_is_pasted_while_the_agent_works() {
    let log = Log::new();
    let mut h = engine(&log, LAST_LUNCH, slow_answer(&log, Ran::WorkItOut));
    dictate(&h).await;
    h.until(&Status::Acted).await;
    h.settle().await;
    assert!(
        log.has("history discard 1"),
        "the thread holds it: {:?}",
        log.entries()
    );

    h.switch
        .send(std::sync::Arc::new(hyperme_core::dictation::Providers {
            speech: FakeSpeech::new(&log, "The report is ready."),
            cleanup: FakeCleanup::new(&log, "The report is ready."),
        }))
        .unwrap();
    dictate(&h).await;
    let seen = h
        .until(&Status::Done {
            raw: false,
            via: None,
        })
        .await;
    assert!(seen.contains(&Status::Recording), "{seen:?}");
    assert!(!seen.contains(&Status::StillWorking), "{seen:?}");
    assert_eq!(log.pasted().len(), 1, "{:?}", log.entries());
    assert!(
        position(&log, "question answered").is_none(),
        "pasted before the answer came"
    );

    tokio::time::sleep(ms(20_000)).await;
    h.settle().await;
    assert!(log.has("question answered"), "{:?}", log.entries());
}

/// Spec 271, R-23: Chat's own question still holds the engine until it is answered.
#[tokio::test(start_paused = true)]
async fn a_chat_question_still_holds_the_engine() {
    let log = Log::new();
    let mut h = engine(&log, LAST_LUNCH, slow_answer(&log, Ran::Question));
    dictate(&h).await;
    h.until(&Status::Question).await;
    h.send(Event::KeyDown).await;
    let seen = h.until(&Status::Answered).await;
    assert!(seen.contains(&Status::StillWorking), "{seen:?}");
    assert!(!seen.contains(&Status::Acted), "{seen:?}");
}
