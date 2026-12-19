//! Provider settings, slice 9: the cleanup fallback (`specs/96-provider-settings/spec.md`,
//! R-24, R-24a, R-27). Tests cite AC-10 and AC-10a.

mod common;

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use common::*;
use hyperme_core::config::{self, Config, DEFAULT_CONFIG, Role};
use hyperme_core::dictation::{Event, Status};
use hyperme_core::fallback::Fallback;
use hyperme_core::traits::{CleanupProvider, ErrorKind, Via};

fn via() -> Via {
    Via {
        provider: "openai".into(),
        model: "gpt-6-luna".into(),
        name: "OpenAI".into(),
    }
}

async fn clean<C: CleanupProvider>(c: &C) -> (Result<(), hyperme_core::traits::Error>, String) {
    let mut text = String::new();
    let result = c.clean("raw words", None, &mut |p| text.push_str(p)).await;
    (result, text)
}

/// AC-10: the main provider answers an error, and the fallback cleans with the same transcript.
#[tokio::test]
async fn ac10_a_failing_main_provider_hands_over_to_the_fallback() {
    let log = Log::new();
    let mut main = FakeCleanup::new(&log, "");
    main.reply = Err(err(ErrorKind::Other, "groq: HTTP 500"));
    let both = Fallback::new(main, Some((FakeCleanup::new(&log, "Clean words."), via())));
    let (result, text) = clean(&both).await;
    result.unwrap();
    assert_eq!(text, "Clean words.");
    assert_eq!(both.fallback_used(), Some(via()));
    assert_eq!(
        log.entries()
            .iter()
            .filter(|e| e.starts_with("clean: raw words"))
            .count(),
        2
    );
}

/// The fallback is not used when the main one works, and is forgotten on the next call.
#[tokio::test]
async fn a_working_main_provider_never_calls_the_fallback() {
    let log = Log::new();
    let both = Fallback::new(
        FakeCleanup::new(&log, "Main."),
        Some((FakeCleanup::new(&log, "Fallback."), via())),
    );
    let (_, text) = clean(&both).await;
    assert_eq!(text, "Main.");
    assert_eq!(both.fallback_used(), None);
    // Only the main provider is warmed (R-30).
    both.warm().await.unwrap();
    assert_eq!(
        log.entries().iter().filter(|e| *e == "warm start").count(),
        1
    );
}

/// AC-10a: with no fallback ready, a failing main provider gives today's error at once.
#[tokio::test(start_paused = true)]
async fn ac10a_without_a_ready_fallback_the_error_comes_back_at_once() {
    let log = Log::new();
    let mut main = FakeCleanup::new(&log, "");
    main.reply = Err(err(ErrorKind::Auth, "groq: key rejected"));
    let alone = Fallback::alone(main);
    let start = tokio::time::Instant::now();
    let (result, _) = clean(&alone).await;
    assert!(result.is_err());
    assert_eq!(start.elapsed(), Duration::ZERO);
    assert_eq!(alone.fallback_used(), None);
}

/// AC-10 (R-27): the pill says "via" the fallback and the timing line names it.
#[tokio::test(start_paused = true)]
async fn ac10_the_pill_and_timing_line_name_the_fallback() {
    let log = Log::new();
    let speech = FakeSpeech::new(&log, "please send the numbers to the team today");
    let mut cleanup = FakeCleanup::new(&log, "Please send the numbers to the team today.");
    cleanup.via = Some(via());
    let timing = FakeTiming::default();
    let mut h = Harness::start_timed(&log, speech, cleanup, settings(), timing.clone(), true);
    h.send(Event::KeyDown).await;
    h.frames(0, 5).await;
    tokio::time::sleep(ms(600)).await;
    h.send(Event::KeyUp).await;
    h.until(&Status::Done {
        raw: false,
        via: Some("OpenAI".into()),
    })
    .await;
    h.settle().await;
    let line = timing.lines.lock().unwrap()[0].clone();
    assert!(!line.fallback);
    assert_eq!(
        line.cleanup_via,
        Some(("openai".to_owned(), "gpt-6-luna".to_owned()))
    );
}

/// R-3, R-24: a fallback in the config is built from the catalogue: the main prompt and
/// deadline, the fallback's endpoint and the model's fastest effort.
#[test]
fn a_cleanup_fallback_in_the_config_takes_its_endpoint_from_the_catalogue() {
    let text = config::set_fallback(
        DEFAULT_CONFIG,
        Role::Cleanup,
        Some(("openai", "gpt-6-luna")),
    )
    .unwrap();
    assert!(text.contains("fallback = { provider = \"openai\", model = \"gpt-6-luna\" }"));
    let config = Config::parse(&text, Path::new("config.toml")).unwrap();
    let fallback = config.cleanup_fallback().unwrap();
    assert_eq!(fallback.provider, "openai");
    assert_eq!(fallback.endpoint, "https://api.openai.com/v1");
    assert_eq!(fallback.reasoning_effort, "none");
    assert_eq!(fallback.deadline_ms, config.cleanup.deadline_ms);
    // Cleared again, the file is as it was.
    let cleared = config::set_fallback(&text, Role::Cleanup, None).unwrap();
    assert_eq!(cleared, DEFAULT_CONFIG);
    assert!(Config::default().cleanup_fallback().is_none());
}

