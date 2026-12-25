//! Spec 381 slice 3: mail waiting for you, newest first (the sorting hook), the three-part
//! morning card, the rows that fit the screen, and the link Reply opens. Pure functions over
//! invented data: no model, no network, no MCP call. Tests cite `specs/381-mail-triage/spec.md`.

use hyperme_core::brief::{
    self, MailLine, MailSource, MirrorRef, MorningCard, Now, Part, Sources, fit_rows, morning,
};
use hyperme_core::mail::thread_link;
use hyperme_core::people::Mailbox;
use hyperme_core::sync::{self, MailMeta, MailStore, MemoryMail};
use hyperme_core::tasks::{DayRules, Source, Task, TaskId};
use time::{Date, Duration, Month, PrimitiveDateTime, Time, UtcDateTime};

fn day(d: u8) -> Date {
    Date::from_calendar_date(2026, Month::December, d).unwrap()
}
const TUE: u8 = 1;
const WED: u8 = 2;

fn now_utc() -> UtcDateTime {
    UtcDateTime::new(day(WED), Time::from_hms(9, 0, 0).unwrap())
}

fn meta(id: &str, hours_ago: i64, to_answer: bool) -> MailMeta {
    MailMeta {
        account: "google:work".to_owned(),
        id: id.to_owned(),
        subject: format!("Subject {id}"),
        sender: Mailbox::parse(&format!("Sender {id} <{id}@example.test>")),
        snippet: format!("Preview {id}"),
        received_at: now_utc() - Duration::hours(hours_ago),
        labels: vec!["INBOX".to_owned()],
        to_answer,
    }
}

/// AC-2, R-3, R-6: the one ordering function puts threads newest first by the last message's
/// date, and nothing else decides the order.
#[test]
fn order_waiting_is_newest_first() {
    let threads = vec![meta("b", 5, true), meta("a", 1, true), meta("c", 30, true)];
    let ordered: Vec<&str> = sync::order_waiting(&threads)
        .iter()
        .map(|t| t.id.as_str())
        .collect();
    assert_eq!(ordered, vec!["a", "b", "c"]);
}

/// R-3, spec 97 R-26: waiting for you is the threads to answer from the last 7 days, newest
/// first, from the cache only; the morning card's count is their number.
#[test]
fn waiting_for_you_is_the_threads_to_answer_of_the_week() {
    let store = MemoryMail::default();
    store
        .upsert(&[
            meta("old", 24 * 8, true),
            meta("answered", 2, false),
            meta("late", 20, true),
            meta("early", 3, true),
        ])
        .unwrap();
    let waiting = sync::waiting(&store, &[], now_utc()).unwrap();
    let ids: Vec<&str> = waiting.iter().map(|t| t.id.as_str()).collect();
    assert_eq!(ids, vec!["early", "late"]);
    assert_eq!(sync::threads_to_answer(&store, &[], now_utc()).unwrap(), 2);
}

fn ms(at: UtcDateTime) -> i64 {
    (at - UtcDateTime::UNIX_EPOCH).whole_milliseconds() as i64
}

fn closed(account: &str, thread: &str, at: UtcDateTime) -> sync::ClosedReply {
    sync::ClosedReply {
        account: account.to_owned(),
        thread: thread.to_owned(),
        closed_at: ms(at),
    }
}

fn ids(store: &MemoryMail, closed: &[sync::ClosedReply]) -> Vec<String> {
    sync::waiting(store, closed, now_utc())
        .unwrap()
        .into_iter()
        .map(|t| t.id)
        .collect()
}

