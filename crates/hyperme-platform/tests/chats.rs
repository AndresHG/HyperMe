//! Spec 271 slice 1: Chat's threads in the history store. Tests cite the spec's requirements
//! and acceptance criteria. Audio is synthetic; every store lives in a fresh folder under the
//! target directory, on a manual clock.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};

use hyperme_core::agent::label::{Label, Mark, Used};
use hyperme_core::config::Retention;
use hyperme_core::traits::History;
use hyperme_platform::history::{ChatSettings, HistorySettings, SqliteHistory, TurnState};

const DAY_MS: i64 = 24 * 60 * 60 * 1000;

fn temp_dir(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("chats")
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn tone(ms: usize) -> Vec<i16> {
    (0..ms * 24)
        .map(|i| ((i as f32 * 0.05).sin() * 8000.0) as i16)
        .collect()
}

fn history(enabled: bool, retention: Retention, size_limit_mb: u64) -> HistorySettings {
    HistorySettings {
        enabled,
        retention,
        size_limit_bytes: size_limit_mb * 1024 * 1024,
    }
}

fn chats(keep: bool, retention: Retention) -> ChatSettings {
    ChatSettings { keep, retention }
}

fn open_store(
    dir: &Path,
    settings: HistorySettings,
    chat: ChatSettings,
) -> (SqliteHistory, Arc<AtomicI64>) {
    let clock = Arc::new(AtomicI64::new(100 * DAY_MS));
    let now = clock.clone();
    let store =
        SqliteHistory::open_with_clock(dir, settings, chat, move || now.load(Ordering::SeqCst))
            .unwrap();
    (store, clock)
}

/// A spoken question: recorded as every dictation is, then handed to Chat by the router.
fn speak(store: &mut SqliteHistory, ms: usize) -> i64 {
    let id = store.begin(Some("TextEdit")).unwrap();
    for frame in tone(ms).chunks(480) {
        store.append(id, frame).unwrap();
    }
    id
}

fn dictate(store: &mut SqliteHistory, text: &str, ms: usize) -> i64 {
    let id = speak(store, ms);
    store.done(id, text, "heard", Some("en")).unwrap();
    id
}

/// R-9, spec 27 R-28 as amended: a spoken question becomes a turn of a new thread that holds
/// its text and audio, and leaves no history item behind.
#[test]
fn a_spoken_question_moves_to_its_thread_and_leaves_no_history_item() {
    let dir = temp_dir("moves");
    let (mut store, _) = open_store(
        &dir,
        history(true, Retention::Days(30), 1024),
        chats(true, Retention::Days(30)),
    );
    let dictation = speak(&mut store, 800);
    let (thread, turn) = store
        .ask(None, "What is the capital of Peru?", Some(dictation))
        .unwrap();
    assert!(store.items().unwrap().is_empty(), "no history item");
    assert_eq!(store.question_audio(turn).unwrap(), tone(800));

    store.answered(turn, "Lima.", Some("model-a")).unwrap();
    let turns = store.turns(thread).unwrap();
    assert_eq!(turns.len(), 1);
    assert_eq!(turns[0].question, "What is the capital of Peru?");
    assert_eq!(turns[0].answer.as_deref(), Some("Lima."));
    assert_eq!(turns[0].state, TurnState::Answered);
    assert!(turns[0].has_audio, "history on keeps the audio");

    // A follow-up goes to the same thread; a typed one has no audio.
    let (same, typed) = store.ask(Some(thread), "And of Chile?", None).unwrap();
    assert_eq!(same, thread);
    store.answered(typed, "Santiago.", None).unwrap();
    assert_eq!(store.turns(thread).unwrap().len(), 2);
    assert_eq!(store.threads(None, 50).unwrap().len(), 1);
}

/// AC-10, R-20: with history off and Keep chats on, threads keep their text and a question's
/// audio stays only until its answer arrives.
#[test]
fn history_off_drops_question_audio_once_answered() {
    let dir = temp_dir("history-off");
    let (mut store, _) = open_store(
        &dir,
        history(false, Retention::Days(30), 1024),
        chats(true, Retention::Days(30)),
    );
    let dictation = speak(&mut store, 500);
    let (thread, turn) = store
        .ask(None, "¿Qué hora es en Tokio?", Some(dictation))
        .unwrap();
    assert!(store.question_audio(turn).is_ok(), "kept until answered");
    store.answered(turn, "Las 3.", None).unwrap();
    let turns = store.turns(thread).unwrap();
    assert_eq!(turns[0].question, "¿Qué hora es en Tokio?");
    assert!(!turns[0].has_audio);
    assert!(store.question_audio(turn).is_err());
    assert_eq!(store.total_bytes().unwrap(), 0);
}

/// AC-10, R-20: with Keep chats off, the card works but nothing is kept after it closes.
#[test]
fn keep_chats_off_keeps_nothing_after_the_card_closes() {
    let dir = temp_dir("keep-off");
    let (mut store, _) = open_store(
        &dir,
        history(true, Retention::Days(30), 1024),
        chats(false, Retention::Days(30)),
    );
    let dictation = speak(&mut store, 500);
    let (thread, turn) = store
        .ask(None, "How far is the moon?", Some(dictation))
        .unwrap();
    store.answered(turn, "About 384,000 km.", None).unwrap();
    assert_eq!(
        store.turns(thread).unwrap().len(),
        1,
        "while the card is open"
    );
    store.card_closed(thread).unwrap();
    assert!(store.threads(None, 50).unwrap().is_empty());
    assert!(store.question_audio(turn).is_err());
    assert_eq!(store.total_bytes().unwrap(), 0);
}

/// AC-10, R-19: a thread past Chat's days goes with its audio; history's days do not apply.
#[test]
fn threads_follow_chats_own_days() {
    let dir = temp_dir("retention");
    let (mut store, clock) = open_store(
        &dir,
        history(true, Retention::Days(3), 1024),
        chats(true, Retention::Days(30)),
    );
    let old = speak(&mut store, 300);
    let (old_thread, old_turn) = store.ask(None, "Old question", Some(old)).unwrap();
    store.answered(old_turn, "Old answer", None).unwrap();

    // Ten days on: past history's 3 days, inside Chat's 30.
    clock.fetch_add(10 * DAY_MS, Ordering::SeqCst);
    dictate(&mut store, "A dictation.", 300);
    assert_eq!(store.threads(None, 50).unwrap().len(), 1);

    // Forty days on: past Chat's 30.
    clock.fetch_add(30 * DAY_MS, Ordering::SeqCst);
    let (_, new_turn) = store.ask(None, "New question", None).unwrap();
    store.answered(new_turn, "New answer", None).unwrap();
    let threads = store.threads(None, 50).unwrap();
    assert_eq!(threads.len(), 1);
    assert_ne!(threads[0].id, old_thread);
    assert!(store.question_audio(old_turn).is_err());
}

/// Issue 1183: opening the history never applies a default to Chat's days. A thread older than
/// 30 days survives the launch when Chat keeps threads without limit.
#[test]
fn a_launch_keeps_threads_older_than_the_default_days() {
    let dir = temp_dir("launch-keeps");
    let settings = history(true, Retention::Unlimited, 1024);
    let (mut store, _) = open_store(&dir, settings, chats(true, Retention::Unlimited));
    let (thread, turn) = store.ask(None, "Old question", None).unwrap();
    store.answered(turn, "Old answer", None).unwrap();
    drop(store);

    let later = 200 * DAY_MS;
    let store = SqliteHistory::open_with_clock(
        &dir,
        settings,
        chats(true, Retention::Unlimited),
        move || later,
    )
    .unwrap();
    let threads = store.threads(None, 50).unwrap();
    assert_eq!(threads.len(), 1);
    assert_eq!(threads[0].id, thread);
}

/// Issue 1185: the first cleanup at launch knows Chat's days. A store over its size limit at
/// launch loses its expired thread first, and keeps the older dictation that then fits; with
/// interim days the size limit took that dictation before the thread expired.
#[test]
fn the_first_cleanup_at_launch_expires_threads_before_the_size_limit() {
    let dir = temp_dir("launch-expires-first");
    let chat = chats(true, Retention::Days(30));
    let (mut store, clock) = open_store(&dir, history(true, Retention::Unlimited, 1024), chat);
    let older = dictate(&mut store, "Older dictation.", 60_000);
    clock.fetch_add(DAY_MS, Ordering::SeqCst);
    let q = speak(&mut store, 60_000);
    let (thread, turn) = store.ask(None, "Old question", Some(q)).unwrap();
    store.answered(turn, "Old answer", None).unwrap();
    store.card_closed(thread).unwrap();
    clock.fetch_add(DAY_MS, Ordering::SeqCst);
    let newer = dictate(&mut store, "Newer dictation.", 60_000);
    drop(store);

    // Forty days on, at a launch with a limit that holds two of the three minutes: the thread is
    // past Chat's 30 days, the dictations are kept without limit.
    let later = clock.load(Ordering::SeqCst) + 40 * DAY_MS;
    let store = SqliteHistory::open_with_clock(
        &dir,
        history(true, Retention::Unlimited, 6),
        chat,
        move || later,
    )
    .unwrap();
    assert!(
        store.threads(None, 50).unwrap().is_empty(),
        "the thread expired"
    );
    let ids: Vec<i64> = store.items().unwrap().iter().map(|i| i.id).collect();
    assert_eq!(
        ids,
        vec![newer, older],
        "no dictation went for the size limit"
    );
}

/// AC-10, R-19a: the size limit removes the oldest items, dictations and threads alike.
#[test]
fn the_size_limit_removes_the_oldest_items_of_either_kind() {
    let dir = temp_dir("size");
    // One minute of audio is about 2.8 MB; the limit holds two of the three.
    let (mut store, clock) = open_store(
        &dir,
        history(true, Retention::Unlimited, 6),
        chats(true, Retention::Unlimited),
    );
    let q = speak(&mut store, 60_000);
    let (oldest_thread, turn) = store.ask(None, "Oldest question", Some(q)).unwrap();
    store.answered(turn, "Answer", None).unwrap();
    store.card_closed(oldest_thread).unwrap();
    clock.fetch_add(1000, Ordering::SeqCst);
    let middle = dictate(&mut store, "Middle dictation.", 60_000);
    clock.fetch_add(1000, Ordering::SeqCst);
    let newest = dictate(&mut store, "Newest dictation.", 60_000);

    assert!(
        store.threads(None, 50).unwrap().is_empty(),
        "the oldest went"
    );
    assert!(store.turns(oldest_thread).unwrap().is_empty());
    let ids: Vec<i64> = store.items().unwrap().iter().map(|i| i.id).collect();
    assert_eq!(ids, vec![newest, middle]);
}

/// AC-10, R-19a, R-21: Clear chats removes every thread and its audio and leaves dictations;
/// deleting dictations leaves threads; deleting one thread removes its turns and audio.
#[test]
fn clear_chats_and_delete_act_on_threads_only() {
    let dir = temp_dir("clear");
    let (mut store, _) = open_store(
        &dir,
        history(true, Retention::Days(30), 1024),
        chats(true, Retention::Days(30)),
    );
    let kept = dictate(&mut store, "Kept dictation.", 300);
    let q1 = speak(&mut store, 300);
    let (first, t1) = store.ask(None, "First?", Some(q1)).unwrap();
    store.answered(t1, "One.", None).unwrap();
    let q2 = speak(&mut store, 300);
    let (second, t2) = store.ask(None, "Second?", Some(q2)).unwrap();
    store.answered(t2, "Two.", None).unwrap();

    store.delete_item(kept).unwrap();
    assert_eq!(store.threads(None, 50).unwrap().len(), 2);

    store.delete_thread(first).unwrap();
    assert!(store.turns(first).unwrap().is_empty());
    assert!(store.question_audio(t1).is_err());
    assert_eq!(store.threads(None, 50).unwrap()[0].id, second);

    let other = dictate(&mut store, "Another dictation.", 300);
    store.clear_chats().unwrap();
    assert!(store.threads(None, 50).unwrap().is_empty());
    assert!(store.question_audio(t2).is_err());
    assert_eq!(store.items().unwrap()[0].id, other);
}

/// Spec 12 AC-97 (R-130): what still names a deleted chat or question never finds another, also when it was
/// there before this run. A question in a chat that is gone says so and keeps nothing.
#[test]
fn a_deleted_chats_number_is_not_given_again() {
    let dir = temp_dir("numbers");
    let open = || {
        let keeps = chats(true, Retention::Days(30));
        open_store(&dir, history(true, Retention::Days(30), 1024), keeps).0
    };
    let before = open().ask(None, "Before?", None).unwrap();
    let mut store = open();
    store.delete_thread(before.0).unwrap();
    let first = store.ask(None, "First?", None).unwrap();
    assert!(
        first.0 > before.0 && first.1 > before.1,
        "{before:?} {first:?}"
    );
    store.clear_chats().unwrap();
    let (chat, turn) = store.ask(None, "Second?", None).unwrap();
    assert!(chat > first.0 && turn > first.1, "{first:?} {chat} {turn}");
    // Regenerate takes only the question back.
    let (_, taken) = store.ask(Some(chat), "Third?", None).unwrap();
    store.delete_turn(taken).unwrap();
    assert!(store.ask(Some(chat), "Fourth?", None).unwrap().1 > taken);

    let why = store.ask(Some(before.0), "And then?", None).unwrap_err();
    assert_eq!(why.message, "Its chat was deleted");
    assert_eq!(store.threads(None, 50).unwrap().len(), 1);
    assert_eq!(store.turns(chat).unwrap().len(), 2);
}

/// R-24: a failed answer keeps the question and the failure in the thread.
#[test]
fn a_failed_answer_keeps_the_question() {
    let dir = temp_dir("failed");
    let (mut store, _) = open_store(
        &dir,
        history(true, Retention::Days(30), 1024),
        chats(true, Retention::Days(30)),
    );
    let q = speak(&mut store, 300);
    let (thread, turn) = store.ask(None, "Will it rain?", Some(q)).unwrap();
    store.turn_failed(turn, "Took too long").unwrap();
    let turns = store.turns(thread).unwrap();
    assert_eq!(turns[0].state, TurnState::Failed);
    assert_eq!(turns[0].message.as_deref(), Some("Took too long"));
    assert!(turns[0].has_audio, "kept for Retry");
}

/// R-8, R-13: threads newest first in pages, and search over questions and answers ignoring
/// case and accents.
#[test]
fn threads_page_newest_first_and_search_folds_accents() {
    let dir = temp_dir("search");
    let (mut store, clock) = open_store(
        &dir,
        history(true, Retention::Days(30), 1024),
        chats(true, Retention::Days(30)),
    );
    let mut ids = Vec::new();
    for n in 0..5 {
        clock.fetch_add(1000, Ordering::SeqCst);
        let (thread, turn) = store.ask(None, &format!("Question {n}"), None).unwrap();
        store.answered(turn, "Nothing", None).unwrap();
        ids.push(thread);
    }
    let (dentist, turn) = store.ask(None, "¿Cuándo es el dentista?", None).unwrap();
    store.answered(turn, "Mañana a las 10.", None).unwrap();

    let first = store.threads(None, 3).unwrap();
    assert_eq!(first[0].id, dentist);
    assert_eq!(first[0].question, "¿Cuándo es el dentista?");
    let last = first.last().unwrap();
    let rest = store.threads(Some((last.updated_ms, last.id)), 50).unwrap();
    assert_eq!(first.len() + rest.len(), 6);
    assert_eq!(rest.last().unwrap().id, ids[0]);

    let found = store.search_threads("DENTISTA manana", None, 50).unwrap();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].id, dentist);
}

