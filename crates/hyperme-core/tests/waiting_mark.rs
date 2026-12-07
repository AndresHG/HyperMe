//! Spec 391, slice 5: the mark on Hyper when something waits (R-12, R-13, D-16). Rust decides
//! what waits and sends the single most urgent kind; Swift only draws it.

use hyperme_core::sheet::WaitingSource;
use hyperme_core::waiting_mark::{Group, Mark, Sends, Unseen, WaitingKind, most_urgent};

fn item(key: &str, kind: WaitingKind, group: Group) -> Unseen {
    Unseen {
        key: key.to_owned(),
        kind,
        group,
    }
}

fn waiting(key: &str, kind: WaitingKind) -> Unseen {
    item(key, kind, Group::Waiting)
}

/// D-16: the C interface's numbers, agreed with the style side.
#[test]
fn kinds_cross_the_interface_as_agreed_numbers() {
    assert_eq!(WaitingKind::None.raw(), 0);
    assert_eq!(WaitingKind::Task.raw(), 1);
    assert_eq!(WaitingKind::Meeting.raw(), 2);
    assert_eq!(WaitingKind::Connector.raw(), 3);
    assert_eq!(WaitingKind::Other.raw(), 4);
}

/// R-17, D-16: each waiting source has its kind: a connector's OK, a rolled-over task, and the
/// rest (dictionary suggestions, proposals) as other.
#[test]
fn each_waiting_source_has_its_kind() {
    assert_eq!(
        WaitingKind::of(WaitingSource::Connector),
        WaitingKind::Connector
    );
    assert_eq!(WaitingKind::of(WaitingSource::StaleTask), WaitingKind::Task);
    assert_eq!(
        WaitingKind::of(WaitingSource::Dictionary),
        WaitingKind::Other
    );
    assert_eq!(
        WaitingKind::of(WaitingSource::Proposals),
        WaitingKind::Other
    );
}

/// D-16: when several wait, the most urgent: connector, then meeting, then task, then other.
#[test]
fn the_most_urgent_kind_wins() {
    use WaitingKind::*;
    assert_eq!(most_urgent([]), None);
    assert_eq!(most_urgent([Other]), Other);
    assert_eq!(most_urgent([Other, Task]), Task);
    assert_eq!(most_urgent([Task, Meeting, Other]), Meeting);
    assert_eq!(most_urgent([Meeting, Connector, Task, Other]), Connector);
    assert_eq!(most_urgent([Connector, Other]), Connector);
    assert_eq!(most_urgent([None, Other]), Other);
}

/// AC-12: a change sends exactly one waiting command, and the same state again sends none.
#[test]
fn a_change_sends_one_command_and_repeats_send_none() {
    let mut mark = Mark::default();
    assert_eq!(mark.update(&[]), Sends::default(), "nothing waits at start");
    let items = [waiting("connector:a", WaitingKind::Connector)];
    let first = mark.update(&items);
    assert_eq!(first.waiting, Some(WaitingKind::Connector));
    assert_eq!(mark.update(&items), Sends::default());
    assert_eq!(mark.update(&items), Sends::default());
    // A less urgent item beside it changes nothing that is sent.
    let more = [
        waiting("connector:a", WaitingKind::Connector),
        waiting("dictionary:b", WaitingKind::Other),
    ];
    assert_eq!(mark.update(&more).waiting, Option::None);
    // The connector answered: the kind steps down once.
    let rest = [waiting("dictionary:b", WaitingKind::Other)];
    assert_eq!(mark.update(&rest).waiting, Some(WaitingKind::Other));
    assert_eq!(mark.update(&rest), Sends::default());
}

/// R-12, AC-12: what was there at start shows the mark still; something new that arrives later
/// breathes; a second arrival while it already breathes sends nothing new.
#[test]
fn only_an_arrival_breathes() {
    let mut mark = Mark::default();
    let at_start = mark.update(&[waiting("stale:1", WaitingKind::Task)]);
    assert_eq!(at_start.waiting, Some(WaitingKind::Task));
    assert_eq!(
        at_start.ring,
        Some((true, false)),
        "there at start: no breath"
    );
    let arrived = mark.update(&[
        waiting("stale:1", WaitingKind::Task),
        waiting("dictionary:x", WaitingKind::Other),
    ]);
    assert_eq!(arrived.waiting, Option::None, "task still the most urgent");
    assert_eq!(arrived.ring, Some((true, true)));
    let again = mark.update(&[
        waiting("stale:1", WaitingKind::Task),
        waiting("dictionary:x", WaitingKind::Other),
        waiting("dictionary:y", WaitingKind::Other),
    ]);
    assert_eq!(again, Sends::default());
}

/// A first update with nothing, then an item: that item arrived, so it breathes.
#[test]
fn an_item_after_an_empty_start_breathes() {
    let mut mark = Mark::default();
    mark.update(&[]);
    let sends = mark.update(&[waiting("connector:a", WaitingKind::Connector)]);
    assert_eq!(sends.waiting, Some(WaitingKind::Connector));
    assert_eq!(sends.ring, Some((true, true)));
}

