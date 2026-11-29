//! Voice edits, slice 3: the engine routes "Hyper, …" over a selection to an edit and replaces
//! it (`specs/151-voice-edits/spec.md`). Every trait is faked; tokio's clock is paused, except
//! where a real thread blocks (the selection probe).

mod common;

use std::time::Instant;

use common::*;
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

/// AC-19 (R-33): with the 0.2 preview switch off, the selection is never read and "Hyper, make
/// this shorter" over a selection is pasted as a dictation.
#[tokio::test(start_paused = true)]
async fn ac19_with_the_preview_off_dictation_is_exactly_0_1() {
    let log = Log::new();
    let mut edits = FakeEdits::on(FakeSelection::text(&log, SELECTED));
    edits.preview = false;
    let mut h = engine(&log, "Hyper, make this shorter", edits);
    dictate(&h).await;
    h.until(&Status::Done {
        raw: false,
        via: None,
    })
    .await;
    assert!(!log.has("probe start"));
    assert!(!log.has("copy selection"));
    assert!(edits_requested(&log).is_empty());
    assert_eq!(log.pasted(), ["Cleaned dictation."]);
}