/// Issue 400, AC-1 and AC-2: one thread is read by its id, however old, as the list shows it;
/// a deleted or unknown id reads as none.
#[test]
fn one_thread_is_read_by_id_outside_the_newest_page() {
    let dir = temp_dir("by-id");
    let (mut store, clock) = open_store(
        &dir,
        history(true, Retention::Days(30), 1024),
        chats(true, Retention::Days(30)),
    );
    let mut ids = Vec::new();
    for n in 0..5 {
        clock.fetch_add(1000, Ordering::SeqCst);
        let (thread, turn) = store.ask(None, &format!("Question {n}"), None).unwrap();
        store.answered(turn, "Nothing", None).unwrap();
        ids.push(thread);
    }
    let oldest = ids[0];
    assert!(
        store
            .threads(None, 2)
            .unwrap()
            .iter()
            .all(|t| t.id != oldest)
    );

    let listed = store.threads(None, 50).unwrap().pop().unwrap();
    assert_eq!(store.thread(oldest).unwrap(), Some(listed));

    store.delete_thread(oldest).unwrap();
    assert_eq!(store.thread(oldest).unwrap(), None);
    assert_eq!(store.thread(9_999).unwrap(), None);
}

/// R-9 (review of PR 323): `ask` is all or nothing. When the audio cannot move, no thread is
/// left behind and the dictation keeps its row and its audio.
#[test]
fn a_failed_audio_move_leaves_the_dictation_as_it_was() {
    let dir = temp_dir("failed-move");
    let (mut store, _) = open_store(
        &dir,
        history(true, Retention::Days(30), 1024),
        chats(true, Retention::Days(30)),
    );
    let dictation = speak(&mut store, 400);
    // The first turn's audio file name is taken by a folder, so the move fails.
    std::fs::create_dir_all(dir.join("audio").join("q-1.wav").join("blocker")).unwrap();
    assert!(store.ask(None, "Lost?", Some(dictation)).is_err());
    assert!(store.threads(None, 50).unwrap().is_empty());
    assert_eq!(store.items().unwrap()[0].id, dictation);
    assert_eq!(store.audio(dictation).unwrap(), tone(400));
}