/// R-13: looking at Waiting clears the waiting part; Today's part stays until Today is looked
/// at; looking clears the mark to none with one command each.
#[test]
fn looking_clears_its_own_group() {
    let mut mark = Mark::default();
    mark.update(&[]);
    let items = [
        waiting("connector:a", WaitingKind::Connector),
        item("today:new", WaitingKind::Task, Group::Today),
    ];
    mark.update(&items);
    let looked = mark.look(Group::Waiting);
    assert_eq!(looked.waiting, Some(WaitingKind::Task));
    assert_eq!(looked.ring, Option::None, "still on, still breathing");
    assert_eq!(mark.update(&items), Sends::default(), "seen stays seen");
    let cleared = mark.look(Group::Today);
    assert_eq!(cleared.waiting, Some(WaitingKind::None));
    assert_eq!(cleared.ring, Some((false, false)));
    assert_eq!(mark.look(Group::Today), Sends::default());
}

/// R-12: a seen item that is answered and comes back later is new again.
#[test]
fn an_item_that_goes_and_comes_back_is_new_again() {
    let mut mark = Mark::default();
    mark.update(&[]);
    let items = [waiting("connector:a", WaitingKind::Connector)];
    mark.update(&items);
    mark.look(Group::Waiting);
    assert_eq!(mark.update(&items), Sends::default(), "seen: no mark");
    mark.update(&[]);
    let back = mark.update(&items);
    assert_eq!(back.waiting, Some(WaitingKind::Connector));
    assert_eq!(back.ring, Some((true, true)));
}

/// Something new while everything else was seen: only the new item's kind shows.
#[test]
fn the_kind_is_the_most_urgent_unseen_item() {
    let mut mark = Mark::default();
    mark.update(&[]);
    mark.update(&[waiting("connector:a", WaitingKind::Connector)]);
    mark.look(Group::Waiting);
    let sends = mark.update(&[
        waiting("connector:a", WaitingKind::Connector),
        waiting("stale:2", WaitingKind::Task),
    ]);
    assert_eq!(sends.waiting, Some(WaitingKind::Task));
    assert_eq!(sends.ring, Some((true, true)));
}

/// R-12 (review of PR 535): breathe follows what arrived, item by item. Once what arrived is
/// seen, an item that was there at start keeps the mark on but still; the next arrival breathes
/// again.
#[test]
fn breathe_ends_when_what_arrived_is_seen() {
    let mut mark = Mark::default();
    mark.update(&[waiting("stale:1", WaitingKind::Task)]);
    let items = [
        waiting("stale:1", WaitingKind::Task),
        item("today:new", WaitingKind::Task, Group::Today),
    ];
    assert_eq!(mark.update(&items).ring, Some((true, true)));
    let looked = mark.look(Group::Today);
    assert_eq!(
        looked.ring,
        Some((true, false)),
        "stale:1 still unseen, still"
    );
    assert_eq!(looked.waiting, Option::None);
    let again = mark.update(&[
        waiting("stale:1", WaitingKind::Task),
        item("today:new", WaitingKind::Task, Group::Today),
        waiting("connector:a", WaitingKind::Connector),
    ]);
    assert_eq!(again.waiting, Some(WaitingKind::Connector));
    assert_eq!(
        again.ring,
        Some((true, true)),
        "a new arrival breathes again"
    );
}

/// Spec 577 AC-9 (R-8e, Q-5): a Draft the owner set aside himself lights the mark without the
/// moment; one that finished while he was elsewhere (R-7c, R-7d) breathes as any arrival.
#[test]
fn a_quiet_arrival_lights_the_mark_without_breathing() {
    let mut mark = Mark::default();
    mark.update(&[]);
    let parked = [item("draft:t9", WaitingKind::Other, Group::Parked)];
    mark.arrive_quietly("draft:t9");
    let quiet = mark.update(&parked);
    assert_eq!(quiet.waiting, Some(WaitingKind::Other));
    assert_eq!(quiet.ring, Some((true, false)));
    // Restored, then parked again as it finished elsewhere: the quiet mark was for one read.
    mark.update(&[]);
    assert_eq!(mark.update(&parked).ring, Some((true, true)));
}

/// Spec 577 AC-9 (R-8e): a parked Draft lights the mark until it comes back or ends: no look,
/// at Today or at Waiting, clears it.
#[test]
fn no_look_clears_a_parked_draft() {
    let mut mark = Mark::default();
    mark.update(&[]);
    let parked = [item("draft:t9", WaitingKind::Other, Group::Parked)];
    mark.update(&parked);
    mark.look(Group::Today);
    mark.look(Group::Waiting);
    mark.look(Group::Parked);
    assert!(mark.on());
    assert_eq!(mark.current().waiting, Some(WaitingKind::Other));
}

/// Spec 577 AC-9: a quiet key waits for the read that takes it in; a read already in flight,
/// without it, does not use it up.
#[test]
fn a_quiet_key_outlives_a_read_that_did_not_hold_it() {
    let mut mark = Mark::default();
    mark.update(&[]);
    mark.arrive_quietly("draft:t9");
    // A read started before the park lands first.
    mark.update(&[]);
    let parked = [item("draft:t9", WaitingKind::Other, Group::Parked)];
    assert_eq!(mark.update(&parked).ring, Some((true, false)));
}

/// Spec 577 AC-9: a Draft parked by his own action and back before any read took the key in
/// leaves no quiet key behind; a later park while he was elsewhere plays the moment.
#[test]
fn a_quiet_key_the_park_no_longer_needs_is_forgotten() {
    let mut mark = Mark::default();
    mark.update(&[]);
    mark.arrive_quietly("draft:t9");
    mark.forget_quiet("draft:t9");
    let parked = [item("draft:t9", WaitingKind::Other, Group::Parked)];
    assert_eq!(mark.update(&parked).ring, Some((true, true)));
}
