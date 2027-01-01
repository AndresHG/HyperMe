//! Slice 3: the dictation state machine with every trait faked. Tests cite the acceptance
//! criteria in `specs/25-dictation-core/spec.md`. The clock is tokio's paused clock, so delays
//! are exact and the tests take no real time, except AC-11, which measures real overhead.

mod common;

use common::*;
use hyperme_core::dictation::{Event, Status, format_short};
use hyperme_core::traits::ErrorKind;

/// AC-1: key-down starts capture, and opens the speech session and the cleanup warm-up in
/// parallel; the machine reaches `Recording` before either connection completes.
#[tokio::test(start_paused = true)]
async fn key_down_records_before_connections_complete() {
    let log = Log::new();
    let mut speech = FakeSpeech::new(&log, "hello there my friend, how are you");
    speech.open_delay = ms(300);
    let mut cleanup = FakeCleanup::new(&log, "Hello there, my friend. How are you?");
    cleanup.warm_delay = ms(200);
    let mut h = Harness::start(&log, speech, cleanup, settings());

    h.send(Event::KeyDown).await;
    h.until(&Status::Recording).await;
    // Recording goes out before the engine opens the connections and the history row (it
    // yields to the status task first, review of #459); let it run on, with no time passing.
    h.settle().await;
    // Both connections started, neither finished, and no time has passed.
    assert!(log.has("mic start"));
    assert!(log.has("speech open start"));
    assert!(log.has("warm start"));
    assert!(!log.has("speech opened"));
    assert!(!log.has("warmed"));
    assert_eq!(log.at("speech open start"), Some(0));
    assert_eq!(log.at("warm start"), Some(0));

    // Audio captured before the session opened is buffered and sent, in order, when it opens.
    h.frames(0, 5).await;
    tokio::time::sleep(ms(400)).await;
    assert_eq!(log.at("speech opened"), Some(300));
    assert_eq!(log.at("warmed"), Some(200));
    h.frames(5, 2).await;
    h.send(Event::KeyUp).await;
    h.until(&Status::Done {
        raw: false,
        via: None,
    })
    .await;

    let audio: Vec<String> = log
        .entries()
        .into_iter()
        .filter(|e| e.starts_with("audio"))
        .collect();
    assert_eq!(
        audio,
        ["audio 2400 from 0", "audio 480 from 5", "audio 480 from 6"]
    );
    assert_eq!(log.pasted(), ["Hello there, my friend. How are you?"]);
}

/// AC-2, R-2: capture starts at key-down, before the history entry is created, so the SQLite
/// insert and the audio file do not add to key-down latency.
#[tokio::test(start_paused = true)]
async fn mic_starts_before_the_history_entry() {
    let log = Log::new();
    let speech = FakeSpeech::new(&log, "hello there my friend, how are you");
    let cleanup = FakeCleanup::new(&log, "Hello there, my friend. How are you?");
    let mut h = Harness::start(&log, speech, cleanup, settings());
    h.send(Event::KeyDown).await;
    h.until(&Status::Recording).await;
    // Recording goes out before the engine opens the connections and the history row (it
    // yields to the status task first, review of #459); let it run on, with no time passing.
    h.settle().await;
    let begin = log
        .entries()
        .iter()
        .position(|e| e.starts_with("history begin"))
        .unwrap_or_else(|| panic!("no history begin in {:?}", log.entries()));
    assert!(log.index("mic start") < begin, "{:?}", log.entries());
}

/// AC-4: a hold shorter than the minimum ends in `Idle` with nothing pasted and the session
/// closed.
#[tokio::test(start_paused = true)]
async fn short_hold_cancels() {
    let log = Log::new();
    let speech = FakeSpeech::new(&log, "should never be pasted");
    let mut h = Harness::start(&log, speech, FakeCleanup::new(&log, "x"), settings());

    h.send(Event::KeyDown).await;
    h.until(&Status::Recording).await;
    tokio::time::sleep(ms(249)).await;
    h.send(Event::KeyUp).await;
    let seen = h.until(&Status::Idle).await;
    assert!(seen.contains(&Status::Cancelled), "{seen:?}");
    assert!(log.has("session closed"), "{:?}", log.entries());
    assert!(!log.has("finalize"));
    assert!(log.has("mic stop"));
    assert!(log.pasted().is_empty());
}

/// AC-4: a short hold while the session is still opening drops the open attempt.
#[tokio::test(start_paused = true)]
async fn short_hold_while_opening_cancels() {
    let log = Log::new();
    let mut speech = FakeSpeech::new(&log, "should never be pasted");
    // Past the tap at 100 ms and the double-tap window after it (#167 AC-2).
    speech.open_delay = ms(1000);
    let mut h = Harness::start(&log, speech, FakeCleanup::new(&log, "x"), settings());

    h.send(Event::KeyDown).await;
    h.until(&Status::Recording).await;
    tokio::time::sleep(ms(100)).await;
    h.send(Event::KeyUp).await;
    h.until(&Status::Idle).await;
    tokio::time::sleep(ms(2000)).await;
    assert!(
        !log.has("speech opened"),
        "the open attempt went on: {:?}",
        log.entries()
    );
    assert!(log.pasted().is_empty());
}

/// AC-4: Esc at any point before paste ends in `Idle` with nothing pasted and the session
/// closed: while recording, while transcribing, and while cleaning. #1486 AC-1, AC-4: once
/// recording has ended the dictation is kept for Undo; before that it is deleted.
#[tokio::test(start_paused = true)]
async fn esc_cancels_at_every_stage() {
    for stage in [Status::Recording, Status::Transcribing, Status::Cleaning] {
        let log = Log::new();
        let mut speech = FakeSpeech::new(&log, "this is long enough to clean up");
        speech.finish_delay = ms(300);
        let mut cleanup = FakeCleanup::new(&log, "This is long enough to clean up.");
        cleanup.delay = ms(300);
        let mut h = Harness::start(&log, speech, cleanup, settings());

        h.send(Event::KeyDown).await;
        h.until(&Status::Recording).await;
        // The session is open before Esc, as a real Esc comes later than the next poll.
        h.settle().await;
        if stage != Status::Recording {
            tokio::time::sleep(ms(500)).await;
            h.send(Event::KeyUp).await;
            h.until(&stage).await;
        }
        h.send(Event::Esc).await;
        let seen = h.until(&Status::Idle).await;
        let (said, row) = if stage == Status::Recording {
            (Status::Cancelled, "history discard 1")
        } else {
            (Status::CancelledKept { id: 1 }, "history cancelled 1")
        };
        assert_eq!(seen, [said, Status::Idle], "{stage:?}");
        assert!(log.has(row), "{stage:?}: {:?}", log.entries());
        tokio::time::sleep(ms(1000)).await;
        h.settle().await;
        assert!(
            log.pasted().is_empty(),
            "{stage:?}: pasted {:?}",
            log.pasted()
        );
        assert!(log.has("session closed"), "{stage:?}: {:?}", log.entries());
        assert!(log.has("mic stop"), "{stage:?}");
    }
}

/// Reviews of #466: the engine yields right after Recording, so an Esc can arrive before it
/// has opened the connections or the history row. It still cancels: the microphone stops,
/// nothing is pasted, and any session it opened is closed.
#[tokio::test(start_paused = true)]
async fn esc_right_after_recording_cancels() {
    let log = Log::new();
    let speech = FakeSpeech::new(&log, "this is long enough to clean up");
    let cleanup = FakeCleanup::new(&log, "This is long enough to clean up.");
    let mut h = Harness::start(&log, speech, cleanup, settings());

    h.send(Event::KeyDown).await;
    h.until(&Status::Recording).await;
    h.send(Event::Esc).await;
    let seen = h.until(&Status::Idle).await;
    assert!(seen.contains(&Status::Cancelled), "{seen:?}");
    tokio::time::sleep(ms(1000)).await;
    h.settle().await;
    assert!(log.pasted().is_empty(), "pasted {:?}", log.pasted());
    assert!(log.has("mic stop"), "{:?}", log.entries());
    assert!(
        !log.has("speech open start") || log.has("session closed"),
        "a session was left open: {:?}",
        log.entries()
    );
}

/// AC-5: at the maximum length, recording stops and the dictation is processed as if the key
/// had been released. The late key-up is ignored.
#[tokio::test(start_paused = true)]
async fn maximum_length_processes_the_dictation() {
    let log = Log::new();
    let speech = FakeSpeech::new(&log, "a very long dictation that goes on");
    let cleanup = FakeCleanup::new(&log, "A very long dictation that goes on.");
    let mut h = Harness::start(&log, speech, cleanup, settings());

    h.send(Event::KeyDown).await;
    h.until(&Status::Recording).await;
    h.until(&Status::Transcribing).await;
    assert_eq!(log.at("mic stop"), Some(300_000));
    assert_eq!(log.at("finalize"), Some(300_000));
    h.until(&Status::Done {
        raw: false,
        via: None,
    })
    .await;
    h.send(Event::KeyUp).await;
    h.until(&Status::Idle).await;
    h.settle().await;
    assert_eq!(log.pasted(), ["A very long dictation that goes on."]);
}

/// AC-6: on release the finalize message is sent, and the text is pasted only after the final
/// transcript.
#[tokio::test(start_paused = true)]
async fn release_finalizes_then_pastes() {
    let log = Log::new();
    let mut speech = FakeSpeech::new(&log, "send the report to the team today");
    speech.finish_delay = ms(250);
    let cleanup = FakeCleanup::new(&log, "Send the report to the team today.");
    let mut h = Harness::start(&log, speech, cleanup, settings());

    h.send(Event::KeyDown).await;
    h.frames(0, 3).await;
    tokio::time::sleep(ms(1000)).await;
    h.send(Event::KeyUp).await;
    h.until(&Status::Done {
        raw: false,
        via: None,
    })
    .await;

    assert_eq!(log.at("finalize"), Some(1000));
    assert_eq!(log.at("final transcript"), Some(1250));
    let paste = "paste: Send the report to the team today.";
    assert!(log.index("finalize") < log.index("final transcript"));
    assert!(log.index("final transcript") < log.index(paste));
    // R-11: the cleanup gets the transcript and the frontmost app's name.
    assert!(
        log.has("clean: send the report to the team today [TextEdit]"),
        "{:?}",
        log.entries()
    );
}

/// AC-9: transcripts under the short-dictation threshold skip cleanup and get only a capital
/// letter and a full stop.
#[tokio::test(start_paused = true)]
async fn short_transcripts_skip_cleanup() {
    let log = Log::new();
    let speech = FakeSpeech::new(&log, "sounds good");
    let mut h = Harness::start(
        &log,
        speech,
        FakeCleanup::new(&log, "never used"),
        settings(),
    );

    h.send(Event::KeyDown).await;
    tokio::time::sleep(ms(600)).await;
    h.send(Event::KeyUp).await;
    let seen = h
        .until(&Status::Done {
            raw: false,
            via: None,
        })
        .await;
    assert!(!seen.contains(&Status::Cleaning), "{seen:?}");
    assert!(!log.entries().iter().any(|e| e.starts_with("clean:")));
    assert_eq!(log.pasted(), ["Sounds good."]);
}

/// AC-9 (R-13): the short-dictation format.
#[test]
fn short_format() {
    assert_eq!(format_short("sounds good"), "Sounds good.");
    assert_eq!(format_short("  vale  "), "Vale.");
    assert_eq!(format_short("is it done?"), "Is it done?");
    assert_eq!(format_short("¡qué bien!"), "¡Qué bien!");
    assert_eq!(format_short("ok."), "Ok.");
    assert_eq!(format_short("Already Capital"), "Already Capital.");
}

/// Issue 219, AC-3 and AC-4: the app in front shapes the cleaned text. Slack loses the final
/// full stop of a short message; a terminal gets one line, even if the model broke it.
#[tokio::test(start_paused = true)]
async fn the_app_in_front_shapes_the_text() {
    for (app, reply, pasted) in [
        (
            "Slack",
            "Sounds good, see you there.",
            "Sounds good, see you there",
        ),
        (
            "iTerm2",
            "git status\n- then git diff",
            "git status then git diff",
        ),
        (
            "Mail",
            "Sounds good, see you there.",
            "Sounds good, see you there.",
        ),
    ] {
        let log = Log::new();
        let speech = FakeSpeech::new(&log, "sounds good see you there then");
        let focus = FakeFocus::textedit();
        *focus.app.lock().unwrap() = app.to_owned();
        let mut h = Harness::start_with(
            &log,
            speech,
            FakeCleanup::new(&log, reply),
            settings(),
            focus,
        );
        h.send(Event::KeyDown).await;
        tokio::time::sleep(ms(600)).await;
        h.send(Event::KeyUp).await;
        h.until(&Status::Done {
            raw: false,
            via: None,
        })
        .await;
        assert_eq!(log.pasted(), [pasted], "{app}");
    }
}

/// AC-9 (R-14): an empty transcript pastes nothing and says "Nothing heard".
#[tokio::test(start_paused = true)]
async fn empty_transcript_pastes_nothing() {
    let log = Log::new();
    let speech = FakeSpeech::new(&log, "   ");
    let mut h = Harness::start(
        &log,
        speech,
        FakeCleanup::new(&log, "never used"),
        settings(),
    );

    h.send(Event::KeyDown).await;
    tokio::time::sleep(ms(600)).await;
    h.send(Event::KeyUp).await;
    let seen = h.until(&Status::Idle).await;
    assert!(seen.contains(&Status::NothingHeard), "{seen:?}");
    assert!(log.pasted().is_empty());
}