/// R-19a (review of PR 323): the size limit removes only threads that free audio, never one
/// still waiting for its answer or on the open card.
#[test]
fn the_size_limit_spares_text_only_waiting_and_open_threads() {
    let dir = temp_dir("size-spares");
    let (mut store, clock) = open_store(
        &dir,
        history(true, Retention::Unlimited, 6),
        chats(true, Retention::Unlimited),
    );
    // Oldest: a typed thread, text only.
    let (typed, t0) = store.ask(None, "Typed question", None).unwrap();
    store.answered(t0, "Typed answer", None).unwrap();
    clock.fetch_add(1000, Ordering::SeqCst);
    // Then a spoken thread still waiting for its answer, on the open card.
    let q = speak(&mut store, 60_000);
    let (waiting, waiting_turn) = store.ask(None, "Waiting question", Some(q)).unwrap();
    clock.fetch_add(1000, Ordering::SeqCst);
    let middle = dictate(&mut store, "Middle dictation.", 60_000);
    clock.fetch_add(1000, Ordering::SeqCst);
    let newest = dictate(&mut store, "Newest dictation.", 60_000);

    // The limit holds two minutes: the oldest dictation went, the threads stayed.
    let ids: Vec<i64> = store.items().unwrap().iter().map(|i| i.id).collect();
    assert_eq!(ids, vec![newest]);
    assert_ne!(middle, newest);
    let threads: Vec<i64> = store
        .threads(None, 50)
        .unwrap()
        .iter()
        .map(|t| t.id)
        .collect();
    assert!(threads.contains(&typed) && threads.contains(&waiting));
    store.answered(waiting_turn, "Late answer", None).unwrap();
}

/// R-20 (review of PR 323): with Keep chats off and history off, a failed question's audio
/// still goes after 24 hours, while its card is open.
#[test]
fn keep_chats_off_still_expires_failed_audio_with_history_off() {
    let dir = temp_dir("keep-off-history-off");
    let (mut store, clock) = open_store(
        &dir,
        history(false, Retention::Days(30), 1024),
        chats(false, Retention::Days(30)),
    );
    let q = speak(&mut store, 300);
    let (thread, turn) = store.ask(None, "Will it snow?", Some(q)).unwrap();
    store.turn_failed(turn, "Took too long").unwrap();
    assert!(store.question_audio(turn).is_ok(), "kept for Retry");
    clock.fetch_add(25 * 60 * 60 * 1000, Ordering::SeqCst);
    store.cleanup().unwrap();
    assert!(store.question_audio(turn).is_err());
    assert_eq!(
        store.turns(thread).unwrap().len(),
        1,
        "the card is still open"
    );
}

/// Spec 271, R-6, R-20 (review of PR 325): a question answered on the Mac is kept in one step,
/// question and answer together, so no turn is left waiting; with history off its audio goes
/// at once.
#[test]
fn a_local_answer_is_kept_in_one_step() {
    let dir = temp_dir("local-answer");
    let (mut store, _) = open_store(
        &dir,
        history(false, Retention::Days(30), 1024),
        chats(true, Retention::Days(30)),
    );
    let dictation = speak(&mut store, 300);
    let (thread, turn) = store
        .ask_answered(
            None,
            "what's on today?",
            Some(dictation),
            "Today · Friday 27",
        )
        .unwrap();
    let turns = store.turns(thread).unwrap();
    assert_eq!(turns[0].id, turn);
    assert_eq!(turns[0].state, TurnState::Answered);
    assert_eq!(turns[0].answer.as_deref(), Some("Today · Friday 27"));
    assert!(!turns[0].has_audio);
    assert!(store.items().unwrap().is_empty());
}

