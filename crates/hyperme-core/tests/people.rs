//! Issue #353: people data kept for the later people index. A mail sender as address and name
//! apart (AC-1), and the one function that turns a spoken name into candidates (AC-5). Names and
//! addresses are invented.

use hyperme_core::people::{self, Candidate, Mailbox};
use hyperme_core::sync::{Event, MailMeta};
use time::UtcDateTime;

fn mailbox(address: Option<&str>, name: Option<&str>) -> Mailbox {
    Mailbox {
        address: address.map(str::to_owned),
        name: name.map(str::to_owned),
    }
}

/// AC-1: the forms a sender header takes split into address and display name, as given.
#[test]
fn a_sender_header_splits_into_address_and_name() {
    let cases = [
        (
            "Synthetic Sender <sender@example.test>",
            Some("sender@example.test"),
            Some("Synthetic Sender"),
        ),
        (
            "\"Doe, Alex\" <alex.doe@example.test>",
            Some("alex.doe@example.test"),
            Some("Doe, Alex"),
        ),
        (
            "\"Quoted \\\"Nick\\\" Name\" <nick@example.test>",
            Some("nick@example.test"),
            Some("Quoted \"Nick\" Name"),
        ),
        ("<only@example.test>", Some("only@example.test"), None),
        ("  bare@example.test  ", Some("bare@example.test"), None),
        ("Just A Name", None, Some("Just A Name")),
        ("Name <>", None, Some("Name")),
        (
            "\"Ops <alerts>\" <ops@example.test>",
            Some("ops@example.test"),
            Some("Ops <alerts>"),
        ),
        (
            "Tab\tName\t<tab@example.test>\r\n",
            Some("tab@example.test"),
            Some("Tab\tName"),
        ),
        ("odd@example.test\tx", None, Some("odd@example.test\tx")),
        ("", None, None),
        ("   ", None, None),
    ];
    for (header, address, name) in cases {
        assert_eq!(
            Mailbox::parse(header),
            mailbox(address, name),
            "header {header:?}"
        );
    }
}

fn known() -> Vec<Mailbox> {
    vec![
        mailbox(Some("alex.doe@example.test"), Some("Alex Doe")),
        mailbox(Some("alex.roe@acme.example"), Some("Álex Roe")),
        mailbox(Some("ALEX.DOE@example.test"), None),
        mailbox(Some("jose@example.test"), Some("José Núñez")),
        mailbox(Some("sam.lee@example.test"), None),
        mailbox(None, Some("Alex Without Address")),
        mailbox(Some("alex.doe@example.test"), Some("Alex Doe")),
    ]
}

fn addresses(found: &[Candidate]) -> Vec<&str> {
    found.iter().map(|c| c.address.as_str()).collect()
}

/// AC-5: said words in, candidates out; folded as the dictionary folds, so case and accents do
/// not matter; one candidate per address, the most seen first.
#[test]
fn a_spoken_name_gives_candidates() {
    let known = known();

    let found = people::candidates("alex", &known);
    assert_eq!(
        addresses(&found),
        ["alex.doe@example.test", "alex.roe@acme.example"],
        "the address seen three times comes first, the one without an address is left out"
    );
    assert_eq!(found[0].name.as_deref(), Some("Alex Doe"));
    assert_eq!(found[0].seen, 3);
    assert_eq!(found[1].name.as_deref(), Some("Álex Roe"));

    assert_eq!(
        addresses(&people::candidates("Alex Roe", &known)),
        ["alex.roe@acme.example"],
        "every word must match"
    );
    assert_eq!(
        addresses(&people::candidates("jose NUÑEZ", &known)),
        ["jose@example.test"],
        "accents and case are folded"
    );
    assert!(
        people::candidates("jose nunez", &known).is_empty(),
        "ñ stays apart from n, as in the dictionary"
    );
    assert_eq!(
        addresses(&people::candidates("Sam", &known)),
        ["sam.lee@example.test"],
        "the words of the address before the @ count when there is no name"
    );
    assert!(
        people::candidates("acme", &known).is_empty(),
        "not the domain"
    );
    assert!(
        people::candidates("Alexander", &known).is_empty(),
        "whole words only"
    );
    assert!(people::candidates("", &known).is_empty());
    assert!(people::candidates(" ,. ", &known).is_empty());
}

/// AC-5: the known people are the cached senders, organisers and attendees.
#[test]
fn known_people_come_from_the_caches() {
    let at = UtcDateTime::UNIX_EPOCH;
    let thread = MailMeta {
        account: "google:personal".to_owned(),
        id: "t1".to_owned(),
        subject: "Synthetic".to_owned(),
        sender: mailbox(Some("sender@example.test"), Some("Synthetic Sender")),
        snippet: String::new(),
        received_at: at,
        labels: Vec::new(),
        to_answer: true,
    };
    let event = Event {
        account: "google:personal".to_owned(),
        id: "e1".to_owned(),
        calendar: None,
        title: "Synthetic".to_owned(),
        start: at,
        end: at,
        all_day: false,
        url: None,
        status: None,
        organizer: Some(mailbox(Some("host@example.test"), Some("Host Person"))),
        attendees: vec![
            mailbox(Some("host@example.test"), Some("Host Person")),
            mailbox(Some("guest@example.test"), None),
        ],
        popups: None,
        response: None,
        kind: None,
    };
    assert_eq!(
        people::known(&[thread], &[event]),
        [
            mailbox(Some("sender@example.test"), Some("Synthetic Sender")),
            mailbox(Some("host@example.test"), Some("Host Person")),
            mailbox(Some("host@example.test"), Some("Host Person")),
            mailbox(Some("guest@example.test"), None),
        ]
    );
}

/// AC-5: an address is matched on every name it was seen with and ranked by all its sightings,
/// named or not; its name is the first one seen with it.
#[test]
fn candidates_count_every_sighting_of_an_address() {
    let mut known = vec![mailbox(Some("rgarcia@example.test"), Some("Rosa García"))];
    known.extend((0..9).map(|_| mailbox(Some("RGarcia@example.test"), None)));
    known.extend((0..2).map(|_| mailbox(Some("rosa@other.example"), None)));
    known.push(mailbox(Some("rgarcia@example.test"), Some("R. García")));

    let found = people::candidates("rosa", &known);
    assert_eq!(
        addresses(&found),
        ["rgarcia@example.test", "rosa@other.example"]
    );
    assert_eq!(found[0].seen, 11);
    assert_eq!(found[0].name.as_deref(), Some("Rosa García"));
    assert_eq!(found[1].seen, 2);
}