/// Issue #697, AC-1: a thread whose Reply to-do was closed in HyperMe after its last message
/// leaves waiting for you and its count, though the cache still has it to answer.
#[test]
fn a_thread_closed_in_hyperme_leaves_waiting() {
    let store = MemoryMail::default();
    store
        .upsert(&[meta("closed", 3, true), meta("open", 2, true)])
        .unwrap();
    let gone = [closed(
        "google:work",
        "closed",
        now_utc() - Duration::hours(1),
    )];
    assert_eq!(ids(&store, &gone), vec!["open"]);
    assert_eq!(
        sync::threads_to_answer(&store, &gone, now_utc()).unwrap(),
        1
    );
}

/// Issue #697, AC-2: a message newer than the close brings the thread back, as #621 reopens its
/// to-do.
#[test]
fn a_message_after_the_close_brings_the_thread_back() {
    let store = MemoryMail::default();
    store.upsert(&[meta("again", 1, true)]).unwrap();
    let gone = [closed(
        "google:work",
        "again",
        now_utc() - Duration::hours(2),
    )];
    assert_eq!(ids(&store, &gone), vec!["again"]);
    assert_eq!(
        sync::threads_to_answer(&store, &gone, now_utc()).unwrap(),
        1
    );
}

/// Issue #697, AC-1, AC-2: a last message at exactly the close time is not newer, so the thread
/// stays hidden, as `reopen_arrived` keeps the to-do closed at that time.
#[test]
fn a_message_at_the_close_time_stays_hidden() {
    let store = MemoryMail::default();
    store.upsert(&[meta("same", 2, true)]).unwrap();
    let gone = [closed(
        "google:work",
        "same",
        now_utc() - Duration::hours(2),
    )];
    assert!(ids(&store, &gone).is_empty());
}

/// Issue #697, AC-5: the same thread id closed in another account hides nothing here.
#[test]
fn a_close_in_another_account_hides_nothing() {
    let store = MemoryMail::default();
    store.upsert(&[meta("shared", 3, true)]).unwrap();
    let gone = [closed("google:home", "shared", now_utc())];
    assert_eq!(ids(&store, &gone), vec!["shared"]);
}

/// AC-4, R-7: to-dos drop first, then mail items, never below three of each; fewer rows than
/// three are kept as they are.
#[test]
fn rows_fit_the_room_dropping_todos_first_never_below_three() {
    // Room for everything: six to-dos and five mail items.
    assert_eq!(fit_rows(9, 8, 1000.0, 32.0, 44.0), (6, 5));
    // Room for 5 to-dos and 5 mail items: one to-do goes.
    assert_eq!(fit_rows(9, 8, 5.0 * 32.0 + 5.0 * 44.0, 32.0, 44.0), (5, 5));
    // Room for 3 + 4: to-dos down to three, then one mail item.
    assert_eq!(fit_rows(9, 8, 3.0 * 32.0 + 4.0 * 44.0, 32.0, 44.0), (3, 4));
    // No room at all: three of each still.
    assert_eq!(fit_rows(9, 8, 0.0, 32.0, 44.0), (3, 3));
    // Fewer than three exist: all of them.
    assert_eq!(fit_rows(2, 1, 0.0, 32.0, 44.0), (2, 1));
}

/// AC-3, R-5: Reply opens that one thread in Gmail; with the account's address known, the
/// account is chosen with `authuser` (encoded); without it, the preset's link as it is.
#[test]
fn the_reply_link_names_the_thread_and_the_account() {
    let template = "https://mail.google.com/mail/#all/{id}";
    assert_eq!(
        thread_link(template, "18c2f0a1b2", Some("ana.lopez+work@example.test")).as_deref(),
        Some(
            "https://mail.google.com/mail/?authuser=ana.lopez%2Bwork%40example.test#all/18c2f0a1b2"
        )
    );
    assert_eq!(
        thread_link(template, "18c2f0a1b2", None).as_deref(),
        Some("https://mail.google.com/mail/#all/18c2f0a1b2")
    );
    // An id that is not a plain id cannot reshape the link.
    assert_eq!(
        thread_link(template, "x/../?a=b#c", None).as_deref(),
        Some("https://mail.google.com/mail/#all/x%2F..%2F%3Fa%3Db%23c")
    );
    // Only web links.
    assert_eq!(thread_link("file:///etc/{id}", "t1", None), None);
}