/// Spec 271, R-12 (Regenerate): the last turn can be taken back, with its audio; the thread
/// keeps its earlier turns, and a thread left with none goes too.
#[test]
fn the_last_turn_can_be_taken_back() {
    let dir = temp_dir("delete-turn");
    let (mut store, _) = open_store(
        &dir,
        history(true, Retention::Days(30), 1024),
        chats(true, Retention::Days(30)),
    );
    let (thread, first) = store.ask(None, "First?", None).unwrap();
    store.answered(first, "One.", None).unwrap();
    let q = speak(&mut store, 300);
    let (_, second) = store.ask(Some(thread), "Second?", Some(q)).unwrap();
    store.answered(second, "Two.", None).unwrap();
    store.delete_turn(second).unwrap();
    assert!(store.question_audio(second).is_err());
    let turns = store.turns(thread).unwrap();
    assert_eq!(turns.len(), 1);
    assert_eq!(turns[0].question, "First?");
    store.delete_turn(first).unwrap();
    assert!(store.threads(None, 50).unwrap().is_empty());
}

/// Spec 271, AC-1 (review of PR 338): Esc to the engine mid-answer, or its backstop, marks the
/// dictation failed after the question already moved to its thread. Nothing comes back in
/// History: the question is in Chat only, with its audio.
#[test]
fn a_question_dropped_mid_answer_is_in_chat_only() {
    let dir = temp_dir("esc-mid-answer");
    let (mut store, _) = open_store(
        &dir,
        history(true, Retention::Days(30), 1024),
        chats(true, Retention::Days(30)),
    );
    let dictation = speak(&mut store, 400);
    let (thread, turn) = store.ask(None, "Tell me a story", Some(dictation)).unwrap();
    store.turn_failed(turn, "Cancelled").unwrap();
    // What the engine does on Esc or its backstop, when the handler did not report it kept.
    store.failed(dictation, "Cancelled").unwrap();
    assert!(
        store.items().unwrap().is_empty(),
        "no Retry item in History"
    );
    assert!(store.failed_with_audio(None, 50).unwrap().is_empty());
    let turns = store.turns(thread).unwrap();
    assert_eq!(turns[0].question, "Tell me a story");
    assert!(turns[0].has_audio);
}

/// Spec 271, AC-10 (R-20; review of PR 348): with Keep chats off, threads asked on the Chat page
/// go too: an earlier one when the next is asked, the open one when the page lets go of it.
#[test]
fn keep_chats_off_keeps_no_page_thread() {
    let dir = temp_dir("keep-off-page");
    let (mut store, _) = open_store(
        &dir,
        history(true, Retention::Days(30), 1024),
        chats(false, Retention::Days(30)),
    );
    let (first, t1) = store.ask(None, "Typed first?", None).unwrap();
    store.answered(t1, "One.", None).unwrap();
    let (second, t2) = store.ask(None, "Typed second?", None).unwrap();
    store.answered(t2, "Two.", None).unwrap();
    assert!(
        store.turns(first).unwrap().is_empty(),
        "the earlier thread went"
    );
    assert_eq!(
        store.turns(second).unwrap().len(),
        1,
        "the open one stays while open"
    );
    store.card_closed(second).unwrap();
    assert!(store.threads(None, 50).unwrap().is_empty());
}

/// Spec 391, AC-13 (R-29), review of PR 398: with Keep chats off, "Open in Chat" hands the
/// answer's thread to Home rather than closing it. A question still being answered keeps going
/// into the thread, the cleanup leaves it, Chat can ask in it, and it goes only when Chat lets
/// go of it (R-20).
#[test]
fn keep_chats_off_keeps_a_thread_opened_in_chat_until_chat_lets_go() {
    let dir = temp_dir("keep-off-open-in-chat");
    let (mut store, _) = open_store(
        &dir,
        history(true, Retention::Days(30), 1024),
        chats(false, Retention::Days(30)),
    );
    let (thread, turn) = store.ask(None, "Capital of Peru?", None).unwrap();
    // ⌘O while it streams: the card leaves the screen, its thread is not closed.
    store.cleanup().unwrap();
    store.answered(turn, "Lima.", None).unwrap();
    assert_eq!(
        store.turns(thread).unwrap().len(),
        1,
        "Home shows the answer"
    );
    let (again, follow_up) = store.ask(Some(thread), "And of Chile?", None).unwrap();
    assert_eq!(again, thread, "Chat continues the same thread");
    store.answered(follow_up, "Santiago.", None).unwrap();
    store.cleanup().unwrap();
    assert_eq!(store.turns(thread).unwrap().len(), 2);
    // Chat lets go of it (another thread, or the page closed): with Keep chats off it goes.
    store.card_closed(thread).unwrap();
    assert!(store.threads(None, 50).unwrap().is_empty());
}

// --- Spec 381 slice 5: mail threads in Chat ----------------------------------------------------

fn alex() -> hyperme_platform::history::MailRef {
    hyperme_platform::history::MailRef {
        account: "google:personal".to_owned(),
        thread: "t-1042".to_owned(),
    }
}

/// Spec 381 AC-14, R-22: a summary's thread is tied to its mail thread and titled with the
/// sender and subject; the list says it is a mail thread, and other threads are not.
#[test]
fn spec381_a_summary_thread_carries_its_mail_ref_and_title() {
    let dir = temp_dir("mail-ref");
    let (mut store, _) = open_store(
        &dir,
        history(true, Retention::Days(30), 1024),
        chats(true, Retention::Days(30)),
    );
    let (plain, _) = store.ask(None, "Capital of Peru?", None).unwrap();
    let (mail, turn) = store
        .ask(None, "summarize the mail from Alex", None)
        .unwrap();
    store
        .tie_mail(mail, &alex(), "Alex Rivera · Invoice 1042")
        .unwrap();
    store
        .answered(turn, "Alex asks for the payment date.", None)
        .unwrap();

    assert_eq!(store.mail_ref(mail).unwrap(), Some(alex()));
    assert_eq!(store.mail_ref(plain).unwrap(), None);
    let threads = store.threads(None, 50).unwrap();
    let row = threads.iter().find(|t| t.id == mail).unwrap();
    assert_eq!(row.title.as_deref(), Some("Alex Rivera · Invoice 1042"));
    assert!(row.mail);
    let other = threads.iter().find(|t| t.id == plain).unwrap();
    assert_eq!(other.title, None);
    assert!(!other.mail);
}

/// Spec 381 AC-16, R-31: a mail thread is gone 14 days after its summary, follow-ups or not,
/// while another thread stays for Chat's own 30 days; Chat's sweep does it.
#[test]
fn spec381_a_mail_thread_goes_after_14_days_and_others_stay() {
    let dir = temp_dir("mail-14-days");
    let (mut store, clock) = open_store(
        &dir,
        history(true, Retention::Days(30), 1024),
        chats(true, Retention::Days(30)),
    );
    let (plain, plain_turn) = store.ask(None, "Capital of Peru?", None).unwrap();
    store.answered(plain_turn, "Lima.", None).unwrap();
    let (mail, turn) = store
        .ask(None, "summarize the mail from Alex", None)
        .unwrap();
    store
        .tie_mail(mail, &alex(), "Alex Rivera · Invoice 1042")
        .unwrap();
    store.answered(turn, "A summary.", None).unwrap();

    // Thirteen days on, a follow-up: the mail thread's clock does not restart.
    clock.fetch_add(13 * DAY_MS, Ordering::SeqCst);
    let (_, follow) = store.ask(Some(mail), "What date?", None).unwrap();
    store.answered(follow, "Friday.", None).unwrap();
    assert_eq!(store.threads(None, 50).unwrap().len(), 2);

    clock.fetch_add(DAY_MS + 1, Ordering::SeqCst);
    store.cleanup().unwrap();
    let left: Vec<i64> = store
        .threads(None, 50)
        .unwrap()
        .iter()
        .map(|t| t.id)
        .collect();
    assert_eq!(left, vec![plain]);
    assert!(store.turns(mail).unwrap().is_empty());
}