/// A fallback must be a provider that can fill the role.
#[test]
fn a_fallback_of_the_wrong_kind_is_refused() {
    let msg = config::set_fallback(
        DEFAULT_CONFIG,
        Role::Cleanup,
        Some(("speechmatics", "melia-1")),
    )
    .unwrap_err()
    .to_string();
    assert!(msg.contains("cleanup.fallback"), "{msg}");
}

/// AC-14 (R-29): the Privacy section's list names every provider set, fallbacks included, and
/// a server on this Mac as such.
#[test]
fn ac14_every_provider_set_is_a_destination_fallbacks_included() {
    // No keys: Automatic finds no scored model, so commands run on the default (spec 1037).
    let default = Config::default();
    let only = default.destinations(&config::automatic_commands(&default, &|_| false).task);
    let names: Vec<&str> = only.iter().map(|d| d.name.as_str()).collect();
    // Speech, cleanup and commands (spec 27 R-30), each on its own row.
    assert_eq!(names, ["Speechmatics", "Groq", "Groq"]);
    assert!(
        only.iter()
            .all(|d| d.fallback_for.is_none() && !d.on_this_mac)
    );

    let text = config::set_fallback(
        DEFAULT_CONFIG,
        Role::Cleanup,
        Some(("openai", "gpt-6-luna")),
    )
    .unwrap();
    let text = config::set_fallback(
        &text,
        Role::Speech,
        Some(("openai-speech", "gpt-live-transcribe")),
    )
    .unwrap();
    let set = Config::parse(&text, Path::new("config.toml")).unwrap();
    let both = set.destinations(&config::automatic_commands(&set, &|_| false).task);
    let shown: Vec<(Role, &str, Option<&str>)> = both
        .iter()
        .map(|d| (d.role, d.name.as_str(), d.fallback_for.as_deref()))
        .collect();
    assert_eq!(
        shown,
        [
            (Role::Speech, "Speechmatics", None),
            (Role::Speech, "OpenAI", Some("Speechmatics")),
            (Role::Cleanup, "Groq", None),
            (Role::Cleanup, "OpenAI", Some("Groq")),
            (Role::Commands, "Groq", None),
        ]
    );
}

/// Issue #1036, AC-1, AC-2: a main provider at its limit hands over as any failure does, and the
/// wrapper says the limit was the reason, so the notice can tell it from a failing provider.
#[tokio::test]
async fn a_limited_main_provider_is_reported_as_limited() {
    let log = Log::new();
    let mut main = FakeCleanup::new(&log, "");
    main.reply = Err(err(ErrorKind::Limited, "groq: the limit is reached"));
    let both = Fallback::new(main, Some((FakeCleanup::new(&log, "Clean."), via())));
    let (result, text) = clean(&both).await;
    result.unwrap();
    assert_eq!(text, "Clean.");
    assert!(both.main_limited());
    assert_eq!(both.fallback_used(), Some(via()));

    let other = Fallback::new(
        FakeCleanup::new(&log, "Main."),
        Some((FakeCleanup::new(&log, "Clean."), via())),
    );
    clean(&other).await.0.unwrap();
    assert!(!other.main_limited());
}

/// Issue #1036 (architect, point 5): while the main provider is at its limit, key-down warms the
/// fallback, which is the one that will answer; otherwise only the main one (R-30).
#[tokio::test]
async fn while_limited_the_fallback_is_warmed() {
    let (main_log, spare_log) = (Log::new(), Log::new());
    let mut main = FakeCleanup::new(&main_log, "");
    main.warm_error = Some(err(ErrorKind::Limited, "groq: the limit is reached"));
    let both = Fallback::new(main, Some((FakeCleanup::new(&spare_log, "x"), via())));
    both.warm().await.unwrap();
    assert!(spare_log.entries().contains(&"warmed".to_owned()));

    let mut main = FakeCleanup::new(&main_log, "");
    main.warm_error = Some(err(ErrorKind::Network, "groq: down"));
    let spare_log = Log::new();
    let both = Fallback::new(main, Some((FakeCleanup::new(&spare_log, "x"), via())));
    assert!(both.warm().await.is_err());
    assert!(spare_log.entries().is_empty());
}