// ---- The morning card ----

const BEGAN: i64 = 10_000_000;

fn now() -> Now {
    Now {
        today: day(WED),
        day_began_ms: BEGAN,
        now_ms: BEGAN,
        rules: DayRules::default(),
        morning_shown_ms: Some(BEGAN + 1),
        today_seen_ms: None,
    }
}

fn planned(id: TaskId, title: &str) -> Task {
    let mut t = Task::new(id, title, id, day(TUE));
    t.day = Some(day(WED));
    t
}

fn reply_task(id: TaskId, thread: &str) -> Task {
    let mut t = planned(id, &format!("Reply: Subject {thread}"));
    t.source = Source::Mirror {
        name: "gmail".to_owned(),
        account: Some("google:work".to_owned()),
        reference: thread.to_owned(),
        url: Some(format!("https://mail.google.com/mail/#all/{thread}")),
        untrusted: true,
    };
    t
}

fn line(m: &MailMeta) -> MailLine {
    MailLine {
        account: m.account.clone(),
        thread: m.id.clone(),
        sender: m.sender.name.clone().unwrap_or_default(),
        subject: m.subject.clone(),
        preview: m.snippet.clone(),
        at: PrimitiveDateTime::new(m.received_at.date(), m.received_at.time()),
        link: Some(format!("https://mail.google.com/mail/#all/{}", m.id)),
    }
}

fn sources(mail: Option<MailSource>) -> Sources {
    Sources {
        meetings: Part::Ready(vec![]),
        mail_to_answer: Part::Ready(8),
        proposals: 0,
        yesterday: None,
        mail,
        mail_off: false,
        alerting: vec![],
    }
}

fn eight_threads() -> Vec<MailLine> {
    let threads: Vec<MailMeta> = (0..8)
        .map(|i| meta(&format!("t{i}"), [5, 1, 30, 2, 50, 7, 3, 9][i], true))
        .collect();
    sync::order_waiting(&threads)
        .into_iter()
        .map(line)
        .collect()
}

fn store_snapshot() -> Vec<Task> {
    let mut snapshot: Vec<Task> = (1..=9).map(|i| planned(i, &format!("To-do {i}"))).collect();
    // Three blocked tasks.
    for i in 10..=12 {
        let mut t = planned(i, &format!("Blocked {i}"));
        t.blocked_by = vec![1];
        snapshot.push(t);
    }
    snapshot.push(reply_task(20, "t1"));
    snapshot.push(reply_task(21, "t3"));
    snapshot
}

/// AC-1, R-1: with no mail source the card is 0.2's: five to-dos, Reply tasks among them as
/// before, no mail part.
#[test]
fn without_a_mail_source_the_card_is_0_2s() {
    let card = morning(&store_snapshot(), &now(), &sources(None));
    assert_eq!(card.top.len(), brief::MORNING_TOP);
    assert_eq!(card.more, 11 - brief::MORNING_TOP);
    assert_eq!(card.mail, None);
    assert_eq!(card.mail_to_answer, Part::Ready(8));
}

