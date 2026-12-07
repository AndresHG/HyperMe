//! The mark on Hyper when something waits (spec 391, slice 5; R-12, R-13, R-31, D-16): reads
//! what waits from the stores the sheet already reads, keeps what the owner has seen
//! ([`Mark`]), and sends the native bubble the single most urgent kind and the ring, only when
//! they change. Home's sidebar dot shows the same mark (AC-12, issue 536).
//!
//! Nothing polls: [`refresh`] runs when something that waits may have changed (Today's tasks,
//! Today's new items, a connector's state, the dictionary's suggestions, a card that rose on its
//! own and went unanswered), and [`look`] when the owner looks at Today or Waiting.

use std::sync::Mutex;

use hyperme_core::sheet::{ConnectorWait, StaleWait, SuggestionWait, WaitingSource};
use hyperme_core::waiting_mark::{Group, Mark, Sends, Unseen, WaitingKind};
use tauri::AppHandle;

/// What the owner has seen, across reads.
static MARK: Mutex<Mark> = Mutex::new(Mark::new());
/// Cards that rose on their own (R-30) and were held while the sheet was open (R-53) or left
/// without an answer (R-31): each waits as its kind until Today is looked at or it is answered.
static MISSED: Mutex<Vec<Unseen>> = Mutex::new(Vec::new());
/// The parked Draft's item while a Draft is parked (spec 577 R-8e): set by the runtime when its
/// parking slot changes.
static PARKED: Mutex<Option<Unseen>> = Mutex::new(None);
/// One read at a time, so an older read never lands after a newer one.
static READ: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Everything that may be unseen, with a stable key for each: the waiting items of R-17 (the
/// Waiting tab clears them), and Today's new items and missed cards (the Today tab clears them).
pub fn unseen_items(
    connectors: &[ConnectorWait],
    stale: &[StaleWait],
    suggestions: &[SuggestionWait],
    today_new: bool,
    missed: &[Unseen],
) -> Vec<Unseen> {
    let waiting = |key: String, source| Unseen {
        key,
        kind: WaitingKind::of(source),
        group: Group::Waiting,
    };
    connectors
        .iter()
        .map(|c| {
            waiting(
                format!("connector:{}:{}", c.account, c.server),
                WaitingSource::Connector,
            )
        })
        .chain(
            stale
                .iter()
                .map(|s| waiting(format!("stale:{}", s.task), WaitingSource::StaleTask)),
        )
        .chain(suggestions.iter().map(|s| {
            waiting(
                format!("dictionary:{}\u{1f}{}", s.heard, s.written),
                WaitingSource::Dictionary,
            )
        }))
        .chain(today_new.then(|| Unseen {
            key: "today:new".to_owned(),
            kind: WaitingKind::Task,
            group: Group::Today,
        }))
        .chain(missed.iter().cloned())
        .collect()
}

/// Reads what waits now and sends the bubble what changed.
pub fn refresh(app: &AppHandle) {
    read_then(app, None);
}

/// One read of everything that waits, then, if `looked`, that group is seen: reads and looks
/// run one at a time in the order asked, so a look marks what the owner is shown, not an older
/// read (review of PR 535).
fn read_then(app: &AppHandle, looked: Option<Group>) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let _one = READ.lock().await;
        // A task store that exists but cannot be read now is not "nothing waits": the read is
        // skipped, so seen items are not forgotten and do not breathe again (review of PR 535).
        let stale = match crate::tasks::sheet_tasks_now(&app, 0).await {
            Ok(t) => t.stale,
            Err(e) if crate::tasks::state(&app).is_ok() => {
                tracing::warn!("waiting mark: tasks: {e}");
                // The owner's look still counts, over the last good read.
                if let Some(group) = looked {
                    let mut mark = lock(&MARK);
                    let sends = mark.look(group);
                    send(&app, sends);
                }
                return;
            }
            Err(_) => Vec::new(),
        };
        let mut items = unseen_items(
            &crate::tasks::needs_ok_now(&app),
            &stale,
            &crate::dictionary::suggestion_waits(&app),
            crate::home::today_new(&app),
            &lock(&MISSED),
        );
        items.extend(lock(&PARKED).clone());
        // Queued for the main thread while the mark is still locked, so sends reach the bubble
        // in the order the mark decided them (review of PR 535).
        let mut mark = lock(&MARK);
        let mut sends = mark.update(&items);
        if let Some(group) = looked {
            let after = mark.look(group);
            sends = Sends {
                waiting: after.waiting.or(sends.waiting),
                ring: after.ring.or(sends.ring),
            };
        }
        send(&app, sends);
    });
}