/// Spec 381 R-31: with Chat's own days shorter than 14, those apply to mail threads too.
#[test]
fn spec381_chats_shorter_days_apply_to_mail_threads() {
    let dir = temp_dir("mail-shorter");
    let (mut store, clock) = open_store(
        &dir,
        history(true, Retention::Days(30), 1024),
        chats(true, Retention::Days(7)),
    );
    let (mail, turn) = store
        .ask(None, "summarize the mail from Alex", None)
        .unwrap();
    store
        .tie_mail(mail, &alex(), "Alex Rivera · Invoice 1042")
        .unwrap();
    store.answered(turn, "A summary.", None).unwrap();
    clock.fetch_add(8 * DAY_MS, Ordering::SeqCst);
    store.cleanup().unwrap();
    assert!(store.threads(None, 50).unwrap().is_empty());
}

/// Spec 381 AC-16, R-31: disconnecting an account deletes at once its mail threads, and only
/// those: another account's and plain threads stay.
#[test]
fn spec381_disconnect_deletes_that_accounts_mail_threads() {
    let dir = temp_dir("mail-disconnect");
    let (mut store, _) = open_store(
        &dir,
        history(true, Retention::Days(30), 1024),
        chats(true, Retention::Days(30)),
    );
    let (plain, _) = store.ask(None, "Capital of Peru?", None).unwrap();
    let (mine, _) = store
        .ask(None, "summarize the mail from Alex", None)
        .unwrap();
    store
        .tie_mail(mine, &alex(), "Alex Rivera · Invoice 1042")
        .unwrap();
    let (work, _) = store
        .ask(None, "summarize the mail from Sam", None)
        .unwrap();
    let other = hyperme_platform::history::MailRef {
        account: "google:work".to_owned(),
        thread: "t-7".to_owned(),
    };
    store.tie_mail(work, &other, "Sam · Offsite").unwrap();

    // Spec 922 R-22 (review of PR 1413): the agent's chats that read the account go too, and one
    // whose accounts cannot be told; one that read only another account, or nothing, stays.
    let mut agents = |sources: &[&str]| {
        let (thread, _) = store.ask(None, "When was my last lunch?", None).unwrap();
        store.mark_agent(thread).unwrap();
        for source in sources {
            store.read_from(thread, source, false).unwrap();
        }
        thread
    };
    agents(&["google:work", "google:personal"]);
    // AC-17a (R-19): one that used a to-do of the account goes as well, one of another account's stays.
    let its_todo = agents(&["#todos", "#todos:google:personal"]);
    let other_account = agents(&["google:work", "#todos", "#todos:google:work"]);
    let read_nothing = agents(&[]);
    let unknown = agents(&["google:work"]);
    rusqlite::Connection::open(dir.join("history.sqlite3"))
        .unwrap()
        .execute(
            "UPDATE chat_threads SET sources = 'not a list' WHERE id = ?1",
            [unknown],
        )
        .unwrap();

    store.delete_account_threads("google:personal").unwrap();
    let mut left: Vec<i64> = store
        .threads(None, 50)
        .unwrap()
        .iter()
        .map(|t| t.id)
        .collect();
    left.sort_unstable();
    assert_eq!(left, vec![plain, work, other_account, read_nothing]);
    assert!(store.turns(its_todo).unwrap().is_empty());
}

/// Spec 381 R-24a: with Keep chats off, a mail thread lives only while its card is open, as
/// any thread does.
#[test]
fn spec381_keep_chats_off_keeps_no_mail_thread_after_the_card() {
    let dir = temp_dir("mail-keep-off");
    let (mut store, _) = open_store(
        &dir,
        history(true, Retention::Days(30), 1024),
        chats(false, Retention::Days(30)),
    );
    let (mail, turn) = store
        .ask(None, "summarize the mail from Alex", None)
        .unwrap();
    store
        .tie_mail(mail, &alex(), "Alex Rivera · Invoice 1042")
        .unwrap();
    store.answered(turn, "A summary.", None).unwrap();
    let (_, follow) = store.ask(Some(mail), "What date?", None).unwrap();
    store.answered(follow, "Friday.", None).unwrap();
    assert_eq!(
        store.turns(mail).unwrap().len(),
        2,
        "follow-ups work while open"
    );
    store.card_closed(mail).unwrap();
    assert!(store.threads(None, 50).unwrap().is_empty());
    assert_eq!(store.mail_ref(mail).unwrap(), None);
}

/// Spec 381 R-24: after ↵ or Esc on a draft card, the thread keeps a line, never the draft.
#[test]
fn spec381_a_draft_note_is_a_turn_without_the_draft() {
    let dir = temp_dir("mail-draft-note");
    let (mut store, _) = open_store(
        &dir,
        history(true, Retention::Days(30), 1024),
        chats(true, Retention::Days(30)),
    );
    let (mail, turn) = store
        .ask(None, "summarize the mail from Alex", None)
        .unwrap();
    store
        .tie_mail(mail, &alex(), "Alex Rivera · Invoice 1042")
        .unwrap();
    store.answered(turn, "A summary.", None).unwrap();
    store
        .ask_answered(Some(mail), "draft a response", None, "Draft saved in Gmail")
        .unwrap();
    let turns = store.turns(mail).unwrap();
    assert_eq!(turns.len(), 2);
    assert_eq!(turns[1].answer.as_deref(), Some("Draft saved in Gmail"));
    assert_eq!(turns[1].state, TurnState::Answered);
}

/// Spec 922, R-22, R-25: the agent's thread is clean until something is about to be read in it,
/// then private, with each account once; a new question in it changes nothing, and all of it
/// is there after a restart, with the items the answer used.
#[test]
fn the_agents_mark_label_and_sources_are_kept() {
    let dir = temp_dir("agent-mark");
    let settings = || history(true, Retention::Days(30), 500);
    let used = [Used {
        source: "google:personal".to_owned(),
        id: "e1".to_owned(),
        title: "Lunch with Alex".to_owned(),
        when: "Thu 19 Nov, 13:00–14:00".to_owned(),
        starts: "Thu 19 Nov, 13:00".to_owned(),
        page: Some("https://calendar.google.com/calendar/event?eid=e1".to_owned()),
    }];
    let mark = |label, sources: &[&str]| Mark {
        agent: true,
        label,
        sources: Some(sources.iter().map(|s| (*s).to_owned()).collect()),
    };
    let thread = {
        let (mut store, _) = open_store(&dir, settings(), chats(true, Retention::Days(30)));
        let (thread, turn) = store.ask(None, "When was my last lunch?", None).unwrap();
        store.mark_agent(thread).unwrap();
        assert_eq!(store.mark(thread).unwrap(), mark(Label::Clean, &[]));
        for source in ["google:personal", "google:studio", "google:personal"] {
            store.read_from(thread, source, false).unwrap();
        }
        let note = Some("I could not read this calendar: studio.");
        store
            .agent_answered(turn, "On 19 November.", "m", &used, note)
            .unwrap();
        store.ask(Some(thread), "And before?", None).unwrap();
        // Review of PR 1413: a turn of Chat's never takes an answer of the agent's.
        let (_, chats) = store.ask(None, "Capital of Peru?", None).unwrap();
        assert!(store.agent_answered(chats, "No", "m", &[], None).is_err());
        thread
    };
    let (store, _) = open_store(&dir, settings(), chats(true, Retention::Days(30)));
    assert_eq!(
        store.mark(thread).unwrap(),
        mark(Label::Private, &["google:personal", "google:studio"])
    );
    let turns = store.turns(thread).unwrap();
    assert_eq!(turns[0].used, used);
    // HyperMe's own note is kept apart from the answer, which a follow-up sends (R-14).
    assert_eq!(turns[0].answer.as_deref(), Some("On 19 November."));
    assert_eq!(
        turns[0].shown_answer().as_deref(),
        Some("On 19 November.\n\nI could not read this calendar: studio.")
    );
    assert!(turns[1].used.is_empty());
    // Review of PR 1413: HyperMe quit before it was answered, so it no longer waits.
    assert_eq!(turns[1].state, TurnState::Failed);
    assert_eq!(
        turns[1].message.as_deref(),
        Some("HyperMe stopped while answering")
    );
}