/// R-12: past the cleanup deadline the raw transcript is pasted, at the deadline.
#[tokio::test(start_paused = true)]
async fn slow_cleanup_pastes_raw_at_the_deadline() {
    let log = Log::new();
    let speech = FakeSpeech::new(&log, "this one takes the cleanup too long");
    let mut cleanup = FakeCleanup::new(&log, "never in time");
    cleanup.delay = ms(5000);
    let mut h = Harness::start(&log, speech, cleanup, settings());

    h.send(Event::KeyDown).await;
    tokio::time::sleep(ms(1000)).await;
    h.send(Event::KeyUp).await;
    h.until(&Status::Done {
        raw: true,
        via: None,
    })
    .await;
    assert_eq!(log.pasted(), ["this one takes the cleanup too long"]);
    let pasted_at = log
        .at("paste: this one takes the cleanup too long")
        .unwrap();
    assert_eq!(pasted_at, 1000 + 1500);
}

/// R-12, #1233 AC-8: the deadline grows a quarter of a second for each whole 100 words, not under
/// 100, and never past 3250 ms, so a 10-minute dictation waits no longer either.
#[tokio::test(start_paused = true)]
async fn a_long_dictations_cleanup_gets_more_time_up_to_a_ceiling() {
    for (words, deadline) in [
        (99, 1500),
        (100, 1750),
        (250, 2000),
        (700, 3250),
        (3000, 3250),
    ] {
        let log = Log::new();
        let raw = vec!["word"; words].join(" ");
        let mut cleanup = FakeCleanup::new(&log, "never in time");
        cleanup.delay = ms(20_000);
        let mut h = Harness::start(&log, FakeSpeech::new(&log, &raw), cleanup, settings());
        h.send(Event::KeyDown).await;
        tokio::time::sleep(ms(1000)).await;
        h.send(Event::KeyUp).await;
        h.until(&Status::Done {
            raw: true,
            via: None,
        })
        .await;
        assert_eq!(log.pasted(), [raw.as_str()]);
        let pasted_at = log.at(&format!("paste: {raw}")).unwrap();
        assert_eq!(pasted_at, 1000 + deadline, "{words} words");
    }
}

/// R-20: a cleanup error pastes the raw transcript, marked as raw.
#[tokio::test(start_paused = true)]
async fn failed_cleanup_pastes_raw() {
    let log = Log::new();
    let speech = FakeSpeech::new(&log, "the cleanup host is down today");
    let mut cleanup = FakeCleanup::new(&log, "");
    cleanup.reply = Err(err(ErrorKind::Network, "connection refused"));
    let mut h = Harness::start(&log, speech, cleanup, settings());

    h.send(Event::KeyDown).await;
    tokio::time::sleep(ms(1000)).await;
    h.send(Event::KeyUp).await;
    h.until(&Status::Done {
        raw: true,
        via: None,
    })
    .await;
    assert_eq!(log.pasted(), ["the cleanup host is down today"]);
}

/// R-19: when the speech session cannot open, the error is shown and nothing is pasted.
#[tokio::test(start_paused = true)]
async fn speech_failure_pastes_nothing() {
    let log = Log::new();
    let mut speech = FakeSpeech::new(&log, "never heard");
    speech.open_delay = ms(100);
    speech.open_error = Some(err(ErrorKind::Network, "speech host unreachable"));
    let mut h = Harness::start(&log, speech, FakeCleanup::new(&log, "x"), settings());

    h.send(Event::KeyDown).await;
    let seen = h.until(&Status::Idle).await;
    assert!(
        seen.iter()
            .any(|s| matches!(s, Status::Failed { message, retry: true } if message.contains("speech host unreachable"))),
        "{seen:?}"
    );
    assert!(log.has("mic stop"));
    assert!(log.pasted().is_empty());
}

/// Design, "The state machine": a key-down while working is ignored, with "Still working".
#[tokio::test(start_paused = true)]
async fn key_down_while_working_is_ignored() {
    let log = Log::new();
    let mut speech = FakeSpeech::new(&log, "the first dictation is still running");
    speech.finish_delay = ms(500);
    let cleanup = FakeCleanup::new(&log, "The first dictation is still running.");
    let mut h = Harness::start(&log, speech, cleanup, settings());

    h.send(Event::KeyDown).await;
    tokio::time::sleep(ms(600)).await;
    h.send(Event::KeyUp).await;
    h.until(&Status::Transcribing).await;
    h.send(Event::KeyDown).await;
    h.until(&Status::StillWorking).await;
    h.send(Event::KeyUp).await;
    h.until(&Status::Idle).await;
    h.settle().await;
    assert_eq!(log.pasted(), ["The first dictation is still running."]);
    assert_eq!(
        log.entries().iter().filter(|e| *e == "mic start").count(),
        1
    );

    // And the next dictation works.
    h.send(Event::KeyDown).await;
    tokio::time::sleep(ms(600)).await;
    h.send(Event::KeyUp).await;
    h.until(&Status::Idle).await;
    h.settle().await;
    assert_eq!(log.pasted().len(), 2);
}

/// R-17 (the core half of AC-14): with secure input on (a password field has focus), holding
/// the hotkey records nothing, opens no connection and says so in the pill.
#[tokio::test(start_paused = true)]
async fn secure_input_records_nothing() {
    let log = Log::new();
    let speech = FakeSpeech::new(&log, "my password is hunter2");
    let cleanup = FakeCleanup::new(&log, "never used");
    let mut h = Harness::start_with(
        &log,
        speech,
        cleanup,
        settings(),
        FakeFocus {
            secure: true,
            secure_now: Default::default(),
            ..FakeFocus::textedit()
        },
    );

    h.send(Event::KeyDown).await;
    let seen = h.until(&Status::Idle).await;
    assert_eq!(seen, [Status::SecureInput, Status::Idle]);
    h.send(Event::KeyUp).await;
    h.settle().await;
    assert!(log.entries().is_empty(), "{:?}", log.entries());
}

/// AC-11: with zero-latency fakes, the pipeline's own overhead from release to paste sent is
/// under 20 ms at the 90th percentile. Real clock, 100 dictations.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn pipeline_overhead_is_under_20_ms() {
    let log = Log::new();
    let speech = FakeSpeech::new(&log, "a normal sentence with enough words to clean");
    let cleanup = FakeCleanup::new(&log, "A normal sentence with enough words to clean.");
    let mut settings = settings();
    settings.min_hold = std::time::Duration::ZERO;
    let mut h = Harness::start(&log, speech, cleanup, settings);

    let mut overheads = Vec::new();
    for _ in 0..100 {
        h.send(Event::KeyDown).await;
        h.until(&Status::Recording).await;
        h.frames(0, 5).await;
        let released = std::time::Instant::now();
        h.send(Event::KeyUp).await;
        h.until(&Status::Done {
            raw: false,
            via: None,
        })
        .await;
        overheads.push(released.elapsed());
        h.until(&Status::Idle).await;
    }
    overheads.sort();
    let p90 = overheads[89];
    println!("AC-11 overhead: p50 {:?}, p90 {p90:?}", overheads[49]);
    assert!(p90 < ms(20), "p90 overhead {p90:?}");
    assert_eq!(log.pasted().len(), 100);
}

/// AC-15 (core half): the dictation's audio goes to the history as it is captured, with the
/// app's name, and its text when it is pasted; a cancelled dictation and one where nothing was
/// heard are discarded.
#[tokio::test(start_paused = true)]
async fn history_gets_the_audio_and_the_text() {
    let log = Log::new();
    let speech = FakeSpeech::new(&log, "remember to buy milk on the way home");
    let cleanup = FakeCleanup::new(&log, "Remember to buy milk on the way home.");
    let history = FakeHistory::new(&log);
    let mut h = Harness::start_full(
        &log,
        speech,
        cleanup,
        settings(),
        FakeFocus::textedit(),
        history.clone(),
    );

    h.send(Event::KeyDown).await;
    h.frames(0, 10).await;
    tokio::time::sleep(ms(600)).await;
    h.send(Event::KeyUp).await;
    h.until(&Status::Done {
        raw: false,
        via: None,
    })
    .await;
    assert!(log.has("history begin 1 [TextEdit]"), "{:?}", log.entries());
    assert_eq!(history.samples(1), 4800);
    assert!(log.has("history done 1: Remember to buy milk on the way home. (en)"));

    // A tap is discarded.
    h.send(Event::KeyDown).await;
    h.send(Event::KeyUp).await;
    h.until(&Status::Cancelled).await;
    h.until(&Status::Idle).await;
    assert!(log.has("history discard 2"));
}

#[tokio::test(start_paused = true)]
async fn nothing_heard_is_discarded() {
    let log = Log::new();
    let speech = FakeSpeech::new(&log, "");
    let history = FakeHistory::new(&log);
    let mut h = Harness::start_full(
        &log,
        speech,
        FakeCleanup::new(&log, "x"),
        settings(),
        FakeFocus::textedit(),
        history,
    );
    h.send(Event::KeyDown).await;
    tokio::time::sleep(ms(600)).await;
    h.send(Event::KeyUp).await;
    h.until(&Status::NothingHeard).await;
    h.until(&Status::Idle).await;
    assert!(log.has("history discard 1"));
}

/// AC-23 (core half, R-31): when the speech connection drops, the audio is kept and Retry is
/// offered; a retry against a working provider sends the saved audio again and pastes the
/// transcript.
#[tokio::test(start_paused = true)]
async fn a_dropped_dictation_can_be_retried() {
    let log = Log::new();
    let speech = FakeSpeech::new(&log, "the connection dropped but the words were kept");
    *speech.finish_error.lock().unwrap() = Some(err(ErrorKind::Network, "connection reset"));
    let finish_error = speech.finish_error.clone();
    let cleanup = FakeCleanup::new(&log, "The connection dropped, but the words were kept.");
    let history = FakeHistory::new(&log);
    let mut h = Harness::start_full(
        &log,
        speech,
        cleanup,
        settings(),
        FakeFocus::textedit(),
        history.clone(),
    );

    h.send(Event::KeyDown).await;
    h.frames(0, 25).await;
    tokio::time::sleep(ms(600)).await;
    h.send(Event::KeyUp).await;
    let seen = h.until(&Status::Idle).await;
    assert!(
        seen.iter().any(|s| matches!(s, Status::Failed { message, retry: true } if message.contains("connection reset"))),
        "{seen:?}"
    );
    assert!(log.has("history failed 1"));
    assert!(log.pasted().is_empty());
    assert_eq!(history.samples(1), 25 * 480);

    // The provider works again; Retry sends the saved audio and pastes.
    *finish_error.lock().unwrap() = None;
    let before = log.entries().len();
    h.send(Event::Retry(None)).await;
    h.until(&Status::Done {
        raw: false,
        via: None,
    })
    .await;
    let retried: Vec<String> = log.entries()[before..]
        .iter()
        .filter(|e| e.starts_with("audio"))
        .cloned()
        .collect();
    assert_eq!(retried, [format!("audio {} from 0", 25 * 480)]);
    assert_eq!(
        log.pasted(),
        ["The connection dropped, but the words were kept."]
    );
    assert!(log.has("history done 1: The connection dropped, but the words were kept. (en)"));

    // Nothing is left to retry.
    h.send(Event::Retry(None)).await;
    h.until(&Status::Idle).await;
    h.settle().await;
    assert_eq!(log.pasted().len(), 1);
}

/// R-31: a retry after the user moved to another app copies the text instead of pasting it.
#[tokio::test(start_paused = true)]
async fn a_retry_in_another_app_copies() {
    let log = Log::new();
    let speech = FakeSpeech::new(&log, "this goes to the clipboard after the retry");
    *speech.finish_error.lock().unwrap() = Some(err(ErrorKind::Network, "connection reset"));
    let finish_error = speech.finish_error.clone();
    let cleanup = FakeCleanup::new(&log, "This goes to the clipboard after the retry.");
    let focus = FakeFocus::textedit();
    let frontmost = focus.app.clone();
    let mut h = Harness::start_full(
        &log,
        speech,
        cleanup,
        settings(),
        focus,
        FakeHistory::new(&log),
    );

    h.send(Event::KeyDown).await;
    tokio::time::sleep(ms(600)).await;
    h.send(Event::KeyUp).await;
    h.until(&Status::Idle).await;
    *finish_error.lock().unwrap() = None;
    *frontmost.lock().unwrap() = "Safari".to_owned();
    h.send(Event::Retry(None)).await;
    h.until(&Status::Copied { raw: false }).await;
    assert!(log.pasted().is_empty());
    assert!(log.has("copy: This goes to the clipboard after the retry."));
}

/// R-31: a retry that fails again keeps the audio and offers Retry again.
#[tokio::test(start_paused = true)]
async fn a_failed_retry_can_be_retried() {
    let log = Log::new();
    let speech = FakeSpeech::new(&log, "still failing");
    *speech.finish_error.lock().unwrap() = Some(err(ErrorKind::Network, "connection reset"));
    let mut h = Harness::start(&log, speech, FakeCleanup::new(&log, "x"), settings());
    h.send(Event::KeyDown).await;
    tokio::time::sleep(ms(600)).await;
    h.send(Event::KeyUp).await;
    h.until(&Status::Idle).await;
    h.send(Event::Retry(None)).await;
    let seen = h.until(&Status::Idle).await;
    assert!(
        seen.iter()
            .any(|s| matches!(s, Status::Failed { retry: true, .. })),
        "{seen:?}"
    );
    h.send(Event::Retry(None)).await;
    let seen = h.until(&Status::Idle).await;
    assert!(
        seen.iter()
            .any(|s| matches!(s, Status::Failed { retry: true, .. })),
        "{seen:?}"
    );
}