/// AC-4, AC-2, R-7: with a mail source, up to six to-dos then the rest counted, no Reply task
/// among them, and the mail part holding every thread waiting, newest first, each with its
/// sender, subject, preview and time; within 150 ms from local data.
#[test]
fn the_three_part_card_with_the_switch_on() {
    let started = std::time::Instant::now();
    let mail = MailSource {
        waiting: Part::Ready(eight_threads()),
        mirrors: vec!["gmail".to_owned()],
    };
    let card: MorningCard = morning(&store_snapshot(), &now(), &sources(Some(mail)));
    assert!(started.elapsed().as_millis() < 150);
    let titles: Vec<&str> = card.top.iter().map(|l| l.title.as_str()).collect();
    assert_eq!(titles.len(), brief::MORNING_TODOS);
    assert!(
        titles.iter().all(|t| !t.starts_with("Reply:")),
        "{titles:?}"
    );
    assert_eq!(
        card.more,
        9 - brief::MORNING_TODOS,
        "Reply tasks are not counted as to-dos"
    );
    assert_eq!(card.waiting_on, 3);
    let Some(Part::Ready(items)) = &card.mail else {
        panic!("the mail part should be ready");
    };
    let ids: Vec<&str> = items.iter().map(|m| m.thread.as_str()).collect();
    assert_eq!(ids, vec!["t1", "t3", "t6", "t0", "t5", "t7", "t2", "t4"]);
    assert_eq!(items[0].sender, "Sender t1");
    assert_eq!(items[0].subject, "Subject t1");
    assert_eq!(items[0].preview, "Preview t1");
}

/// R-8: while the mail pull runs, the mail part is pending ("Updating…").
#[test]
fn the_mail_part_is_pending_while_the_pull_runs() {
    let mail = MailSource {
        waiting: Part::Pending,
        mirrors: vec!["gmail".to_owned()],
    };
    let card = morning(&store_snapshot(), &now(), &sources(Some(mail)));
    assert_eq!(card.mail, Some(Part::Pending));
}

/// R-9: Today's lines carry their mirror, so the app can give Reply tasks their button.
#[test]
fn today_lines_carry_their_mirror() {
    let view = brief::today(&store_snapshot(), &now());
    let reply = view.lines.iter().find(|l| l.id == 20).unwrap();
    assert_eq!(
        reply.mirror,
        Some(MirrorRef {
            name: "gmail".to_owned(),
            account: Some("google:work".to_owned()),
            reference: "t1".to_owned(),
            url: Some("https://mail.google.com/mail/#all/t1".to_owned()),
        })
    );
    assert_eq!(view.lines.iter().find(|l| l.id == 1).unwrap().mirror, None);
}

/// Review of PR 451, R-7: a Reply task whose thread the mail part does not list (older than the
/// week, or the pull still running) stays among the to-dos, so it shows somewhere; only those the
/// mail part lists are taken out.
#[test]
fn only_reply_tasks_the_mail_part_lists_leave_the_to_dos() {
    let mut snapshot: Vec<Task> = (1..=2).map(|i| planned(i, &format!("To-do {i}"))).collect();
    snapshot.push(reply_task(20, "t1"));
    snapshot.push(reply_task(22, "t-older"));
    let mail = MailSource {
        waiting: Part::Ready(eight_threads()),
        mirrors: vec!["gmail".to_owned()],
    };
    let card = morning(&snapshot, &now(), &sources(Some(mail)));
    let titles: Vec<&str> = card.top.iter().map(|l| l.title.as_str()).collect();
    assert!(titles.contains(&"Reply: Subject t-older"), "{titles:?}");
    assert!(!titles.contains(&"Reply: Subject t1"), "{titles:?}");

    // The same thread id in another account is another thread.
    let mut other = reply_task(23, "t3");
    other.source = Source::Mirror {
        name: "gmail".to_owned(),
        account: Some("google:personal".to_owned()),
        reference: "t3".to_owned(),
        url: None,
        untrusted: true,
    };
    let mail = MailSource {
        waiting: Part::Ready(eight_threads()),
        mirrors: vec!["gmail".to_owned()],
    };
    let card = morning(&[other], &now(), &sources(Some(mail)));
    assert_eq!(card.top.len(), 1);

    // While the pull runs the mail part lists nothing, so every Reply task stays a to-do.
    let pending = MailSource {
        waiting: Part::Pending,
        mirrors: vec!["gmail".to_owned()],
    };
    let card = morning(&snapshot, &now(), &sources(Some(pending)));
    assert_eq!(card.top.len(), 4);
}