/// Spec 922, R-22: a thread from a database made before the mark is not the agent's and counts as
/// private, from accounts not known; nothing can be read into it.
#[test]
fn a_thread_from_before_the_mark_is_private() {
    let dir = temp_dir("agent-before");
    {
        let (mut store, _) = open_store(
            &dir,
            history(true, Retention::Days(30), 500),
            chats(true, Retention::Days(30)),
        );
        store.ask(None, "What is the time in Tokyo?", None).unwrap();
    }
    let db = rusqlite::Connection::open(dir.join("history.sqlite3")).unwrap();
    for (table, column) in [
        ("chat_threads", "agent"),
        ("chat_threads", "label"),
        ("chat_threads", "sources"),
        ("chat_threads", "others"),
        ("chat_threads", "left_words"),
        ("chat_threads", "gave"),
        ("chat_threads", "searches"),
        ("chat_turns", "used"),
        ("chat_turns", "note"),
    ] {
        db.execute_batch(&format!("ALTER TABLE {table} DROP COLUMN {column}"))
            .unwrap();
    }
    drop(db);

    let (mut store, _) = open_store(
        &dir,
        history(true, Retention::Days(30), 500),
        chats(true, Retention::Days(30)),
    );
    let thread = store.threads(None, 10).unwrap()[0].id;
    let before = Mark {
        agent: false,
        label: Label::Private,
        sources: None,
    };
    assert_eq!(store.mark(thread).unwrap(), before);
    assert!(store.read_from(thread, "google:personal", false).is_err());
    assert_eq!(store.stored(thread).unwrap().words, None);
    assert_eq!(store.stored(thread).unwrap().searches, None);
    assert!(store.gave(thread, "google:personal").is_err());
    assert_eq!(store.stored(thread).unwrap().gave, None);
    assert_eq!(store.mark(thread).unwrap(), before);
    assert_eq!(store.turns(thread).unwrap().len(), 1);
}

fn words(words: &[&str]) -> Vec<String> {
    words.iter().map(|word| (*word).to_owned()).collect()
}

/// Spec 922, R-19: the words of its own that a chat has searched for are counted before each search,
/// three at most in its whole life: over follow-ups, an answer asked for again, and a restart.
#[test]
fn the_words_that_left_a_chat_are_kept() {
    let dir = temp_dir("agent-words");
    let open = || {
        open_store(
            &dir,
            history(true, Retention::Days(30), 500),
            chats(true, Retention::Days(30)),
        )
        .0
    };
    let mut store = open();
    let (thread, turn) = store.ask(None, "When was my last lunch?", None).unwrap();
    // Not the agent's yet: nothing may leave.
    assert_eq!(store.stored(thread).unwrap().words, None);
    assert!(!store.reserve_words(thread, &[], &words(&["ana"])).unwrap());
    store.mark_agent(thread).unwrap();
    assert_eq!(store.stored(thread).unwrap().words, Some(vec![]));
    assert!(store.reserve_words(thread, &[], &words(&["ana"])).unwrap());
    store.read_from(thread, "google:personal", false).unwrap();

    // Regenerate asks again and takes the old turn away: the words stay counted.
    store.answered(turn, "On 19 November.", None).unwrap();
    let (_, again) = store
        .ask(Some(thread), "When was my last lunch?", None)
        .unwrap();
    store.delete_turn(turn).unwrap();
    store.turn_failed(again, "Cancelled").unwrap();
    assert_eq!(store.stored(thread).unwrap().words, Some(words(&["ana"])));

    drop(store);
    let mut store = open();
    let saw = words(&["ana"]);
    let more = words(&["prado", "invoice", "march"]);
    assert!(!store.reserve_words(thread, &saw, &more).unwrap(), "four");
    assert!(store.reserve_words(thread, &saw, &more[..2]).unwrap());
    let all = words(&["ana", "prado", "invoice"]);
    assert_eq!(store.stored(thread).unwrap().words, Some(all.clone()));
    assert!(!store.reserve_words(thread, &all, &more[2..]).unwrap());

    // A new chat starts at zero.
    let (other, _) = store.ask(None, "And my dentist?", None).unwrap();
    store.mark_agent(other).unwrap();
    assert_eq!(store.stored(other).unwrap().words, Some(vec![]));
}

/// Spec 922, R-19: two answers of one chat at the same time cannot both count from the same words:
/// the second is told no, and has to look again.
#[test]
fn the_limit_holds_for_two_answers_at_once() {
    let dir = temp_dir("agent-words-twice");
    let (mut store, _) = open_store(
        &dir,
        history(true, Retention::Days(30), 500),
        chats(true, Retention::Days(30)),
    );
    let (thread, _) = store.ask(None, "When was my last lunch?", None).unwrap();
    store.mark_agent(thread).unwrap();
    let (first, second) = (words(&["ana", "prado"]), words(&["marta", "soler"]));
    assert!(store.reserve_words(thread, &[], &first).unwrap());
    assert!(!store.reserve_words(thread, &[], &second[..1]).unwrap());
    assert!(!store.reserve_words(thread, &first, &second).unwrap());
    assert_eq!(store.stored(thread).unwrap().words, Some(first));
}