/// AC-24 (R-32): the start and stop sounds play when the setting is on, and not when it is off.
#[tokio::test(start_paused = true)]
async fn sounds_follow_the_setting() {
    for on in [true, false] {
        let log = Log::new();
        let mut settings = settings();
        settings.sounds = on;
        let speech = FakeSpeech::new(&log, "ok then");
        let mut h = Harness::start(&log, speech, FakeCleanup::new(&log, "x"), settings);
        h.send(Event::KeyDown).await;
        h.until(&Status::Recording).await;
        let started = log.has("sound Start");
        tokio::time::sleep(ms(600)).await;
        h.send(Event::KeyUp).await;
        h.until(&Status::Idle).await;
        assert_eq!(started, on, "start sound with sounds = {on}");
        assert_eq!(log.has("sound Stop"), on, "stop sound with sounds = {on}");
        if on {
            assert!(
                log.index("sound Stop") < log.index("finalize"),
                "the stop sound plays at release"
            );
        }
    }
}

/// #441 (AC-2, R-32): Recording is sent once the microphone has started, without waiting for
/// the start sound, which `NSSound` plays on the caller's thread in 13 ms at the median and up
/// to 77 ms (docs/results/2026-12-04-keydown-breakdown.md). Real time on two threads: the fake
/// sound holds the engine's thread for 2 s; Recording must arrive well before that.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn recording_does_not_wait_for_the_start_sound() {
    let log = Log::new();
    let speech = FakeSpeech::new(&log, "ok then");
    let block = std::time::Duration::from_secs(2);
    let mut h =
        Harness::start_slow_sound(&log, speech, FakeCleanup::new(&log, "x"), settings(), block);
    let pressed = std::time::Instant::now();
    h.send(Event::KeyDown).await;
    h.until(&Status::Recording).await;
    let waited = pressed.elapsed();
    assert!(
        waited < block / 2,
        "Recording took {waited:?}, the sound holds {block:?}"
    );
}

/// Review of #459: the work after Recording on the engine's thread (the frontmost app, the
/// history row) must not hold Recording back from the status task, which the engine's send
/// woke onto the same worker.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn recording_does_not_wait_for_the_work_after_it() {
    let log = Log::new();
    let speech = FakeSpeech::new(&log, "ok then");
    let block = std::time::Duration::from_secs(2);
    let mut h = Harness::start_with(
        &log,
        speech,
        FakeCleanup::new(&log, "x"),
        settings(),
        FakeFocus {
            app_blocks: block,
            ..FakeFocus::textedit()
        },
    );
    // Read statuses on a spawned task, as the app does: the engine's send then wakes it onto
    // the engine's own worker.
    let waited = tokio::spawn(async move {
        let pressed = std::time::Instant::now();
        h.send(Event::KeyDown).await;
        h.until(&Status::Recording).await;
        (pressed.elapsed(), h)
    })
    .await
    .unwrap()
    .0;
    assert!(
        waited < block / 2,
        "Recording took {waited:?}, the frontmost app holds {block:?}"
    );
}

/// AC-20 (R-30): with timing on, each pasted dictation writes one line of stage timings, as ms
/// from key-down and from key release (flowbench's stt_ms, first_ms, total_ms), and no text.
#[tokio::test(start_paused = true)]
async fn timing_on_writes_one_line_of_numbers_per_dictation() {
    let log = Log::new();
    let mut speech = FakeSpeech::new(&log, "please send the quarterly numbers to the team");
    speech.finish_delay = ms(300);
    let mut cleanup = FakeCleanup::new(&log, "Please send the quarterly numbers to the team.");
    cleanup.delay = ms(120);
    let settings = settings();
    let timing = FakeTiming::default();
    let mut h = Harness::start_timed(&log, speech, cleanup, settings, timing.clone(), true);

    h.send(Event::KeyDown).await;
    tokio::time::sleep(ms(40)).await;
    h.frames(0, 5).await;
    tokio::time::sleep(ms(960)).await;
    h.send(Event::KeyUp).await;
    h.until(&Status::Done {
        raw: false,
        via: None,
    })
    .await;

    let lines = timing.lines.lock().unwrap().clone();
    assert_eq!(lines.len(), 1);
    let line = &lines[0];
    assert_eq!(line.first_audio_ms, Some(40));
    assert_eq!(line.release_ms, 1000);
    assert_eq!(line.stt_ms, 300);
    assert_eq!(line.first_ms, Some(420));
    assert_eq!(line.total_ms, 420);
    assert_eq!(line.paste_ms, 420);
    assert_eq!(line.language.as_deref(), Some("en"));
    assert_eq!(line.words, 8);
    assert!(!line.fallback);
    let shown = format!("{line:?}");
    assert!(
        !shown.contains("quarterly"),
        "the timing line holds text: {shown}"
    );
}

/// #1224 AC-1, AC-2: the timing line also gives the first captured sample, which the
/// microphone reports as an age at the first frame (the fake's is 21 ms, two 512-frame
/// buffers at 48 kHz); the first frame's own time is unchanged.
#[tokio::test(start_paused = true)]
async fn timing_logs_the_first_sample_before_the_first_frame() {
    let log = Log::new();
    let timing = FakeTiming::default();
    let speech = FakeSpeech::new(&log, "please send the quarterly numbers to the team");
    let cleanup = FakeCleanup::new(&log, "Please send the quarterly numbers to the team.");
    let mut h = Harness::start_timed(&log, speech, cleanup, settings(), timing.clone(), true);

    // AC-10: the key went down 43 ms before the engine took the event, as on a loaded Mac.
    let pressed = tokio::time::Instant::now().into_std();
    tokio::time::sleep(ms(43)).await;
    h.send(Event::KeyDown).await;
    h.send(Event::PressedAt(pressed)).await;
    tokio::time::sleep(ms(40)).await;
    h.frames(0, 5).await;
    tokio::time::sleep(ms(960)).await;
    h.send(Event::KeyUp).await;
    h.until(&Status::Done {
        raw: false,
        via: None,
    })
    .await;

    let line = timing.lines.lock().unwrap()[0].clone();
    assert_eq!(
        (line.first_audio_ms, line.first_sample_ms),
        (Some(40), Some(62))
    );
}

/// #1224 AC-10: the microphone starts on the key-down alone; the press time comes after it and
/// labels the trace. The press of a hands-free lock never replaces the first one, and a
/// start with no key (the ask box's microphone) has no wait and no first sample.
#[tokio::test(start_paused = true)]
async fn the_microphone_never_waits_for_the_press_time() {
    let log = Log::new();
    let speech = FakeSpeech::new(&log, "please send the quarterly numbers to the team");
    let cleanup = FakeCleanup::new(&log, "Please send the quarterly numbers to the team.");
    let timing = FakeTiming::default();
    let mut h = Harness::start_timed(&log, speech, cleanup, settings(), timing.clone(), true);
    let done = Status::Done {
        raw: false,
        via: None,
    };

    let pressed = tokio::time::Instant::now().into_std();
    tokio::time::sleep(ms(5)).await;
    h.send(Event::KeyDown).await;
    h.until(&Status::Recording).await;
    assert!(
        log.entries().contains(&"mic start".to_owned()),
        "the microphone waited for the press time"
    );
    h.send(Event::PressedAt(pressed)).await;
    h.frames(0, 5).await;
    tokio::time::sleep(ms(100)).await;
    h.send(Event::KeyUp).await;
    tokio::time::sleep(ms(50)).await;
    h.send(Event::KeyDown).await;
    // On a loaded Mac both presses of a double tap can come before the engine takes the first.
    h.send(Event::PressedAt(pressed + ms(2))).await;
    tokio::time::sleep(ms(900)).await;
    h.send(Event::KeyDown).await;
    h.until(&done).await;
    h.until(&Status::Idle).await;

    // The ask box's microphone: no press of its own, and a key pressed later is not one.
    h.send(Event::KeyDown).await;
    tokio::time::sleep(ms(40)).await;
    h.frames(0, 5).await;
    h.send(Event::PressedAt(tokio::time::Instant::now().into_std()))
        .await;
    tokio::time::sleep(ms(900)).await;
    h.send(Event::KeyUp).await;
    h.until(&done).await;
    h.until(&Status::Idle).await;

    let waits: Vec<_> = h
        .traces
        .all()
        .iter()
        .map(|t| t.root().u64("press_wait_us"))
        .collect();
    assert_eq!(waits, [Some(5_000), None]);
    assert_eq!(timing.lines.lock().unwrap()[1].first_sample_ms, None);
}

/// AC-20: a fallback is marked, and a short dictation has no first cleaned token.
#[tokio::test(start_paused = true)]
async fn timing_marks_fallbacks_and_short_dictations() {
    let log = Log::new();
    let settings = settings();
    let timing = FakeTiming::default();
    let mut cleanup = FakeCleanup::new(&log, "never in time");
    cleanup.delay = ms(5000);
    let speech = FakeSpeech::new(&log, "this one is long enough to clean");
    let mut h = Harness::start_timed(
        &log,
        speech,
        cleanup,
        settings.clone(),
        timing.clone(),
        true,
    );
    h.send(Event::KeyDown).await;
    tokio::time::sleep(ms(600)).await;
    h.send(Event::KeyUp).await;
    h.until(&Status::Done {
        raw: true,
        via: None,
    })
    .await;
    let line = timing.lines.lock().unwrap()[0].clone();
    assert!(line.fallback);
    assert_eq!(line.first_ms, None);
    assert_eq!(line.total_ms, 1500);

    let log = Log::new();
    let timing = FakeTiming::default();
    let mut h = Harness::start_timed(
        &log,
        FakeSpeech::new(&log, "sounds good"),
        FakeCleanup::new(&log, "x"),
        settings,
        timing.clone(),
        true,
    );
    h.send(Event::KeyDown).await;
    tokio::time::sleep(ms(600)).await;
    h.send(Event::KeyUp).await;
    h.until(&Status::Done {
        raw: false,
        via: None,
    })
    .await;
    let line = timing.lines.lock().unwrap()[0].clone();
    assert_eq!(
        (line.first_ms, line.words, line.first_audio_ms),
        (None, 2, None)
    );
    // #1224 AC-2: no audio, no first sample.
    assert_eq!(line.first_sample_ms, None);
}

/// AC-20: with timing off nothing is recorded, and a cancelled dictation records nothing either.
#[tokio::test(start_paused = true)]
async fn timing_off_records_nothing() {
    let log = Log::new();
    let timing = FakeTiming::default();
    let speech = FakeSpeech::new(&log, "send the report today please team");
    let cleanup = FakeCleanup::new(&log, "Send the report today, please, team.");
    let mut h = Harness::start_timed(&log, speech, cleanup, settings(), timing.clone(), false);
    h.send(Event::KeyDown).await;
    tokio::time::sleep(ms(600)).await;
    h.send(Event::KeyUp).await;
    h.until(&Status::Done {
        raw: false,
        via: None,
    })
    .await;
    assert!(timing.lines.lock().unwrap().is_empty());

    let on = settings();
    let log = Log::new();
    let mut h = Harness::start_timed(
        &log,
        FakeSpeech::new(&log, "x"),
        FakeCleanup::new(&log, "x"),
        on,
        timing.clone(),
        true,
    );
    h.send(Event::KeyDown).await;
    h.send(Event::Esc).await;
    h.until(&Status::Idle).await;
    assert!(timing.lines.lock().unwrap().is_empty());
}

// Home window and History (#98), slice 2: retry any dictation by id, from Home.

/// A harness whose speech can be made to fail, the switch, and the frontmost app; one
/// dictation already done and pasted into TextEdit as dictation 1.
async fn with_done_dictation(log: &Log, history: &FakeHistory) -> (Harness, FailSwitch, Front) {
    with_done_dictation_slow(log, history, ms(0)).await
}

/// As [`with_done_dictation`], with speech that takes `finish_delay` to finalize.
async fn with_done_dictation_slow(
    log: &Log,
    history: &FakeHistory,
    finish_delay: std::time::Duration,
) -> (Harness, FailSwitch, Front) {
    let mut speech = FakeSpeech::new(log, "retry this dictation from home please");
    speech.finish_delay = finish_delay;
    let finish_error = speech.finish_error.clone();
    let cleanup = FakeCleanup::new(log, "Retry this dictation from Home, please.");
    let focus = FakeFocus::textedit();
    let front = focus.app.clone();
    let mut h = Harness::start_full(log, speech, cleanup, settings(), focus, history.clone());
    h.send(Event::KeyDown).await;
    h.frames(0, 10).await;
    tokio::time::sleep(ms(600)).await;
    h.send(Event::KeyUp).await;
    h.until(&Status::Done {
        raw: false,
        via: None,
    })
    .await;
    h.until(&Status::Idle).await;
    (h, finish_error, front)
}

type FailSwitch = std::sync::Arc<std::sync::Mutex<Option<hyperme_core::traits::Error>>>;
type Front = std::sync::Arc<std::sync::Mutex<String>>;