/// Sends the bubble what the mark changed, and Home's sidebar dot when the mark turns on or off:
/// the dot follows the whole mark (spec 391, R-13, AC-12). The bubble's send only queues, so the
/// caller may hold the mark's lock.
fn send(app: &AppHandle, sends: Sends) {
    if let Some((on, _)) = sends.ring {
        crate::home::show_dot(app, on);
    }
    crate::native_bubble::mac::send_mark(app, sends);
}

/// Sends the native bubble the whole mark as it stands, for a bubble built after launch (#602):
/// the sends made before it existed went nowhere.
pub fn resend(app: &AppHandle) {
    let mark = lock(&MARK);
    crate::native_bubble::mac::send_mark(app, mark.current());
}

/// Whether the mark is on, which Home's sidebar dot shows (AC-12): anything unseen remains.
pub fn on() -> bool {
    lock(&MARK).on()
}

/// The owner looked at `group` (R-13): the sheet's Today or Waiting tab, or Home's Home page
/// (Today only, until Home lists waiting items). Looking at Today also ends the missed cards:
/// their items are in Today.
pub fn look(app: &AppHandle, group: Group) {
    if group == Group::Today {
        lock(&MISSED).clear();
    }
    read_then(app, Some(group));
}

/// A card that rose on its own was held or left unanswered (R-31, R-53): it waits as `kind`.
pub fn missed(app: &AppHandle, key: &str, kind: WaitingKind) {
    {
        let mut missed = lock(&MISSED);
        if missed.iter().any(|m| m.key == key) {
            return;
        }
        missed.push(Unseen {
            key: key.to_owned(),
            kind,
            group: Group::Today,
        });
    }
    refresh(app);
}

/// The runtime's parking slot changed (spec 577 R-8e, AC-9): `now` is the parked Draft's item, or
/// `None` once it came back or ended. `quietly`: parked by the owner's own action, so the mark
/// lights without the moment; a Draft that finished while he was elsewhere plays it (R-7c,
/// R-7d). Takes only this module's locks, so the runtime may call it under its own.
pub fn parked(app: &AppHandle, now: Option<Unseen>, quietly: bool) {
    let changed = park_item(&mut lock(&PARKED), &mut lock(&MARK), now, quietly);
    if changed {
        refresh(app);
    }
}

/// [`parked`]'s change: the slot's new item, a quiet arrival for a park by the owner, and the old
/// key's quiet arrival forgotten once its Draft left the slot. Returns whether anything changed.
fn park_item(
    slot: &mut Option<Unseen>,
    mark: &mut Mark,
    now: Option<Unseen>,
    quietly: bool,
) -> bool {
    if *slot == now {
        return false;
    }
    if let Some(old) = slot.as_ref() {
        mark.forget_quiet(&old.key);
    }
    if let Some(item) = now.as_ref().filter(|_| quietly) {
        mark.arrive_quietly(&item.key);
    }
    *slot = now;
    true
}

/// Whether a held card's mark still waits: a look at Today ends it (R-53: it then no longer
/// applies).
pub fn is_missed(key: &str) -> bool {
    lock(&MISSED).iter().any(|m| m.key == key)
}