/// Spec 922, AC-17a (R-19): the searches of a chat are counted with their words before each is sent, ten in
/// its whole life: an answer asked for again and a restart give none back. A number that cannot be told
/// is all of them, and a search with free words needs none of the words to be known.
#[test]
fn the_searches_of_a_chat_are_counted() {
    let dir = temp_dir("agent-searches");
    let open = || {
        open_store(
            &dir,
            history(true, Retention::Days(30), 500),
            chats(true, Retention::Days(30)),
        )
        .0
    };
    let mut store = open();
    let (thread, turn) = store.ask(None, "When was my last lunch?", None).unwrap();
    assert!(!store.reserve_words(thread, &[], &[]).unwrap(), "Chat's");
    store.mark_agent(thread).unwrap();
    assert_eq!(store.stored(thread).unwrap().searches, Some(0));
    let ana = words(&["ana"]);
    assert!(store.reserve_words(thread, &[], &ana).unwrap());
    // Refused for its words, so it is no search.
    assert!(!store.reserve_words(thread, &[], &ana).unwrap());
    assert_eq!(store.stored(thread).unwrap().searches, Some(1));
    let db = rusqlite::Connection::open(dir.join("history.sqlite3")).unwrap();
    let set = |what: &str| {
        let set = format!("UPDATE chat_threads SET {what} WHERE id = ?1");
        db.execute(&set, [thread]).unwrap();
    };
    set("others = NULL, left_words = NULL");
    assert!(store.reserve_words(thread, &[], &[]).unwrap());
    set("others = 1, left_words = '[\"ana\"]'");
    for n in 3..=10 {
        assert!(store.reserve_words(thread, &ana, &[]).unwrap(), "{n}");
    }
    assert_eq!(store.stored(thread).unwrap().words, Some(ana.clone()));

    store.answered(turn, "On 19 November.", None).unwrap();
    store.ask(Some(thread), "And before?", None).unwrap();
    store.delete_turn(turn).unwrap();
    drop(store);
    let mut store = open();
    assert_eq!(store.stored(thread).unwrap().searches, Some(10));
    assert!(!store.reserve_words(thread, &ana, &[]).unwrap());
    let more = words(&["prado"]);
    assert!(!store.reserve_words(thread, &ana, &more).unwrap());

    set("searches = NULL");
    assert_eq!(store.stored(thread).unwrap().searches, None);
    assert!(!store.reserve_words(thread, &ana, &[]).unwrap());
}

/// Spec 922, R-19: what cannot be told counts as spent, as in a chat from before the number.
#[test]
fn words_that_cannot_be_read_count_as_spent() {
    let dir = temp_dir("agent-words-unknown");
    let (mut store, _) = open_store(
        &dir,
        history(true, Retention::Days(30), 500),
        chats(true, Retention::Days(30)),
    );
    let (thread, _) = store.ask(None, "When was my last lunch?", None).unwrap();
    let db = rusqlite::Connection::open(dir.join("history.sqlite3")).unwrap();
    for broken in [
        "others = NULL, left_words = NULL",
        "others = NULL",
        "left_words = NULL",
        "left_words = 'not a list'",
        "others = 2",
    ] {
        store.mark_agent(thread).unwrap();
        db.execute(
            &format!("UPDATE chat_threads SET {broken} WHERE id = ?1"),
            [thread],
        )
        .unwrap();
        assert_eq!(store.stored(thread).unwrap().words, None, "{broken}");
    }
}

/// Spec 922, R-22: a chat goes 14 days after its first read of mail, also when it began long before. A
/// later read does not move that day, and one with no mail starts none. Accounts that are not known stay
/// so.
#[test]
fn a_read_of_mail_starts_the_14_days() {
    let dir = temp_dir("agent-mail-days");
    let (mut store, clock) = open_store(
        &dir,
        history(true, Retention::Days(30), 500),
        chats(true, Retention::Unlimited),
    );
    let agents = |store: &mut SqliteHistory| {
        let (thread, _) = store.ask(None, "What did Lucía say?", None).unwrap();
        store.mark_agent(thread).unwrap();
        thread
    };
    let (mail, own) = (agents(&mut store), agents(&mut store));
    clock.fetch_add(20 * DAY_MS, Ordering::SeqCst);
    store.read_from(mail, "google:work", true).unwrap();
    store.read_from(own, "#todos", false).unwrap();
    clock.fetch_add(13 * DAY_MS, Ordering::SeqCst);
    store.read_from(mail, "google:work", true).unwrap();
    store.read_from(mail, "google:work", false).unwrap();
    store.cleanup().unwrap();
    assert!(store.mark(mail).unwrap().agent, "13 days");
    clock.fetch_add(DAY_MS + 1, Ordering::SeqCst);
    store.cleanup().unwrap();
    assert!(!store.mark(mail).unwrap().agent, "14 days");
    assert!(store.mark(own).unwrap().agent);

    let db = rusqlite::Connection::open(dir.join("history.sqlite3")).unwrap();
    db.execute("UPDATE chat_threads SET sources = NULL", [])
        .unwrap();
    store.read_from(own, "google:work", false).unwrap();
    assert_eq!(store.mark(own).unwrap().sources, None);
}

/// Spec 922, AC-17a (R-19): the accounts that gave text in a chat, each once, over a restart. A list that
/// is not known never becomes known again, and a chat that is gone takes none.
#[test]
fn the_accounts_that_gave_text_are_kept() {
    let dir = temp_dir("agent-gave");
    let open = || {
        open_store(
            &dir,
            history(true, Retention::Days(30), 500),
            chats(true, Retention::Days(30)),
        )
        .0
    };
    let mut store = open();
    let (thread, _) = store.ask(None, "When was my last lunch?", None).unwrap();
    store.mark_agent(thread).unwrap();
    assert_eq!(store.stored(thread).unwrap().gave, Some(vec![]));
    for source in ["google:work", "google:personal", "google:work"] {
        store.gave(thread, source).unwrap();
    }
    drop(store);
    let mut store = open();
    let both = words(&["google:work", "google:personal"]);
    assert_eq!(store.stored(thread).unwrap().gave, Some(both));

    let db = rusqlite::Connection::open(dir.join("history.sqlite3")).unwrap();
    for unknown in ["NULL", "'not a list'"] {
        let set = format!("UPDATE chat_threads SET gave = {unknown} WHERE id = ?1");
        db.execute(&set, [thread]).unwrap();
        store.gave(thread, "google:personal").unwrap();
        assert_eq!(store.stored(thread).unwrap().gave, None, "{unknown}");
    }
    store.delete_thread(thread).unwrap();
    assert!(store.gave(thread, "google:personal").is_err());
}

/// Spec 922, R-19: the questions of a chat, those of failed and cancelled answers too, since their
/// searches may have left.
#[test]
fn every_question_of_a_chat_is_told() {
    let dir = temp_dir("agent-questions");
    let (mut store, _) = open_store(
        &dir,
        history(true, Retention::Days(30), 500),
        chats(true, Retention::Days(30)),
    );
    let (thread, first) = store.ask(None, "one", None).unwrap();
    store.answered(first, "1", None).unwrap();
    let (_, second) = store.ask(Some(thread), "two", None).unwrap();
    store.turn_failed(second, "Cancelled").unwrap();
    store.ask(Some(thread), "three", None).unwrap();
    store.ask(None, "another chat", None).unwrap();
    assert_eq!(store.questions(thread).unwrap(), ["one", "two", "three"]);
}