/// #98 AC-10 (core half, R-16): Retry of a done dictation by id sends its saved audio again,
/// cleans it for the app it was dictated into, copies the new text instead of pasting (Home
/// has focus), and replaces the item's text instead of finishing it again.
#[tokio::test(start_paused = true)]
async fn retry_by_id_copies_and_replaces_the_text() {
    let log = Log::new();
    let history = FakeHistory::new(&log);
    let (mut h, _, front) = with_done_dictation(&log, &history).await;
    *front.lock().unwrap() = "HyperMe".to_owned();
    let before = log.entries().len();

    h.send(Event::Retry(Some(1))).await;
    h.until(&Status::Copied { raw: false }).await;
    h.until(&Status::Idle).await;
    let after: Vec<String> = log.entries()[before..].to_vec();
    assert!(
        after.contains(&format!("audio {} from 0", 10 * 480)),
        "{after:?}"
    );
    assert!(
        after.contains(&"clean: retry this dictation from home please [TextEdit]".to_owned()),
        "{after:?}"
    );
    assert!(after.contains(&"copy: Retry this dictation from Home, please.".to_owned()));
    assert!(
        after.contains(
            &"history replace 1: Retry this dictation from Home, please. (en)".to_owned()
        )
    );
    assert!(
        !after
            .iter()
            .any(|e| e.starts_with("paste: ") || e.starts_with("history done"))
    );
}

/// #98 AC-10 (core half): a failing retry by id keeps the old text, says why, and does not
/// offer the pill's Retry when nothing else failed.
#[tokio::test(start_paused = true)]
async fn failed_retry_by_id_keeps_the_old_text() {
    let log = Log::new();
    let history = FakeHistory::new(&log);
    let (mut h, fail, _) = with_done_dictation(&log, &history).await;
    *fail.lock().unwrap() = Some(err(ErrorKind::Network, "connection reset"));
    let before = log.entries().len();

    h.send(Event::Retry(Some(1))).await;
    let seen = h.until(&Status::Idle).await;
    assert!(
        seen.iter().any(|s| matches!(s, Status::Failed { message, retry: false } if message.contains("connection reset"))),
        "{seen:?}"
    );
    let after: Vec<String> = log.entries()[before..].to_vec();
    assert!(
        !after
            .iter()
            .any(|e| e.starts_with("history ") || e.starts_with("copy: ")),
        "{after:?}"
    );
    assert_eq!(history.samples(1), 10 * 480, "the audio stays");
}

/// #98 AC-10 (core half): a dictation with no audio left cannot be retried.
#[tokio::test(start_paused = true)]
async fn retry_by_id_without_audio_fails() {
    let log = Log::new();
    let history = FakeHistory::new(&log);
    let (mut h, _, _) = with_done_dictation(&log, &history).await;
    history.audio.lock().unwrap().remove(&1);
    h.send(Event::Retry(Some(1))).await;
    let seen = h.until(&Status::Idle).await;
    assert!(
        seen.iter().any(|s| matches!(s, Status::Failed { message, retry: false } if message.starts_with("Retry:"))),
        "{seen:?}"
    );
    let opens = log
        .entries()
        .iter()
        .filter(|e| *e == "speech open start")
        .count();
    assert_eq!(opens, 1, "no speech session for a retry without audio");
}

/// #98 AC-10 (core half): a retry by id leaves the last failed dictation in place for the
/// pill's Retry, and a retry by id of that same dictation clears it.
#[tokio::test(start_paused = true)]
async fn retry_by_id_leaves_the_last_failed_dictation() {
    let log = Log::new();
    let history = FakeHistory::new(&log);
    let speech = FakeSpeech::new(&log, "the words were kept on disk for later");
    let fail = speech.finish_error.clone();
    let cleanup = FakeCleanup::new(&log, "The words were kept on disk for later.");
    let mut h = Harness::start_full(
        &log,
        speech,
        cleanup,
        settings(),
        FakeFocus::textedit(),
        history.clone(),
    );

    // Dictation 1 is done; dictation 2 fails and waits for the pill's Retry.
    for failing in [false, true] {
        *fail.lock().unwrap() = failing.then(|| err(ErrorKind::Network, "connection reset"));
        h.send(Event::KeyDown).await;
        h.frames(0, 5).await;
        tokio::time::sleep(ms(600)).await;
        h.send(Event::KeyUp).await;
        h.until(&Status::Idle).await;
    }
    assert!(log.has("history failed 2"));

    // Retrying dictation 1 fails too: the pill still offers Retry for dictation 2.
    h.send(Event::Retry(Some(1))).await;
    let seen = h.until(&Status::Idle).await;
    assert!(
        seen.iter()
            .any(|s| matches!(s, Status::Failed { retry: true, .. })),
        "{seen:?}"
    );

    // The provider works again: the pill's Retry still retries dictation 2 and pastes it.
    *fail.lock().unwrap() = None;
    h.send(Event::Retry(None)).await;
    h.until(&Status::Done {
        raw: false,
        via: None,
    })
    .await;
    h.until(&Status::Idle).await;
    assert!(log.has("history done 2: The words were kept on disk for later. (en)"));

    // Dictation 3 fails; Home retries it by id, which clears the pill's Retry.
    *fail.lock().unwrap() = Some(err(ErrorKind::Network, "connection reset"));
    h.send(Event::KeyDown).await;
    tokio::time::sleep(ms(600)).await;
    h.send(Event::KeyUp).await;
    h.until(&Status::Idle).await;
    *fail.lock().unwrap() = None;
    h.send(Event::Retry(Some(3))).await;
    h.until(&Status::Copied { raw: false }).await;
    assert!(log.has("history replace 3: The words were kept on disk for later. (en)"));
    let before = log.entries().len();
    h.send(Event::Retry(None)).await;
    h.until(&Status::Idle).await;
    h.settle().await;
    assert!(
        !log.entries()[before..]
            .iter()
            .any(|e| e.starts_with("speech open")),
        "nothing left for the pill's Retry"
    );
}

/// #98 AC-10 (core half), Phase 1 R-31: a retry by id while a dictation is in progress is
/// ignored, as the pill's Retry is.
#[tokio::test(start_paused = true)]
async fn retry_by_id_during_a_dictation_is_ignored() {
    let log = Log::new();
    let history = FakeHistory::new(&log);
    let (mut h, _, _) = with_done_dictation_slow(&log, &history, ms(300)).await;
    let before = log.entries().len();
    h.send(Event::KeyDown).await;
    h.until(&Status::Recording).await;
    h.send(Event::Retry(Some(1))).await;
    tokio::time::sleep(ms(600)).await;
    h.send(Event::KeyUp).await;
    h.until(&Status::Transcribing).await;
    h.send(Event::Retry(Some(1))).await;
    h.until(&Status::Done {
        raw: false,
        via: None,
    })
    .await;
    h.until(&Status::Idle).await;
    h.settle().await;
    let after: Vec<String> = log.entries()[before..].to_vec();
    assert_eq!(
        after.iter().filter(|e| *e == "speech open start").count(),
        1,
        "{after:?}"
    );
    assert!(
        !after
            .iter()
            .any(|e| e.starts_with("copy: ") || e.starts_with("history replace"))
    );
}

/// Settings with a small dictionary (spec 93).
fn with_dictionary() -> hyperme_core::dictation::Settings {
    hyperme_core::dictation::Settings {
        dictionary: hyperme_core::dictionary::Dictionary::parse("Zentrix: zen trix, sun trix"),
        ..settings()
    }
}

/// Spec 93, AC-2: the cleanup gets the transcript with the dictionary applied.
#[tokio::test(start_paused = true)]
async fn the_cleanup_gets_the_dictionary_words() {
    let log = Log::new();
    let speech = FakeSpeech::new(&log, "send the sun trix report today");
    let cleanup = FakeCleanup::new(&log, "Send the Zentrix report today.");
    let mut h = Harness::start(&log, speech, cleanup, with_dictionary());

    h.send(Event::KeyDown).await;
    tokio::time::sleep(ms(1000)).await;
    h.send(Event::KeyUp).await;
    h.until(&Status::Done {
        raw: false,
        via: None,
    })
    .await;
    assert!(
        log.has("clean: send the Zentrix report today [TextEdit]"),
        "{:?}",
        log.entries()
    );
}

/// Spec 93, AC-2: a short dictation, which skips the cleanup, still gets the dictionary.
#[tokio::test(start_paused = true)]
async fn a_short_dictation_gets_the_dictionary_words() {
    let log = Log::new();
    let speech = FakeSpeech::new(&log, "zen trix");
    let cleanup = FakeCleanup::new(&log, "never used");
    let mut h = Harness::start(&log, speech, cleanup, with_dictionary());

    h.send(Event::KeyDown).await;
    tokio::time::sleep(ms(600)).await;
    h.send(Event::KeyUp).await;
    h.until(&Status::Done {
        raw: false,
        via: None,
    })
    .await;
    assert_eq!(log.pasted(), ["Zentrix."]);
}

/// Spec 93, AC-2: the raw fallback after a cleanup failure still gets the dictionary.
#[tokio::test(start_paused = true)]
async fn the_raw_fallback_gets_the_dictionary_words() {
    let log = Log::new();
    let speech = FakeSpeech::new(&log, "the sun trix host is down");
    let mut cleanup = FakeCleanup::new(&log, "");
    cleanup.reply = Err(err(ErrorKind::Network, "connection refused"));
    let mut h = Harness::start(&log, speech, cleanup, with_dictionary());

    h.send(Event::KeyDown).await;
    tokio::time::sleep(ms(1000)).await;
    h.send(Event::KeyUp).await;
    h.until(&Status::Done {
        raw: true,
        via: None,
    })
    .await;
    assert_eq!(log.pasted(), ["the Zentrix host is down"]);
}

/// Spec 93, AC-8 (R-10a): a dictionary saved while the app runs is used from the next
/// dictation, in the substitution and in the cleanup prompt, with no restart.
#[tokio::test(start_paused = true)]
async fn a_saved_dictionary_applies_from_the_next_dictation() {
    let log = Log::new();
    let speech = FakeSpeech::new(&log, "send the sun trix report today");
    let cleanup = FakeCleanup::new(&log, "Send the report today.");
    let mut h = Harness::start(&log, speech, cleanup, settings());

    h.send(Event::KeyDown).await;
    tokio::time::sleep(ms(1000)).await;
    h.send(Event::KeyUp).await;
    h.until(&Status::Done {
        raw: false,
        via: None,
    })
    .await;
    assert!(log.has("clean: send the sun trix report today [TextEdit]"));

    h.dictionary
        .send(hyperme_core::dictionary::Dictionary::parse(
            "Zentrix: sun trix",
        ));
    h.send(Event::KeyDown).await;
    tokio::time::sleep(ms(1000)).await;
    h.send(Event::KeyUp).await;
    h.until(&Status::Done {
        raw: false,
        via: None,
    })
    .await;
    assert!(
        log.has("clean: send the Zentrix report today [TextEdit]"),
        "{:?}",
        log.entries()
    );
    assert!(log.has("dictionary:\n\nThe speaker's dictionary: Zentrix."));
}

/// #1043 AC-7: a dictionary saved while the app runs reaches the speech provider's key terms
/// before the next dictation's session opens, as it reaches the cleanup prompt (spec 93, R-10a).
#[tokio::test(start_paused = true)]
async fn a_saved_dictionary_reaches_the_speech_terms_before_the_session_opens() {
    let log = Log::new();
    let speech = FakeSpeech::new(&log, "send the sun trix report today");
    let cleanup = FakeCleanup::new(&log, "Send the report today.");
    let mut h = Harness::start(&log, speech, cleanup, settings());
    h.dictionary
        .send(hyperme_core::dictionary::Dictionary::parse(
            "Zentrix: sun trix\nHyper",
        ));
    h.send(Event::KeyDown).await;
    tokio::time::sleep(ms(1000)).await;
    h.send(Event::KeyUp).await;
    h.until(&Status::Done {
        raw: false,
        via: None,
    })
    .await;
    let entries = log.entries();
    let terms = entries.iter().position(|e| e == "terms: Hyper, Zentrix");
    let open = entries.iter().position(|e| e == "speech open start");
    assert!(
        terms.is_some() && terms < open,
        "the terms go before the session opens: {entries:?}"
    );
}

/// R-5: the hold counts from the key's own press when the engine took it late, so a real dictation
/// is never cut to a tap. A stamp on another clock is not believed: a tap stays a tap.
#[tokio::test(start_paused = true)]
async fn a_press_taken_late_still_counts_from_the_key() {
    for (stamped_ago, words_kept) in [(200, true), (6_000, false)] {
        let log = Log::new();
        let speech = FakeSpeech::new(&log, "said on a busy Mac");
        let cleanup = FakeCleanup::new(&log, "Said on a busy Mac.");
        let mut h = Harness::start(&log, speech, cleanup, settings());
        let now = || tokio::time::Instant::now().into_std();
        let stamp = now().checked_sub(ms(stamped_ago)).unwrap();
        h.send(Event::KeyDown).await;
        h.send(Event::PressedAt(stamp)).await;
        h.until(&Status::Recording).await;
        h.frames(0, 5).await;
        tokio::time::sleep(ms(100)).await;
        h.send(Event::KeyUpAt(now())).await;
        let seen = h.until(&Status::Idle).await;
        assert_eq!(!seen.contains(&Status::Cancelled), words_kept, "{seen:?}");
        assert_eq!(log.pasted().len(), usize::from(words_kept));
    }
}