/// The owner answered a card that rose on its own: it no longer waits.
pub fn answered(app: &AppHandle, key: &str) {
    let removed = {
        let mut missed = lock(&MISSED);
        let before = missed.len();
        missed.retain(|m| m.key != key);
        missed.len() != before
    };
    if removed {
        refresh(app);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Spec 577 AC-9 (R-8e, R-7c, R-7d): a Draft he parked himself lights the mark without the
    /// moment, one that finished while he was elsewhere plays it, and a quiet park whose Draft
    /// came back before any read leaves nothing quiet for the next park.
    #[test]
    fn ac9_577_the_parking_slot_drives_the_mark() {
        let draft = |thread: &str| Unseen {
            key: format!("draft:{thread}"),
            kind: WaitingKind::Other,
            group: Group::Parked,
        };
        let read = |mark: &mut Mark, slot: &Option<Unseen>| {
            mark.update(&slot.iter().cloned().collect::<Vec<_>>()).ring
        };
        let (mut slot, mut mark) = (None, Mark::default());
        mark.update(&[]);
        // Parked by his own "Hyper, …" command: quiet.
        assert!(park_item(&mut slot, &mut mark, Some(draft("t1")), true));
        assert_eq!(read(&mut mark, &slot), Some((true, false)));
        // The same slot again changes nothing; restored, the mark goes off.
        assert!(!park_item(&mut slot, &mut mark, Some(draft("t1")), true));
        assert!(park_item(&mut slot, &mut mark, None, false));
        read(&mut mark, &slot);
        assert!(!mark.on());
        // Finished during a dictation (R-7c): it plays.
        park_item(&mut slot, &mut mark, Some(draft("t2")), false);
        assert_eq!(read(&mut mark, &slot), Some((true, true)));
        // Parked quietly, back before a read took it in, then parked as it finished elsewhere.
        park_item(&mut slot, &mut mark, None, false);
        read(&mut mark, &slot);
        park_item(&mut slot, &mut mark, Some(draft("t3")), true);
        park_item(&mut slot, &mut mark, None, false);
        park_item(&mut slot, &mut mark, Some(draft("t3")), false);
        assert_eq!(read(&mut mark, &slot), Some((true, true)));
    }

    /// R-17, D-16: each source becomes one unseen item of its kind and group, keyed so the same
    /// thing keeps its key across reads.
    #[test]
    fn each_source_becomes_one_unseen_item() {
        let connectors = [ConnectorWait {
            account: "google:personal".into(),
            server: "gmail".into(),
            summary: "Google mail wants your OK".into(),
            at_ms: 1,
        }];
        let stale = [StaleWait {
            task: 7,
            title: "Call the bank".into(),
            at_ms: 2,
        }];
        let suggestions = [SuggestionWait {
            written: "HyperMe".into(),
            heard: "hyper me".into(),
            at_ms: 3,
        }];
        let missed = [Unseen {
            key: "card:meeting:9".into(),
            kind: WaitingKind::Meeting,
            group: Group::Today,
        }];
        let items = unseen_items(&connectors, &stale, &suggestions, true, &missed);
        let got: Vec<_> = items
            .iter()
            .map(|i| (i.key.as_str(), i.kind, i.group))
            .collect();
        assert_eq!(
            got,
            [
                (
                    "connector:google:personal:gmail",
                    WaitingKind::Connector,
                    Group::Waiting
                ),
                ("stale:7", WaitingKind::Task, Group::Waiting),
                (
                    "dictionary:hyper me\u{1f}HyperMe",
                    WaitingKind::Other,
                    Group::Waiting
                ),
                ("today:new", WaitingKind::Task, Group::Today),
                ("card:meeting:9", WaitingKind::Meeting, Group::Today),
            ]
        );
        assert!(unseen_items(&[], &[], &[], false, &[]).is_empty());
    }

    /// R-12, R-13 (owner's live check, 5 December 2026): Home's dot turning on for a new item in
    /// Today makes the mark send a task, breathing; a look at Today clears it.
    #[test]
    fn a_new_today_item_breathes_as_a_task_until_today_is_seen() {
        let mut mark = Mark::new();
        assert_eq!(
            mark.update(&unseen_items(&[], &[], &[], false, &[])),
            Sends::default()
        );
        let sends = mark.update(&unseen_items(&[], &[], &[], true, &[]));
        assert_eq!(sends.waiting, Some(WaitingKind::Task));
        assert_eq!(sends.ring, Some((true, true)));
        let looked = mark.look(Group::Today);
        assert_eq!(looked.waiting, Some(WaitingKind::None));
        assert_eq!(looked.ring, Some((false, false)));
        // `today_seen` turns the dot off before it looks: that read sends nothing more.
        assert_eq!(
            mark.update(&unseen_items(&[], &[], &[], false, &[])),
            Sends::default()
        );
    }

    /// AC-12, R-13 (issue 536): Home's sidebar dot follows the whole mark. Each waiting source
    /// lights it with Today holding nothing new; a look at Today (Home's Home page) leaves it on,
    /// so nothing waiting is cleared unseen; the Waiting tab clears it.
    #[test]
    fn each_waiting_item_lights_homes_dot_until_waiting_is_seen() {
        let connectors = [ConnectorWait {
            account: "google:personal".into(),
            server: "gmail".into(),
            summary: "Google mail wants your OK".into(),
            at_ms: 1,
        }];
        let stale = [StaleWait {
            task: 7,
            title: "Call the bank".into(),
            at_ms: 2,
        }];
        let suggestions = [SuggestionWait {
            written: "HyperMe".into(),
            heard: "hyper me".into(),
            at_ms: 3,
        }];
        let reads = [
            unseen_items(&connectors, &[], &[], false, &[]),
            unseen_items(&[], &stale, &[], false, &[]),
            unseen_items(&[], &[], &suggestions, false, &[]),
        ];
        for items in reads {
            let mut mark = Mark::new();
            mark.update(&[]);
            assert!(!mark.on());
            mark.update(&items);
            assert!(mark.on(), "{:?} lights Home's dot", items[0].key);
            mark.look(Group::Today);
            assert!(mark.on(), "{:?} stays after a look at Today", items[0].key);
            mark.look(Group::Waiting);
            assert!(!mark.on(), "{:?} clears once Waiting is seen", items[0].key);
        }
    }
}