/// Spec 922, R-19, R-22: a sign-in under a label may be of another account, so the agent's chats that
/// read that label can be read and not gone on with. A new chat can, and so can one of another
/// account. Another account's disconnect leaves them; their own deletes them.
#[test]
fn a_new_sign_in_closes_its_chats() {
    let dir = temp_dir("agent-signed-in-again");
    let (mut store, _) = open_store(
        &dir,
        history(true, Retention::Days(30), 500),
        chats(true, Retention::Days(30)),
    );
    let mut agents = |sources: &[&str]| {
        let (thread, _) = store.ask(None, "When was my last lunch?", None).unwrap();
        store.mark_agent(thread).unwrap();
        for source in sources {
            store.read_from(thread, source, false).unwrap();
        }
        thread
    };
    let read_it = agents(&["google:personal", "google:work"]);
    let read_another = agents(&["google:personal"]);
    let new = agents(&[]);
    let broken = agents(&["google:work"]);
    rusqlite::Connection::open(dir.join("history.sqlite3"))
        .unwrap()
        .execute(
            "UPDATE chat_threads SET sources = 'not a list' WHERE id = ?1",
            [broken],
        )
        .unwrap();

    // Signed in twice more: the entry is there once.
    store.signed_in_again("google:work").unwrap();
    store.signed_in_again("google:work").unwrap();
    let sources = store.mark(read_it).unwrap().sources.unwrap();
    assert_eq!(
        sources,
        ["google:personal", "google:work", "google:work#earlier"]
    );
    // An answer that was under way when he signed in reads nothing more, of any account.
    for source in ["google:work", "google:personal"] {
        assert!(store.read_from(read_it, source, false).is_err());
    }
    assert_eq!(store.mark(read_it).unwrap().sources.unwrap(), sources);
    store.read_from(read_another, "google:work", false).unwrap();
    let in_use = ["google:personal", "google:work"];
    for (thread, goes_on) in [
        (read_it, false),
        (read_another, true),
        (new, true),
        (broken, false),
    ] {
        let mark = store.mark(thread).unwrap();
        assert_eq!(mark.read_only_from(in_use), goes_on, "{:?}", mark.sources);
    }

    store.delete_account_threads("google:studio").unwrap();
    assert!(store.mark(read_it).unwrap().agent, "it stays");
    store.delete_account_threads("google:work").unwrap();
    assert!(!store.mark(read_it).unwrap().agent, "it goes");
    assert!(store.mark(new).unwrap().agent);
}

/// An agent's chat, with its card on screen, whose turn prepared a change.
fn prepared(store: &mut SqliteHistory, thread: Option<i64>) -> (i64, i64) {
    let (chat, turn) = store.ask(thread, "Remind me the day before", None).unwrap();
    if thread.is_none() {
        store.mark_agent(chat).unwrap();
    }
    store
        .agent_answered(turn, "I prepared this", "m", &[], None)
        .unwrap();
    (chat, turn)
}

/// Spec 922, R-22: with Keep chats off, a chat with a card to answer outlives its answer card and the
/// cleanup of the next answer; it goes when the last of its cards ends.
#[test]
fn a_held_chat_is_not_cleaned() {
    let dir = temp_dir("held");
    let (mut store, _) = open_store(
        &dir,
        history(true, Retention::Days(3), 1024),
        chats(false, Retention::Days(30)),
    );
    let (chat, turn) = prepared(&mut store, None);
    let first = store.hold_chat(chat, turn).unwrap().unwrap();
    let (_, turn) = prepared(&mut store, Some(chat));
    let second = store.hold_chat(chat, turn).unwrap().unwrap();
    store.card_closed(chat).unwrap();
    // Another answer cleans up.
    let (other, turn) = store.ask(None, "How far is the moon?", None).unwrap();
    store.answered(turn, "Far.", None).unwrap();
    assert_eq!(store.turns(chat).unwrap().len(), 2);

    store.say_ended(first, "It was added.").unwrap();
    assert_eq!(
        store.turns(chat).unwrap()[0].answer.as_deref(),
        Some("It was added.")
    );
    store.let_go(first, "You undid it.").unwrap();
    assert_eq!(store.turns(chat).unwrap().len(), 2, "one card is left");
    store.let_go(second, "It was added.").unwrap();
    assert!(store.turns(chat).unwrap().is_empty());
    assert_eq!(store.turns(other).unwrap().len(), 1, "its card is open");

    // Its answer card still open, the chat goes with that card.
    let (chat, turn) = prepared(&mut store, None);
    let hold = store.hold_chat(chat, turn).unwrap().unwrap();
    store.let_go(hold, "It was added.").unwrap();
    assert_eq!(store.turns(chat).unwrap().len(), 1);
    store.card_closed(chat).unwrap();
    assert!(store.turns(chat).unwrap().is_empty());

    // How it ended cannot be written: that is told, and the chat goes all the same.
    let (chat, turn) = prepared(&mut store, None);
    let hold = store.hold_chat(chat, turn).unwrap().unwrap();
    store.card_closed(chat).unwrap();
    let db = rusqlite::Connection::open(dir.join("history.sqlite3")).unwrap();
    db.execute_batch(
        "CREATE TRIGGER full BEFORE UPDATE ON chat_turns BEGIN SELECT RAISE(ABORT, 'full'); END",
    )
    .unwrap();
    assert!(store.let_go(hold, "It was added.").is_err());
    assert!(store.turns(chat).unwrap().is_empty());
}

/// Spec 922 AC-24 (slice 7, decision 10): Regenerate took the turn while its event was being added, so the
/// note that it may be there goes under the newest answer, once, after what that one notes. While the turn
/// is there it says so itself, and nothing is noted.
#[test]
fn an_ending_whose_turn_is_gone_is_noted_on_the_newest() {
    let dir = temp_dir("held-regenerated");
    let (mut store, _) = open_store(
        &dir,
        history(true, Retention::Days(3), 1024),
        chats(true, Retention::Days(30)),
    );
    let (chat, old) = prepared(&mut store, None);
    let hold = store.hold_chat(chat, old).unwrap().unwrap();
    let (_, new) = store.ask(Some(chat), "Again", None).unwrap();
    store
        .agent_answered(new, "In October.", "m", &[], Some("Mail is off."))
        .unwrap();
    let maybe = "It may be there.";
    store.note_ended(hold, maybe).unwrap();
    let notes = |store: &SqliteHistory| -> Vec<Option<String>> {
        let turns = store.turns(chat).unwrap();
        turns.into_iter().map(|turn| turn.note).collect()
    };
    assert_eq!(notes(&store), [None, Some("Mail is off.".to_owned())]);

    store.delete_turn(old).unwrap();
    store.note_ended(hold, maybe).unwrap();
    store.note_ended(hold, maybe).unwrap();
    let both = "Mail is off.\n\nIt may be there.";
    assert_eq!(notes(&store), [Some(both.to_owned())]);
}

/// Spec 922, R-22: a chat the user deletes goes at once, and how its card ended is written nowhere, not in
/// a new chat that took its number either. A turn that is gone, or not the agent's, is not held.
#[test]
fn a_deleted_chat_gets_no_ending() {
    let dir = temp_dir("held-deleted");
    let (mut store, _) = open_store(
        &dir,
        history(true, Retention::Days(3), 1024),
        chats(true, Retention::Days(30)),
    );
    let (chat, turn) = prepared(&mut store, None);
    let old = store.hold_chat(chat, turn).unwrap().unwrap();
    assert!(store.still_holds(old));
    store.delete_thread(chat).unwrap();
    assert!(!store.still_holds(old));
    assert_eq!(store.hold_chat(chat, turn).unwrap(), None);

    let again = prepared(&mut store, None);
    assert_ne!(again, (chat, turn));
    let (chat, turn) = again;
    let new = store.hold_chat(chat, turn).unwrap().unwrap();
    assert!(!store.still_holds(old));
    store.say_ended(old, "It was added.").unwrap();
    store.let_go(old, "It was added.").unwrap();
    assert!(store.still_holds(new), "the new chat's card still waits");
    assert_eq!(
        store.turns(chat).unwrap()[0].answer.as_deref(),
        Some("I prepared this")
    );

    let (chats, turn) = store.ask(None, "Capital of Peru?", None).unwrap();
    store.answered(turn, "Lima.", None).unwrap();
    assert_eq!(store.hold_chat(chats, turn).unwrap(), None);
}