/// R-5, #167 AC-2: the double-tap window counts from the release too. After a tap read a second late,
/// the next press is a dictation of its own, and never locks the microphone open.
#[tokio::test(start_paused = true)]
async fn a_tap_read_late_does_not_lock_on_the_next_press() {
    let log = Log::new();
    let speech = FakeSpeech::new(&log, "never heard");
    let mut h = Harness::start(&log, speech, FakeCleanup::new(&log, "x"), settings());
    let up = tokio::time::Instant::now().into_std() + ms(100);
    h.send(Event::KeyDown).await;
    h.until(&Status::Recording).await;
    tokio::time::sleep(ms(1000)).await;
    h.send(Event::KeyUpAt(up)).await;
    tokio::time::sleep(ms(200)).await;
    h.send(Event::KeyDown).await;
    let seen = h.until(&Status::Recording).await;
    assert_eq!(seen, [Status::Cancelled, Status::Idle, Status::Recording]);
}

/// R-5, #167 AC-1: a second press made inside the window is hands-free also when it is read after
/// the window has ended the tap, by the clock or by the sound taken since. One made after the window
/// is a dictation of its own.
#[tokio::test(start_paused = true)]
async fn a_second_press_read_late_still_locks() {
    for (gap, blocks, locks) in [(300, 0, true), (300, 35, true), (500, 0, false)] {
        let log = Log::new();
        let speech = FakeSpeech::new(&log, "hands free on a busy Mac");
        let cleanup = FakeCleanup::new(&log, "Hands-free on a busy Mac.");
        let mut h = Harness::start(&log, speech, cleanup, settings());
        h.send(Event::KeyDown).await;
        h.until(&Status::Recording).await;
        tokio::time::sleep(ms(100)).await;
        let up = tokio::time::Instant::now().into_std();
        h.send(Event::KeyUpAt(up)).await;
        h.frames(0, blocks).await;
        h.until(&Status::Idle).await;
        let ended = tokio::time::Instant::now().into_std() - up;
        assert_eq!(ended < ms(400), blocks > 0, "ended by the sound: {ended:?}");
        tokio::time::sleep(ms(500)).await;
        h.send(Event::KeyDown).await;
        h.send(Event::PressedAt(up + ms(gap))).await;
        h.until(&Status::Recording).await;
        h.frames(0, 5).await;
        tokio::time::sleep(ms(1000)).await;
        h.send(Event::KeyUpAt(tokio::time::Instant::now().into_std()))
            .await;
        tokio::time::sleep(ms(1000)).await;
        assert_eq!(
            !log.has("finalize"),
            locks,
            "gap {gap}: {:?}",
            log.entries()
        );
        if locks {
            h.send(Event::KeyDown).await;
        }
        let seen = h.until(&Status::Idle).await;
        assert_eq!(seen.contains(&Status::Locked), locks, "gap {gap}: {seen:?}");
        assert_eq!(log.pasted(), ["Hands-free on a busy Mac."]);
    }
}

/// R-5, #167 AC-2: the release and the press after it wait together, with no sound between, for an
/// engine that was held past the window. The press's own time still says whether it locks: one made
/// after the window ends on its release, and never leaves the microphone open.
#[tokio::test(start_paused = true)]
async fn a_press_after_the_window_never_locks_though_both_wait() {
    for (gap, locks) in [(300, true), (800, false)] {
        let log = Log::new();
        let speech = FakeSpeech::new(&log, "said on a busy Mac");
        let cleanup = FakeCleanup::new(&log, "Said on a busy Mac.");
        let mut h = Harness::start(&log, speech, cleanup, settings());
        h.send(Event::KeyDown).await;
        h.until(&Status::Recording).await;
        let up = tokio::time::Instant::now().into_std() + ms(100);
        tokio::time::sleep(ms(1000)).await;
        // One after the other, so the engine finds the three waiting.
        h.send(Event::KeyUpAt(up)).await;
        h.send(Event::KeyDown).await;
        h.send(Event::PressedAt(up + ms(gap))).await;
        tokio::time::sleep(ms(1000)).await;
        h.frames(0, 5).await;
        h.send(Event::KeyUpAt(tokio::time::Instant::now().into_std()))
            .await;
        tokio::time::sleep(ms(1000)).await;
        assert_eq!(
            !log.has("finalize"),
            locks,
            "gap {gap}: {:?}",
            log.entries()
        );
        if locks {
            h.send(Event::KeyDown).await;
        }
        let seen = h.until(&Status::Idle).await;
        assert!(!seen.contains(&Status::Cancelled), "gap {gap}: {seen:?}");
        // The pill goes back from hands-free too.
        let holds = seen
            .windows(2)
            .any(|w| w == [Status::Locked, Status::Recording]);
        assert_eq!(holds, !locks, "gap {gap}: {seen:?}");
        assert_eq!(log.pasted(), ["Said on a busy Mac."]);
        assert_eq!(count(&log, "mic start"), 1);
    }
}

// ---- Hands-free (#167): double-tap to lock, tap again to stop ----

/// Taps the hotkey, then presses it again `gap` after the release.
async fn double_tap(h: &mut Harness, gap: u64) {
    h.send(Event::KeyDown).await;
    h.until(&Status::Recording).await;
    tokio::time::sleep(ms(100)).await;
    h.send(Event::KeyUpAt(tokio::time::Instant::now().into_std()))
        .await;
    tokio::time::sleep(ms(gap)).await;
    h.send(Event::KeyDown).await;
}

/// #167 AC-1, AC-3: a tap and a second key-down within the window lock recording; the same
/// capture and session go on, the key-ups are ignored, and the next key-down stops and pastes.
#[tokio::test(start_paused = true)]
async fn double_tap_locks_and_a_tap_stops() {
    let log = Log::new();
    let speech = FakeSpeech::new(&log, "hands free works like this");
    let cleanup = FakeCleanup::new(&log, "Hands-free works like this.");
    let mut h = Harness::start(&log, speech, cleanup, settings());

    double_tap(&mut h, 300).await;
    h.until(&Status::Locked).await;
    h.send(Event::KeyUp).await;
    h.frames(0, 3).await;
    tokio::time::sleep(ms(5000)).await;
    assert!(
        !log.has("finalize"),
        "a key-up stopped it: {:?}",
        log.entries()
    );
    assert!(!log.has("sound Stop"), "the stop sound played between taps");
    h.send(Event::KeyDown).await;
    h.until(&Status::Transcribing).await;
    assert_eq!(log.at("finalize"), Some(5400));
    h.send(Event::KeyUp).await;
    h.until(&Status::Done {
        raw: false,
        via: None,
    })
    .await;
    h.until(&Status::Idle).await;
    h.settle().await;
    assert_eq!(log.pasted(), ["Hands-free works like this."]);
    assert_eq!(count(&log, "mic start"), 1);
    assert_eq!(count(&log, "speech open start"), 1);
    assert!(log.has("audio 480 from 2"), "{:?}", log.entries());
}

/// #167 AC-2: a tap with no second key-down is cancelled when the window ends; a key-down
/// after it starts a new dictation.
#[tokio::test(start_paused = true)]
async fn a_lone_tap_is_cancelled_after_the_window() {
    let log = Log::new();
    let speech = FakeSpeech::new(&log, "should never be pasted");
    let mut h = Harness::start(&log, speech, FakeCleanup::new(&log, "x"), settings());

    h.send(Event::KeyDown).await;
    h.until(&Status::Recording).await;
    tokio::time::sleep(ms(100)).await;
    h.send(Event::KeyUp).await;
    let seen = h.until(&Status::Idle).await;
    assert!(seen.contains(&Status::Cancelled), "{seen:?}");
    assert!(!seen.contains(&Status::Locked), "{seen:?}");
    assert_eq!(log.at("mic stop"), Some(500));
    assert!(log.has("session closed"));
    assert!(log.pasted().is_empty());

    // Too late for a double tap: an ordinary dictation.
    h.send(Event::KeyDown).await;
    tokio::time::sleep(ms(600)).await;
    h.send(Event::KeyUp).await;
    let seen = h.until(&Status::Idle).await;
    assert!(!seen.contains(&Status::Locked), "{seen:?}");
    assert_eq!(log.pasted().len(), 1);
}

/// #167 AC-4: the pill's stop button stops and pastes a locked dictation; Esc (and the pill's
/// ✕, which sends it) cancels one.
#[tokio::test(start_paused = true)]
async fn the_pill_stops_or_cancels_a_locked_dictation() {
    let log = Log::new();
    let speech = FakeSpeech::new(&log, "stopped from the pill");
    let cleanup = FakeCleanup::new(&log, "Stopped from the pill.");
    let mut h = Harness::start(&log, speech, cleanup, settings());
    double_tap(&mut h, 200).await;
    h.until(&Status::Locked).await;
    tokio::time::sleep(ms(1000)).await;
    h.send(Event::Stop).await;
    h.until(&Status::Done {
        raw: false,
        via: None,
    })
    .await;
    h.until(&Status::Idle).await;
    assert_eq!(log.pasted(), ["Stopped from the pill."]);

    let log = Log::new();
    let speech = FakeSpeech::new(&log, "never pasted");
    let mut h = Harness::start(&log, speech, FakeCleanup::new(&log, "x"), settings());
    double_tap(&mut h, 200).await;
    h.until(&Status::Locked).await;
    tokio::time::sleep(ms(1000)).await;
    h.send(Event::Esc).await;
    let seen = h.until(&Status::Idle).await;
    assert!(seen.contains(&Status::Cancelled), "{seen:?}");
    tokio::time::sleep(ms(1000)).await;
    h.settle().await;
    assert!(log.pasted().is_empty());
    assert!(log.has("session closed"));
}

/// #167 AC-5: the maximum length ends a locked dictation and processes it.
#[tokio::test(start_paused = true)]
async fn the_maximum_length_ends_a_locked_dictation() {
    let log = Log::new();
    let speech = FakeSpeech::new(&log, "a long hands free dictation");
    let cleanup = FakeCleanup::new(&log, "A long hands-free dictation.");
    let mut h = Harness::start(&log, speech, cleanup, settings());
    double_tap(&mut h, 200).await;
    h.until(&Status::Locked).await;
    h.until(&Status::Transcribing).await;
    assert_eq!(log.at("finalize"), Some(300_000));
    h.until(&Status::Idle).await;
    h.settle().await;
    assert_eq!(log.pasted(), ["A long hands-free dictation."]);
}

/// #167 AC-7: a hold behaves as before, and a stop from the pill outside hands-free is
/// ignored, while recording and while idle.
#[tokio::test(start_paused = true)]
async fn stop_outside_hands_free_is_ignored() {
    let log = Log::new();
    let speech = FakeSpeech::new(&log, "held the usual way");
    let cleanup = FakeCleanup::new(&log, "Held the usual way.");
    let mut h = Harness::start(&log, speech, cleanup, settings());

    h.send(Event::Stop).await;
    h.send(Event::KeyDown).await;
    h.until(&Status::Recording).await;
    tokio::time::sleep(ms(400)).await;
    h.send(Event::Stop).await;
    tokio::time::sleep(ms(400)).await;
    assert!(!log.has("finalize"), "Stop ended a held dictation");
    h.send(Event::KeyUp).await;
    let seen = h.until(&Status::Idle).await;
    assert!(!seen.contains(&Status::Locked), "{seen:?}");
    assert_eq!(log.at("finalize"), Some(800));
    h.settle().await;
    assert_eq!(log.pasted(), ["Held the usual way."]);
}

fn count(log: &Log, entry: &str) -> usize {
    log.entries().iter().filter(|e| *e == entry).count()
}

/// Spec 93, AC-5 (R-5): above the prompt cap the warm-up prefix carries no dictionary, and the
/// cleanup gets only the entries relevant to this dictation, set before the request.
#[tokio::test(start_paused = true)]
async fn above_the_cap_the_cleanup_gets_the_relevant_entries() {
    let log = Log::new();
    let speech = FakeSpeech::new(&log, "send the sun trix report to the corbit team");
    let cleanup = FakeCleanup::new(&log, "Send the Zentrix report to the Quorbit team.");
    let filler: String = (0..20).map(|i| format!("Kfz{i:03}\n")).collect();
    let settings = hyperme_core::dictation::Settings {
        prompt_cap: 10,
        ..settings()
    };
    let mut h = Harness::start(&log, speech, cleanup, settings);
    h.dictionary
        .send(hyperme_core::dictionary::Dictionary::parse(&format!(
            "Zentrix: sun trix\nQuorbit\nAna Ruiz\n{filler}"
        )));

    h.send(Event::KeyDown).await;
    tokio::time::sleep(ms(1000)).await;
    h.send(Event::KeyUp).await;
    h.until(&Status::Done {
        raw: false,
        via: None,
    })
    .await;
    let entries = log.entries();
    let at = |line: &str| entries.iter().position(|e| e.contains(line));
    let relevant = at("dictionary:\n\nThe speaker's dictionary: Quorbit, Zentrix.");
    assert!(at("dictionary:") < relevant, "{entries:?}");
    assert!(
        relevant < at("clean: send the Zentrix report"),
        "{entries:?}"
    );
    assert_eq!(entries[at("dictionary:").unwrap()], "dictionary:");
}