/// Issue #1036, AC-3: with no fallback, a cleanup at the provider's limit pastes the raw
/// transcript, says "Raw text", and its trace records the limit. One notice per limit spell:
/// not on the second limited dictation, and again only after the main provider has cleaned one.
#[tokio::test(start_paused = true)]
async fn ac3_a_limit_with_no_fallback_pastes_raw_and_brings_one_notice() {
    use hyperme_core::fallback::{LimitNotice, LimitSpell};
    let log = Log::new();
    let speech = FakeSpeech::new(&log, "please send the numbers");
    let limited = || {
        let mut c = FakeCleanup::new(&log, "");
        c.reply = Err(err(ErrorKind::Limited, "groq: the limit is reached"));
        c
    };
    let mut h = Harness::start(&log, speech.clone(), limited(), settings());
    let dictate = async |h: &mut Harness, done: Status| {
        h.send(Event::KeyDown).await;
        h.frames(0, 3).await;
        tokio::time::sleep(ms(400)).await;
        h.send(Event::KeyUp).await;
        h.until(&done).await;
        h.until(&Status::Idle).await;
    };
    let raw = Status::Done {
        raw: true,
        via: None,
    };
    dictate(&mut h, raw.clone()).await;
    dictate(&mut h, raw.clone()).await;
    let switch = |cleanup| {
        Arc::new(hyperme_core::dictation::Providers {
            speech: speech.clone(),
            cleanup,
        })
    };
    h.switch
        .send(switch(FakeCleanup::new(&log, "Please send the numbers.")))
        .unwrap();
    let clean = Status::Done {
        raw: false,
        via: None,
    };
    dictate(&mut h, clean).await;
    h.switch.send(switch(limited())).unwrap();
    dictate(&mut h, raw).await;
    h.settle().await;

    let traces = h.traces.all();
    assert_eq!(traces.len(), 4);
    let flags: Vec<_> = traces
        .iter()
        .map(|t| t.root().bool("cleanup_limited"))
        .collect();
    assert_eq!(flags, [Some(true), Some(true), None, Some(true)]);
    let mut spell = LimitSpell::default();
    let notices: Vec<_> = traces.iter().map(|t| spell.observe(t)).collect();
    assert_eq!(
        notices,
        [Some(LimitNotice::Raw), None, None, Some(LimitNotice::Raw)]
    );
}

/// One dictation per cleanup, in turn, through the engine; the traces they leave.
async fn traces_of(cleanups: Vec<FakeCleanup>) -> Vec<hyperme_core::trace::FinishedTrace> {
    let log = Log::new();
    let speech = FakeSpeech::new(&log, "please send the numbers");
    let mut h = Harness::start(
        &log,
        speech.clone(),
        FakeCleanup::new(&log, "x"),
        settings(),
    );
    for cleanup in cleanups {
        h.switch
            .send(Arc::new(hyperme_core::dictation::Providers {
                speech: speech.clone(),
                cleanup,
            }))
            .unwrap();
        h.send(Event::KeyDown).await;
        h.frames(0, 3).await;
        tokio::time::sleep(ms(400)).await;
        h.send(Event::KeyUp).await;
        h.until(&Status::Idle).await;
    }
    h.settle().await;
    h.traces.all()
}

/// Issue #1036: a limit spell ends only when the main provider cleans a dictation. A raw paste
/// for another reason, or a fallback that answered for another reason, does not end it.
#[tokio::test(start_paused = true)]
async fn a_limit_spell_ends_only_when_the_main_provider_cleans() {
    use hyperme_core::fallback::{LimitNotice, LimitSpell};
    let log = Log::new();
    let raw = |kind| {
        let mut c = FakeCleanup::new(&log, "");
        c.reply = Err(err(kind, "groq: no"));
        c
    };
    let traces = traces_of(vec![
        raw(ErrorKind::Limited),
        raw(ErrorKind::Other),
        raw(ErrorKind::Limited),
    ])
    .await;
    let mut spell = LimitSpell::default();
    let notices: Vec<_> = traces.iter().map(|t| spell.observe(t)).collect();
    assert_eq!(notices, [Some(LimitNotice::Raw), None, None]);
}

/// Issue #1036: cleanups the fallback answered because the main provider was at its limit bring
/// one limit notice and never count toward R-28's "keeps failing"; one the fallback answered for
/// another reason does count, and does not end the spell.
#[tokio::test(start_paused = true)]
async fn limited_cleanups_bring_the_limit_notice_not_the_streak() {
    use hyperme_core::config::Role;
    use hyperme_core::fallback::{FallbackStreak, LimitNotice, LimitSpell};
    let log = Log::new();
    let by_fallback = |limited| {
        let mut c = FakeCleanup::new(&log, "Please send the numbers.");
        c.via = Some(via());
        c.limited = limited;
        c
    };
    let traces = traces_of(vec![
        by_fallback(true),
        by_fallback(true),
        by_fallback(true),
        by_fallback(false),
        by_fallback(true),
    ])
    .await;
    let mut spell = LimitSpell::default();
    let notices: Vec<_> = traces.iter().map(|t| spell.observe(t)).collect();
    assert_eq!(
        notices,
        [Some(LimitNotice::Fallback), None, None, None, None]
    );
    let mut streak = FallbackStreak::default();
    let streaks: Vec<Vec<Role>> = traces.iter().map(|t| streak.observe(t)).collect();
    assert!(streaks.iter().all(Vec::is_empty), "{streaks:?}");
}