/// Spec 93, D6 (R-16): each pasted dictation is told to the app with the pasted text, the
/// transcript after the dictionary, the app and the entries used, for learning and use counts.
#[tokio::test(start_paused = true)]
async fn a_pasted_dictation_is_told_for_learning() {
    let log = Log::new();
    let speech = FakeSpeech::new(&log, "send the sun trix report today");
    let cleanup = FakeCleanup::new(&log, "Send the Zentrix report today.");
    let mut h = Harness::start(&log, speech, cleanup, with_dictionary());

    h.send(Event::KeyDown).await;
    tokio::time::sleep(ms(1000)).await;
    h.send(Event::KeyUp).await;
    h.until(&Status::Done {
        raw: false,
        via: None,
    })
    .await;
    let told = h.pasted.try_recv().expect("nothing told");
    assert_eq!(
        told,
        hyperme_core::dictation::Pasted {
            text: "Send the Zentrix report today.".to_owned(),
            transcript: "send the Zentrix report today".to_owned(),
            app: Some("TextEdit".to_owned()),
            used: vec!["Zentrix".to_owned()],
            replacements: 1,
            audio_samples: 0,
        }
    );
}

/// Spec 235, AC-2 (R-1, R-2): with the history failing every write, the dictation still pastes,
/// and the app is still told of it after the paste, with the numbers the daily totals need:
/// the audio's length and the dictionary's replacements.
#[tokio::test(start_paused = true)]
async fn a_broken_history_still_pastes_and_tells_the_usage_numbers() {
    let log = Log::new();
    let speech = FakeSpeech::new(&log, "send the sun trix report today");
    let cleanup = FakeCleanup::new(&log, "Send the Zentrix report today.");
    let mut h = Harness::start_full(
        &log,
        speech,
        cleanup,
        with_dictionary(),
        FakeFocus::textedit(),
        FakeHistory::broken(&log),
    );

    h.send(Event::KeyDown).await;
    h.frames(0, 50).await;
    tokio::time::sleep(ms(1000)).await;
    h.send(Event::KeyUp).await;
    h.until(&Status::Done {
        raw: false,
        via: None,
    })
    .await;
    assert!(log.has("history begin failed"));
    assert_eq!(log.pasted(), ["Send the Zentrix report today."]);
    let told = h.pasted.try_recv().expect("nothing told");
    assert_eq!(told.audio_samples, 50 * 480);
    assert_eq!(told.replacements, 1);
}

/// Spec 267, AC-1 (R-1): the history gets the speech provider's transcript as it came, before
/// the dictionary, next to the pasted text, so a benchmark sees what the speech model heard.
#[tokio::test(start_paused = true)]
async fn history_gets_the_transcript_before_the_dictionary() {
    let log = Log::new();
    let speech = FakeSpeech::new(&log, "send the sun trix report today");
    let cleanup = FakeCleanup::new(&log, "Send the Zentrix report today.");
    let history = FakeHistory::new(&log);
    let mut h = Harness::start_full(
        &log,
        speech,
        cleanup,
        with_dictionary(),
        FakeFocus::textedit(),
        history.clone(),
    );

    h.send(Event::KeyDown).await;
    tokio::time::sleep(ms(1000)).await;
    h.send(Event::KeyUp).await;
    h.until(&Status::Done {
        raw: false,
        via: None,
    })
    .await;
    assert!(log.has("history done 1: Send the Zentrix report today. (en)"));
    assert_eq!(
        history
            .transcripts
            .lock()
            .unwrap()
            .get(&1)
            .map(String::as_str),
        Some("send the sun trix report today")
    );
}

/// The countdown's statuses in `seen`, in order.
fn countdown(seen: &[Status]) -> Vec<(u64, bool)> {
    seen.iter()
        .filter_map(|s| match s {
            Status::Ending { left_s, hands_free } => Some((*left_s, *hands_free)),
            _ => None,
        })
        .collect()
}

/// #1233 AC-2, AC-4: held or hands-free, the last ten seconds are counted from 10 to 1, each on
/// its own second, with one sound as they start.
#[tokio::test(start_paused = true)]
async fn the_last_ten_seconds_are_counted_with_one_sound() {
    for hands_free in [false, true] {
        let log = Log::new();
        let start = tokio::time::Instant::now();
        let speech = FakeSpeech::new(&log, "a very long dictation that goes on");
        let cleanup = FakeCleanup::new(&log, "A very long dictation that goes on.");
        let mut h = Harness::start(&log, speech, cleanup, settings());
        if hands_free {
            double_tap(&mut h, 200).await;
        } else {
            h.send(Event::KeyDown).await;
        }
        let mut seen = Vec::new();
        for left_s in (1..=10).rev() {
            seen.extend(h.until(&Status::Ending { left_s, hands_free }).await);
            assert_eq!(start.elapsed(), ms(300_000 - left_s * 1000));
        }
        seen.extend(h.until(&Status::Transcribing).await);
        let expected: Vec<_> = (1..=10).rev().map(|left| (left, hands_free)).collect();
        assert_eq!(countdown(&seen), expected);
        assert_eq!(log.at("sound Ending"), Some(290_000));
        let sounds = log
            .entries()
            .iter()
            .filter(|e| *e == "sound Ending")
            .count();
        assert_eq!(sounds, 1);
        // AC-6: a muted output is given back for the 220 ms tone, not for what may follow it.
        assert_eq!(log.at("output back 500 ms"), Some(290_000));
        assert_eq!(log.at("finalize"), Some(300_000));
    }
}

/// #1233 AC-2: a release in the last ten seconds ends the countdown and is processed then.
#[tokio::test(start_paused = true)]
async fn a_release_ends_the_countdown() {
    let log = Log::new();
    let speech = FakeSpeech::new(&log, "almost at the limit but not quite");
    let cleanup = FakeCleanup::new(&log, "Almost at the limit, but not quite.");
    let mut h = Harness::start(&log, speech, cleanup, settings());
    h.send(Event::KeyDown).await;
    tokio::time::sleep(ms(292_500)).await;
    h.send(Event::KeyUp).await;
    let seen = h.until(&Status::Idle).await;
    assert_eq!(countdown(&seen), [(10, false), (9, false), (8, false)]);
    assert_eq!(log.at("finalize"), Some(292_500));
}

/// #1233 AC-2: the pill's stop button in the last ten seconds of a hands-free dictation ends the
/// countdown, and the dictation is processed then.
#[tokio::test(start_paused = true)]
async fn the_stop_button_ends_the_countdown() {
    let log = Log::new();
    let speech = FakeSpeech::new(&log, "stopped just before the limit came");
    let cleanup = FakeCleanup::new(&log, "Stopped just before the limit came.");
    let mut h = Harness::start(&log, speech, cleanup, settings());
    double_tap(&mut h, 200).await;
    h.until(&Status::Ending {
        left_s: 9,
        hands_free: true,
    })
    .await;
    tokio::time::sleep(ms(500)).await;
    h.send(Event::Stop).await;
    let seen = h.until(&Status::Idle).await;
    assert_eq!(countdown(&seen), []);
    assert_eq!(log.at("finalize"), Some(291_500));
    assert_eq!(log.pasted(), ["Stopped just before the limit came."]);
}

/// #1233 AC-2: Esc in the last ten seconds ends the countdown, and nothing is pasted.
#[tokio::test(start_paused = true)]
async fn esc_ends_the_countdown() {
    let log = Log::new();
    let speech = FakeSpeech::new(&log, "never mind these words at all");
    let cleanup = FakeCleanup::new(&log, "Never mind these words at all.");
    let mut h = Harness::start(&log, speech, cleanup, settings());
    h.send(Event::KeyDown).await;
    tokio::time::sleep(ms(291_500)).await;
    h.send(Event::Esc).await;
    let seen = h.until(&Status::Idle).await;
    assert_eq!(countdown(&seen), [(10, false), (9, false)]);
    tokio::time::sleep(ms(20_000)).await;
    h.settle().await;
    assert!(log.pasted().is_empty());
    assert!(!log.has("finalize"));
}

/// #1233 AC-2, AC-4: a limit under 30 s has no countdown, and with the sounds off, or while the
/// output stays muted because something plays (AC-6), the countdown is silent.
#[tokio::test(start_paused = true)]
async fn when_the_countdown_is_silent_or_absent() {
    for (limit, sounds, output_busy, counts) in [
        (29, true, false, 0),
        (30, false, false, 10),
        (30, true, true, 10),
    ] {
        let log = Log::new();
        let speech = FakeSpeech::new(&log, "a dictation that reaches its limit");
        let cleanup = FakeCleanup::new(&log, "A dictation that reaches its limit.");
        let mut settings = settings();
        settings.max_length = ms(limit * 1000);
        settings.sounds = sounds;
        log.output_busy
            .store(output_busy, std::sync::atomic::Ordering::SeqCst);
        let mut h = Harness::start(&log, speech, cleanup, settings);
        h.send(Event::KeyDown).await;
        let seen = h.until(&Status::Transcribing).await;
        assert_eq!(countdown(&seen).len(), counts, "limit {limit}");
        assert!(!log.has("sound Ending"), "{:?}", log.entries());
    }
}

/// #1233 AC-5: the warning's tone, as the microphone hears it, reaches neither the speech
/// provider nor History, even when a slow connection leaves the engine seconds behind the
/// microphone; the same tone well before and after the warning is the user's own sound and stays.
#[tokio::test(start_paused = true)]
async fn the_warning_tone_is_taken_out_of_the_audio() {
    use hyperme_core::audio::WARNING_HZ;
    // A cosine whose every frame opens at a peak: 480 samples are a whole number of periods.
    let tone: Vec<i16> = (0..480)
        .map(|n| {
            let t = f64::from(n) / 24_000.0;
            (8000.0 * (std::f64::consts::TAU * f64::from(WARNING_HZ) * t).cos()) as i16
        })
        .collect();
    let second = vec![0i16; 24_000];
    // The seconds of audio still queued when the warning sounds.
    for behind in [0, 5] {
        let log = Log::new();
        let speech = FakeSpeech::new(&log, "words around the warning sound here");
        let cleanup = FakeCleanup::new(&log, "Words around the warning sound here.");
        let history = FakeHistory::new(&log);
        let mut h = Harness::start_full(
            &log,
            speech,
            cleanup,
            settings(),
            FakeFocus::textedit(),
            history.clone(),
        );
        // The loudest sample History kept of the last frame.
        let kept = || {
            let audio = history.audio.lock().unwrap();
            let frame = audio[&1].last_chunk::<480>().unwrap();
            frame.iter().map(|s| i32::from(*s).abs()).max().unwrap()
        };
        let hear = async |h: &mut Harness| {
            for _ in 0..5 {
                h.send(Event::Audio(tone.clone())).await;
            }
            h.settle().await;
            let heard: Vec<i32> = log
                .entries()
                .iter()
                .filter_map(|e| e.strip_prefix("audio 480 from ")?.parse().ok())
                .collect();
            heard[heard.len() - 1].abs()
        };
        h.send(Event::KeyDown).await;
        for _ in 0..(289 - behind) {
            tokio::time::sleep(ms(1000)).await;
            h.send(Event::Audio(second.clone())).await;
        }
        assert_eq!(hear(&mut h).await, 8000);
        assert_eq!(kept(), 8000);
        tokio::time::sleep(ms(1000 * (1 + behind) + 100)).await;
        assert!(log.has("sound Ending"));
        for _ in 0..=behind {
            h.send(Event::Audio(second.clone())).await;
        }
        let heard = hear(&mut h).await;
        assert!(heard < 80, "{behind} s behind: {heard}");
        assert!(kept() < 80, "{behind} s behind, in History: {}", kept());
        for _ in 0..2 {
            h.send(Event::Audio(second.clone())).await;
        }
        assert_eq!(hear(&mut h).await, 8000);
        assert_eq!(kept(), 8000);
    }
}

// #1486: Esc once recording has ended can be undone.

/// A dictation into TextEdit, number 1, cancelled while its words were on the way; what makes
/// speech fail, and the frontmost app.
async fn with_cancelled(log: &Log, history: &FakeHistory) -> (Harness, FailSwitch, Front) {
    let mut speech = FakeSpeech::new(log, "give these words back to me please");
    speech.finish_delay = ms(300);
    let fail = speech.finish_error.clone();
    let cleanup = FakeCleanup::new(log, "Give these words back to me, please.");
    let focus = FakeFocus::textedit();
    let front = focus.app.clone();
    let mut h = Harness::start_full(log, speech, cleanup, settings(), focus, history.clone());
    cancel_one(&mut h).await;
    h.until(&Status::CancelledKept { id: 1 }).await;
    h.until(&Status::Idle).await;
    (h, fail, front)
}

/// Dictates, and presses Esc while the words are on their way.
async fn cancel_one(h: &mut Harness) {
    h.send(Event::KeyDown).await;
    h.frames(0, 10).await;
    tokio::time::sleep(ms(600)).await;
    h.send(Event::KeyUp).await;
    h.until(&Status::Transcribing).await;
    h.send(Event::Esc).await;
}

const GIVEN_BACK: &str = "Give these words back to me, please.";

fn opens(log: &Log) -> usize {
    count(log, "speech open start")
}

/// #1486 AC-1, AC-2: Undo sends the kept sound again and pastes the words; a second click finds
/// nothing.
#[tokio::test(start_paused = true)]
async fn undo_gives_a_cancelled_dictation_back_once() {
    let log = Log::new();
    let history = FakeHistory::new(&log);
    let (mut h, _, _) = with_cancelled(&log, &history).await;
    assert!(log.pasted().is_empty());
    assert_eq!(history.samples(1), 10 * 480);

    h.send(Event::Undo(1)).await;
    h.send(Event::Undo(1)).await;
    h.until(&Status::Done {
        raw: false,
        via: None,
    })
    .await;
    h.until(&Status::Idle).await;
    h.send(Event::Undo(1)).await;
    tokio::time::sleep(ms(5000)).await;
    h.settle().await;
    assert_eq!(log.pasted(), [GIVEN_BACK]);
    assert!(log.has(&format!("history done 1: {GIVEN_BACK} (en)")));
    assert!(!log.has("history undo over 1"), "{:?}", log.entries());
}

/// #1486 AC-1: a click on the last moment of the notice, which is up for 3 s, still gives the words
/// back, also when it takes a little longer to arrive.
#[tokio::test(start_paused = true)]
async fn undo_is_taken_until_its_notice_goes() {
    let log = Log::new();
    let (mut h, _, _) = with_cancelled(&log, &FakeHistory::new(&log)).await;
    tokio::time::sleep(ms(3200)).await;
    h.send(Event::Undo(1)).await;
    h.until(&Status::Done {
        raw: false,
        via: None,
    })
    .await;
    assert_eq!(log.pasted(), [GIVEN_BACK]);
}

/// #1486 AC-2: with another app in front the words are only copied.
#[tokio::test(start_paused = true)]
async fn undo_in_another_app_only_copies() {
    let log = Log::new();
    let (mut h, _, front) = with_cancelled(&log, &FakeHistory::new(&log)).await;
    *front.lock().unwrap() = "Safari".to_owned();
    h.send(Event::Undo(1)).await;
    h.until(&Status::Copied { raw: false }).await;
    assert!(log.pasted().is_empty());
    assert!(log.has(&format!("copy: {GIVEN_BACK}")));
}

/// #1486 AC-2 (review, R-17): with a password field focused by now, in the same app, the words are
/// only copied, by Undo and by the menu's Retry alike.
#[tokio::test(start_paused = true)]
async fn undo_and_retry_never_paste_into_a_password_field() {
    for undo in [true, false] {
        let log = Log::new();
        let mut speech = FakeSpeech::new(&log, "give these words back to me please");
        speech.finish_delay = ms(300);
        let fail = speech.finish_error.clone();
        let focus = FakeFocus::textedit();
        let secure = focus.secure_now.clone();
        let mut h = Harness::start_full(
            &log,
            speech,
            FakeCleanup::new(&log, GIVEN_BACK),
            settings(),
            focus,
            FakeHistory::new(&log),
        );
        let event = if undo {
            cancel_one(&mut h).await;
            Event::Undo(1)
        } else {
            *fail.lock().unwrap() = Some(err(ErrorKind::Network, "connection reset"));
            h.send(Event::KeyDown).await;
            tokio::time::sleep(ms(600)).await;
            h.send(Event::KeyUp).await;
            Event::Retry(None)
        };
        h.until(&Status::Idle).await;
        *fail.lock().unwrap() = None;
        secure.store(true, std::sync::atomic::Ordering::SeqCst);
        h.send(event).await;
        h.until(&Status::Copied { raw: false }).await;
        assert!(log.pasted().is_empty(), "undo {undo}");
        assert!(log.has(&format!("copy: {GIVEN_BACK}")), "undo {undo}");
    }
}

/// #1486 AC-3: with no click on Undo nothing is pasted, also not by the menu's Retry, and a click
/// that comes after the notice has gone does nothing.
#[tokio::test(start_paused = true)]
async fn a_cancelled_dictation_not_undone_is_never_pasted() {
    for wait in [ms(0), ms(3600)] {
        let log = Log::new();
        let (mut h, _, _) = with_cancelled(&log, &FakeHistory::new(&log)).await;
        tokio::time::sleep(wait).await;
        h.settle().await;
        assert_eq!(log.has("history undo over 1"), wait > ms(3000), "{wait:?}");
        // The menu's Retry has no failed dictation to give, and ends the offer.
        h.send(Event::Retry(None)).await;
        h.until(&Status::Idle).await;
        h.send(Event::Undo(1)).await;
        tokio::time::sleep(ms(2000)).await;
        h.settle().await;
        assert!(log.pasted().is_empty(), "{wait:?}: {:?}", log.pasted());
        assert_eq!(opens(&log), 1, "{wait:?}");
        assert!(log.has("history undo over 1"), "{wait:?}");
        assert!(!log.has("history discard 1"), "{wait:?}");
    }
}

/// #1486 AC-3: a dictation that failed earlier stays the one the menu's Retry gives back, and
/// the cancelled one is not pasted in its place.
#[tokio::test(start_paused = true)]
async fn retry_gives_the_failed_dictation_not_the_cancelled_one() {
    let log = Log::new();
    let mut speech = FakeSpeech::new(&log, "these words were kept when it failed");
    speech.finish_delay = ms(300);
    *speech.finish_error.lock().unwrap() = Some(err(ErrorKind::Network, "connection reset"));
    let fail = speech.finish_error.clone();
    let cleanup = FakeCleanup::new(&log, "These words were kept when it failed.");
    let mut h = Harness::start(&log, speech, cleanup, settings());
    h.send(Event::KeyDown).await;
    tokio::time::sleep(ms(600)).await;
    h.send(Event::KeyUp).await;
    h.until(&Status::Idle).await;
    assert!(log.has("history failed 1"));
    *fail.lock().unwrap() = None;
    cancel_one(&mut h).await;
    h.until(&Status::CancelledKept { id: 2 }).await;
    h.until(&Status::Idle).await;

    h.send(Event::Retry(None)).await;
    h.until(&Status::Done {
        raw: false,
        via: None,
    })
    .await;
    h.until(&Status::Idle).await;
    assert_eq!(log.pasted().len(), 1);
    assert!(log.has("history done 1: These words were kept when it failed. (en)"));
    h.send(Event::Retry(None)).await;
    h.until(&Status::Idle).await;
    assert_eq!(log.pasted().len(), 1, "dictation 2 was pasted");
}

/// #1486 AC-3 (review): a failed dictation deleted in History leaves its number to the next one.
/// When that one is cancelled, the menu's Retry doesn't take it for the failed one.
#[tokio::test(start_paused = true)]
async fn retry_never_takes_a_cancelled_dictation_for_a_deleted_one() {
    let log = Log::new();
    let history = FakeHistory::new(&log);
    let mut speech = FakeSpeech::new(&log, "never pasted by the menu's retry");
    speech.finish_delay = ms(300);
    *speech.finish_error.lock().unwrap() = Some(err(ErrorKind::Network, "connection reset"));
    let fail = speech.finish_error.clone();
    let mut h = Harness::start_full(
        &log,
        speech,
        FakeCleanup::new(&log, "x"),
        settings(),
        FakeFocus::textedit(),
        history.clone(),
    );
    h.send(Event::KeyDown).await;
    tokio::time::sleep(ms(600)).await;
    h.send(Event::KeyUp).await;
    h.until(&Status::Idle).await;
    assert!(log.has("history failed 1"));
    *fail.lock().unwrap() = None;
    history.delete_newest(1);

    cancel_one(&mut h).await;
    h.until(&Status::CancelledKept { id: 1 }).await;
    h.until(&Status::Idle).await;
    h.send(Event::Retry(None)).await;
    h.until(&Status::Idle).await;
    assert_eq!(opens(&log), 2);
    assert!(log.pasted().is_empty(), "{:?}", log.pasted());
    assert!(!log.entries().iter().any(|e| e.starts_with("copy: ")));
}

/// #1486 AC-1: Esc after the release while the speech session is still opening is kept too.
#[tokio::test(start_paused = true)]
async fn esc_while_speech_still_opens_can_be_undone() {
    let log = Log::new();
    let mut speech = FakeSpeech::new(&log, "give these words back to me please");
    speech.open_delay = ms(2000);
    let mut h = Harness::start(&log, speech, FakeCleanup::new(&log, GIVEN_BACK), settings());
    cancel_one(&mut h).await;
    h.until(&Status::CancelledKept { id: 1 }).await;
    h.send(Event::Undo(1)).await;
    h.until(&Status::Done {
        raw: false,
        via: None,
    })
    .await;
    assert_eq!(log.pasted(), [GIVEN_BACK]);
}

/// #1486 AC-3: Retry in History, pressed while Undo is offered, copies that dictation's words as
/// it always does; from then on it is kept as a failed one, and Undo is over.
#[tokio::test(start_paused = true)]
async fn retry_in_history_takes_a_cancelled_dictation_from_undo() {
    let log = Log::new();
    let (mut h, _, _) = with_cancelled(&log, &FakeHistory::new(&log)).await;
    h.send(Event::Retry(Some(1))).await;
    h.until(&Status::Copied { raw: false }).await;
    h.until(&Status::Idle).await;
    h.send(Event::Undo(1)).await;
    h.settle().await;
    assert!(!log.has("history undo over 1"), "{:?}", log.entries());
    assert!(log.has("history failed 1"), "{:?}", log.entries());
    assert!(log.pasted().is_empty());
    assert_eq!(opens(&log), 2);
}

/// #1486 AC-6: when the sound can't be kept there is no Undo and no row left behind.
#[tokio::test(start_paused = true)]
async fn no_undo_without_the_kept_sound() {
    let log = Log::new();
    let mut unkept = FakeHistory::new(&log);
    unkept.cancel_fails = true;
    for history in [unkept, FakeHistory::broken(&log)] {
        let mut speech = FakeSpeech::new(&log, "never pasted by anything at all");
        speech.finish_delay = ms(300);
        let mut h = Harness::start_full(
            &log,
            speech,
            FakeCleanup::new(&log, "x"),
            settings(),
            FakeFocus::textedit(),
            history,
        );
        cancel_one(&mut h).await;
        let seen = h.until(&Status::Idle).await;
        assert_eq!(seen, [Status::Cancelled, Status::Idle]);
        h.send(Event::Undo(1)).await;
        tokio::time::sleep(ms(1000)).await;
        h.settle().await;
        assert!(log.pasted().is_empty());
    }
    assert_eq!(count(&log, "history discard 1"), 1);
}

/// #1486 AC-7: a dictation started while Undo is offered ends the offer, and Undo of any other
/// dictation than the one offered does nothing.
#[tokio::test(start_paused = true)]
async fn a_new_dictation_ends_the_undo() {
    let log = Log::new();
    let (mut h, _, _) = with_cancelled(&log, &FakeHistory::new(&log)).await;
    cancel_one(&mut h).await;
    h.until(&Status::CancelledKept { id: 2 }).await;
    h.until(&Status::Idle).await;
    assert!(log.has("history undo over 1"));
    h.send(Event::Undo(1)).await;
    h.settle().await;
    assert_eq!(opens(&log), 2, "dictation 1 was sent again");
    h.send(Event::Undo(2)).await;
    h.until(&Status::Done {
        raw: false,
        via: None,
    })
    .await;
    h.until(&Status::Idle).await;
    assert_eq!(log.pasted(), [GIVEN_BACK]);
    assert!(log.has(&format!("history done 2: {GIVEN_BACK} (en)")));
}

/// #1486 AC-5: Esc during a Retry leaves the failed dictation to Retry, as before, with no Undo;
/// and Esc once the text is pasted does nothing.
#[tokio::test(start_paused = true)]
async fn esc_during_a_retry_or_after_the_paste_offers_no_undo() {
    let log = Log::new();
    let mut speech = FakeSpeech::new(&log, "give these words back to me please");
    speech.finish_delay = ms(300);
    *speech.finish_error.lock().unwrap() = Some(err(ErrorKind::Network, "connection reset"));
    let fail = speech.finish_error.clone();
    let cleanup = FakeCleanup::new(&log, GIVEN_BACK);
    let mut h = Harness::start(&log, speech, cleanup, settings());
    h.send(Event::KeyDown).await;
    tokio::time::sleep(ms(600)).await;
    h.send(Event::KeyUp).await;
    h.until(&Status::Idle).await;
    *fail.lock().unwrap() = None;

    h.send(Event::Retry(None)).await;
    h.until(&Status::Transcribing).await;
    h.send(Event::Esc).await;
    let seen = h.until(&Status::Idle).await;
    assert!(seen.contains(&Status::Cancelled), "{seen:?}");
    assert!(!log.has("history cancelled 1"));

    h.send(Event::Retry(None)).await;
    h.until(&Status::Done {
        raw: false,
        via: None,
    })
    .await;
    h.send(Event::Esc).await;
    h.settle().await;
    assert_eq!(log.pasted(), [GIVEN_BACK]);
    assert!(!log.has("history cancelled 1"));
}

/// #1486 AC-10: Esc during an Undo cancels it for good: the row stays cancelled, and neither
/// Undo nor the menu's Retry gives it back.
#[tokio::test(start_paused = true)]
async fn esc_during_an_undo_is_final() {
    let log = Log::new();
    let (mut h, _, _) = with_cancelled(&log, &FakeHistory::new(&log)).await;
    h.send(Event::Undo(1)).await;
    h.until(&Status::Transcribing).await;
    h.send(Event::Esc).await;
    let seen = h.until(&Status::Idle).await;
    assert_eq!(seen, [Status::Cancelled, Status::Idle]);
    assert!(log.has("history undo over 1"));
    assert!(!log.has("history discard 1"));
    h.send(Event::Undo(1)).await;
    h.send(Event::Retry(None)).await;
    tokio::time::sleep(ms(2000)).await;
    h.settle().await;
    assert!(log.pasted().is_empty());
    assert_eq!(opens(&log), 2);
}

/// #1486 AC-10: an Undo that fails is a failed dictation, with Retry.
#[tokio::test(start_paused = true)]
async fn an_undo_that_fails_can_be_retried() {
    let log = Log::new();
    let (mut h, fail, _) = with_cancelled(&log, &FakeHistory::new(&log)).await;
    *fail.lock().unwrap() = Some(err(ErrorKind::Network, "connection reset"));
    h.send(Event::Undo(1)).await;
    let seen = h.until(&Status::Idle).await;
    assert!(
        seen.iter()
            .any(|s| matches!(s, Status::Failed { retry: true, .. })),
        "{seen:?}"
    );
    assert!(log.has("history failed 1"));
    *fail.lock().unwrap() = None;
    h.send(Event::Retry(None)).await;
    h.until(&Status::Idle).await;
    assert_eq!(log.pasted(), [GIVEN_BACK]);
}

/// The samples the speech session took, from the log.
fn samples_sent(log: &Log) -> usize {
    log.entries()
        .iter()
        .filter_map(|e| {
            e.strip_prefix("audio ")?
                .split(' ')
                .next()?
                .parse::<usize>()
                .ok()
        })
        .sum()
}

/// `count` frames as a microphone gives them, one every 20 ms.
async fn live_frames(h: &Harness, from: i16, count: i16) {
    for i in from..from + count {
        h.frames(i, 1).await;
        tokio::time::sleep(ms(20)).await;
    }
}

/// #1481 AC-1: while a send to the speech provider does not return, a key release, Esc and the
/// longest length each stop the microphone at once, and Esc still cancels after a release.
async fn ends_while_a_send_hangs(end: &str) {
    let log = Log::new();
    let speech = FakeSpeech::new(&log, "words that never arrive");
    speech
        .sends
        .lock()
        .unwrap()
        .push_back(std::time::Duration::MAX);
    let cleanup = FakeCleanup::new(&log, "Never.");
    let mut settings = settings();
    settings.max_length = ms(3000);
    let mut h = Harness::start(&log, speech, cleanup, settings);

    h.send(Event::KeyDown).await;
    h.until(&Status::Recording).await;
    live_frames(&h, 0, 50).await;
    let stops_at = match end {
        "release" => {
            h.send(Event::KeyUp).await;
            1000
        }
        "esc" => {
            h.send(Event::Esc).await;
            1000
        }
        _ => 3000,
    };
    if end != "esc" {
        h.until(&Status::Transcribing).await;
        h.send(Event::Esc).await;
    }
    let seen = h.until(&Status::Idle).await;
    // #1486: once recording has ended, Esc keeps the dictation for Undo.
    let cancelled = if end == "esc" {
        Status::Cancelled
    } else {
        Status::CancelledKept { id: 1 }
    };
    assert!(seen.contains(&cancelled), "{end}: {seen:?}");
    assert_eq!(log.at("mic stop"), Some(stops_at), "{end}");
    h.settle().await;
    assert!(log.has("session closed"), "{end}: {:?}", log.entries());
    assert!(log.pasted().is_empty(), "{end}");
}

#[tokio::test(start_paused = true)]
async fn a_release_stops_the_microphone_while_a_send_hangs() {
    ends_while_a_send_hangs("release").await;
}

#[tokio::test(start_paused = true)]
async fn esc_stops_the_microphone_while_a_send_hangs() {
    ends_while_a_send_hangs("esc").await;
}

#[tokio::test(start_paused = true)]
async fn the_longest_length_stops_the_microphone_while_a_send_hangs() {
    ends_while_a_send_hangs("longest length").await;
}

/// #1481 AC-3: a stall of two seconds that ends loses nothing and shows no error, whether the key
/// is released during it or after it; a release during it stops the microphone at once.
#[tokio::test(start_paused = true)]
async fn a_stall_that_ends_loses_no_audio() {
    for (frames, released_at) in [(50, 1000), (150, 3000)] {
        let log = Log::new();
        let speech = FakeSpeech::new(&log, "every word of it came through");
        speech.sends.lock().unwrap().push_back(ms(2000));
        let cleanup = FakeCleanup::new(&log, "Every word of it came through.");
        let mut h = Harness::start(&log, speech, cleanup, settings());

        h.send(Event::KeyDown).await;
        h.until(&Status::Recording).await;
        live_frames(&h, 0, frames).await;
        h.send(Event::KeyUp).await;
        h.until(&Status::Done {
            raw: false,
            via: None,
        })
        .await;
        assert_eq!(log.at("mic stop"), Some(released_at));
        assert_eq!(log.pasted(), ["Every word of it came through."]);
        assert_eq!(samples_sent(&log), frames as usize * 480);
        assert_eq!(log.at("finalize"), Some(released_at.max(2000)));
    }
}

/// #1481 AC-4: a network at half the speed the audio needs, whose sends all return, does not keep
/// the microphone open after the release either, and every word still arrives.
#[tokio::test(start_paused = true)]
async fn a_slow_network_does_not_delay_the_release() {
    let log = Log::new();
    let mut speech = FakeSpeech::new(&log, "every word of it came through");
    speech.slower = 2;
    let cleanup = FakeCleanup::new(&log, "Every word of it came through.");
    let mut h = Harness::start(&log, speech, cleanup, settings());

    h.send(Event::KeyDown).await;
    h.until(&Status::Recording).await;
    live_frames(&h, 0, 100).await;
    h.send(Event::KeyUp).await;
    h.until(&Status::Done {
        raw: false,
        via: None,
    })
    .await;
    assert_eq!(log.at("mic stop"), Some(2000));
    assert_eq!(samples_sent(&log), 100 * 480);
    let firsts: Vec<u32> = log
        .entries()
        .iter()
        .filter(|e| e.starts_with("audio "))
        .map(|e| e.rsplit(' ').next().unwrap().parse().unwrap())
        .collect();
    assert!(firsts.is_sorted(), "out of order: {firsts:?}");
    assert_eq!(log.pasted(), ["Every word of it came through."]);
}

/// #1481 AC-2: on a network far too slow for the audio, that takes a block every 9 s and so never
/// stalls for ten, the wait after the release still ends by itself: 75 s and the length recorded,
/// with the audio kept for Retry.
#[tokio::test(start_paused = true)]
async fn a_network_that_only_trickles_ends_by_itself() {
    let log = Log::new();
    let mut speech = FakeSpeech::new(&log, "words that never arrive");
    speech.slower = 450;
    let cleanup = FakeCleanup::new(&log, "Never.");
    let mut h = Harness::start(&log, speech, cleanup, settings());
    h.send(Event::KeyDown).await;
    h.until(&Status::Recording).await;
    live_frames(&h, 0, 100).await;
    h.send(Event::KeyUp).await;
    h.until(&Status::Transcribing).await;
    let released = tokio::time::Instant::now();
    let seen = h.until(&Status::Idle).await;
    assert!(
        seen.iter()
            .any(|s| matches!(s, Status::Failed { retry: true, .. })),
        "{seen:?}"
    );
    assert!(released.elapsed() >= ms(77_000) && released.elapsed() < ms(78_000));
}

/// #1511: on that network a Retry ends by itself too, from the pill or from History: 75 s and
/// twice the length of the sound, with the item kept for another.
#[tokio::test(start_paused = true)]
async fn a_retry_on_a_network_that_only_trickles_ends_by_itself() {
    let log = Log::new();
    let mut speech = FakeSpeech::new(&log, "words that never arrive");
    speech.slower = 450;
    let cleanup = FakeCleanup::new(&log, "Never.");
    let mut h = Harness::start(&log, speech, cleanup, settings());
    h.send(Event::KeyDown).await;
    h.until(&Status::Recording).await;
    live_frames(&h, 0, 100).await;
    h.send(Event::KeyUp).await;
    h.until(&Status::Idle).await;
    for retry in [
        Event::Retry(None),
        Event::Retry(Some(1)),
        Event::Retry(None),
    ] {
        let asked = tokio::time::Instant::now();
        h.send(retry.clone()).await;
        let seen = h.until(&Status::Idle).await;
        assert!(
            seen.iter()
                .any(|s| matches!(s, Status::Failed { retry: true, .. })),
            "{retry:?}: {seen:?}"
        );
        let took = asked.elapsed();
        assert!(
            took >= ms(79_000) && took < ms(80_000),
            "{retry:?}: {took:?}"
        );
    }
}

/// #1511: a network at half the speed the sound needs brings a dictation of 100 s through, since it
/// also sends while it records; a Retry of it, which starts from nothing, comes through as well.
#[tokio::test(start_paused = true)]
async fn a_retry_comes_through_where_the_dictation_would() {
    let log = Log::new();
    let mut speech = FakeSpeech::new(&log, "every word of it came through");
    speech.slower = 2;
    *speech.finish_error.lock().unwrap() = Some(err(ErrorKind::Network, "busy"));
    let finish_error = speech.finish_error.clone();
    let cleanup = FakeCleanup::new(&log, "Every word of it came through.");
    let mut h = Harness::start(&log, speech, cleanup, settings());
    h.send(Event::KeyDown).await;
    h.until(&Status::Recording).await;
    live_frames(&h, 0, 5000).await;
    h.send(Event::KeyUp).await;
    let seen = h.until(&Status::Idle).await;
    let busy = |s: &Status| matches!(s, Status::Failed { message, .. } if message.contains("busy"));
    assert!(seen.iter().any(busy), "the dictation was sent: {seen:?}");
    *finish_error.lock().unwrap() = None;
    h.send(Event::Retry(None)).await;
    h.until(&Status::Done {
        raw: false,
        via: None,
    })
    .await;
    assert_eq!(log.pasted(), ["Every word of it came through."]);
}

/// #1481 AC-1: the app puts sound and keys in one queue (256 here) and drops a key that finds it full
/// (`try_send`). After a stall of 30 s, more blocks than it holds, a release and Esc still get in.
#[tokio::test(start_paused = true)]
async fn a_long_stall_never_fills_the_queue_the_keys_share() {
    for (key, ends) in [
        (Event::KeyUp, Status::Transcribing),
        (Event::Esc, Status::Cancelled),
    ] {
        let log = Log::new();
        let speech = FakeSpeech::new(&log, "words that never arrive");
        speech
            .sends
            .lock()
            .unwrap()
            .push_back(std::time::Duration::MAX);
        let cleanup = FakeCleanup::new(&log, "Never.");
        let mut h = Harness::start(&log, speech, cleanup, settings());
        h.send(Event::KeyDown).await;
        h.until(&Status::Recording).await;
        for i in 0..1500 {
            h.events
                .try_send(Event::Audio(vec![i; 480]))
                .expect("the queue is full");
            tokio::time::sleep(ms(20)).await;
        }
        h.events.try_send(key).expect("the key is dropped");
        h.until(&ends).await;
        assert_eq!(log.at("mic stop"), Some(30_000));
    }
}

/// #1481: the sound that waits is not sent after Esc, before the release or after it, once the
/// network moves again (after it, Undo sends the kept sound: #1486).
#[tokio::test(start_paused = true)]
async fn nothing_is_sent_after_esc() {
    for released in [false, true] {
        let log = Log::new();
        let speech = FakeSpeech::new(&log, "words that never arrive");
        speech.sends.lock().unwrap().push_back(ms(5000));
        let cleanup = FakeCleanup::new(&log, "Never.");
        let mut h = Harness::start(&log, speech, cleanup, settings());
        h.send(Event::KeyDown).await;
        h.until(&Status::Recording).await;
        live_frames(&h, 0, 100).await;
        if released {
            h.send(Event::KeyUp).await;
            h.until(&Status::Transcribing).await;
        }
        h.send(Event::Esc).await;
        h.until(&if released {
            Status::CancelledKept { id: 1 }
        } else {
            Status::Cancelled
        })
        .await;
        tokio::time::sleep(ms(20_000)).await;
        assert_eq!(samples_sent(&log), 0, "{released}: {:?}", log.entries());
        assert!(!log.has("finalize"), "{released}");
    }
}

/// #1481 AC-1: Esc also ends a Retry whose saved audio is stuck on its way out.
#[tokio::test(start_paused = true)]
async fn esc_ends_a_retry_whose_send_never_returns() {
    let log = Log::new();
    let speech = FakeSpeech::new(&log, "words that never arrive");
    *speech.finish_error.lock().unwrap() = Some(err(ErrorKind::Network, "connection reset"));
    let sends = speech.sends.clone();
    let cleanup = FakeCleanup::new(&log, "Never.");
    let mut h = Harness::start(&log, speech, cleanup, settings());
    h.send(Event::KeyDown).await;
    live_frames(&h, 0, 50).await;
    h.send(Event::KeyUp).await;
    h.until(&Status::Idle).await;

    sends.lock().unwrap().push_back(std::time::Duration::MAX);
    h.send(Event::Retry(None)).await;
    h.until(&Status::Transcribing).await;
    h.settle().await;
    h.send(Event::Esc).await;
    let seen = h.until(&Status::Idle).await;
    assert!(seen.contains(&Status::Cancelled), "{seen:?}");
}
