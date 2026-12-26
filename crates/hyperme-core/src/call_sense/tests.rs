//! AC-10 of specs/1293-meetings, the plain part.

use super::*;

const CHROME: &str = "com.google.Chrome";
const FILTER: &str = "com.example.noisefilter";

fn s(seconds: u64) -> At {
    At::from_secs(seconds)
}

fn process(pid: u32, bundle_id: &str, microphone: bool, sound: bool) -> ProcessUse {
    ProcessUse {
        pid,
        bundle_id: Some(bundle_id.to_owned()),
        ours: false,
        microphone,
        sound,
    }
}

fn bundle(id: &str) -> AppKey {
    AppKey::Bundle(id.to_owned())
}

/// A sensor that has read once, at 0 s, with nobody using anything.
fn quiet() -> Senses {
    let mut senses = Senses::new(s(0));
    assert!(senses.read(s(0), Cause::ListChanged, Some(&[])));
    senses
}

fn line<'a>(senses: &'a Senses, id: &str) -> &'a AppUse {
    senses.reading().app(&bundle(id)).expect(id)
}

const fn seen(at: At) -> Option<Since> {
    Some(Since { at, seen: true })
}

/// AC-10: a measured helper counts as its app, and an app is the sum of its processes.
#[test]
fn a_helper_counts_as_its_app() {
    for (app, helper) in [
        (CHROME, "com.google.Chrome.helper"),
        ("com.brave.Browser", "com.brave.Browser.helper"),
    ] {
        let mut senses = quiet();
        let tabs = [
            process(10, helper, true, false),
            process(11, helper, false, true),
            process(12, app, false, false),
        ];
        assert!(senses.read(s(3), Cause::Notice { pid: 10 }, Some(&tabs)));
        let Reading::Apps(apps) = senses.reading() else {
            panic!("it can read")
        };
        assert_eq!(apps.len(), 1);
        assert_eq!(line(&senses, app).microphone, seen(s(3)));
        assert_eq!(line(&senses, app).sound, seen(s(3)));
        assert!(bundle(app).is_call_app());
    }
}

/// AC-10: a helper nobody measured is not joined to the app its name suggests.
#[test]
fn an_unknown_helper_is_not_guessed() {
    let mut senses = quiet();
    let edge = [process(10, "com.microsoft.edgemac.helper", true, true)];
    senses.read(s(1), Cause::ListChanged, Some(&edge));
    assert!(
        senses
            .reading()
            .app(&bundle("com.microsoft.edgemac"))
            .is_none()
    );
    assert!(!bundle("com.microsoft.edgemac.helper").is_call_app());
}

/// AC-10, R-10: HyperMe's own use never counts, and never says that something changed.
#[test]
fn hyperme_never_counts() {
    let mut senses = quiet();
    let ours = ProcessUse {
        ours: true,
        ..process(7, "org.hyperme.HyperMe", true, true)
    };
    assert!(!senses.read(s(1), Cause::Notice { pid: 7 }, Some(&[ours])));
    assert_eq!(senses.reading(), &Reading::Apps(vec![]));
}

/// AC-10: an app off the list is named too, and one with no bundle id by its process.
#[test]
fn an_app_off_the_list_is_named() {
    let mut senses = quiet();
    let bare = ProcessUse {
        bundle_id: None,
        ..process(21, "", true, false)
    };
    senses.read(
        s(1),
        Cause::ListChanged,
        Some(&[process(20, FILTER, true, false), bare]),
    );
    assert!(line(&senses, FILTER).microphone.is_some());
    assert!(!bundle(FILTER).is_call_app());
    let bare = senses.reading().app(&AppKey::Process(21)).unwrap();
    assert!(bare.microphone.is_some() && !bare.app.is_call_app());
}

/// AC-10: the microphone and the sound have a time each, and each keeps its start.
#[test]
fn each_use_keeps_its_own_start() {
    let mut senses = quiet();
    senses.read(
        s(5),
        Cause::Notice { pid: 1 },
        Some(&[process(1, CHROME, true, false)]),
    );
    senses.read(
        s(9),
        Cause::Notice { pid: 1 },
        Some(&[process(1, CHROME, true, true)]),
    );
    assert_eq!(line(&senses, CHROME).microphone, seen(s(5)));
    assert_eq!(line(&senses, CHROME).sound, seen(s(9)));
    senses.read(
        s(12),
        Cause::Notice { pid: 1 },
        Some(&[process(1, CHROME, true, false)]),
    );
    assert_eq!(line(&senses, CHROME).microphone, seen(s(5)));
    assert_eq!(line(&senses, CHROME).sound, None);
}

/// AC-10: what is already so at the first reading did not start then.
#[test]
fn a_start_nobody_saw_is_said() {
    let mut senses = Senses::new(s(0));
    senses.read(
        s(4),
        Cause::ListChanged,
        Some(&[process(1, CHROME, true, true)]),
    );
    let first = Some(Since {
        at: s(4),
        seen: false,
    });
    assert_eq!(line(&senses, CHROME).microphone, first);
    assert_eq!(line(&senses, CHROME).sound, first);
}

/// AC-10: the same reading again says nothing, and still notes when it was last in use.
#[test]
fn the_same_again_says_nothing() {
    let mut senses = quiet();
    let call = [process(1, CHROME, true, true)];
    assert!(senses.read(s(1), Cause::Notice { pid: 1 }, Some(&call)));
    assert!(!senses.read(s(3), Cause::Check, Some(&call)));
    assert_eq!(line(&senses, CHROME).microphone, seen(s(1)));
    assert_eq!(line(&senses, CHROME).microphone_last_seen, Some(s(3)));
}

/// AC-10, R-13: the end is dated by the app's own notice; by anything else, back to the last
/// reading that saw it in use.
#[test]
fn an_end_is_never_dated_too_late() {
    let call = [
        process(1, CHROME, true, true),
        process(2, FILTER, true, false),
    ];
    let ended = [
        process(1, CHROME, false, true),
        process(2, FILTER, true, false),
    ];
    for (cause, released) in [
        (Cause::Notice { pid: 1 }, s(12)),
        (Cause::Notice { pid: 2 }, s(10)),
        (Cause::Check, s(10)),
        (Cause::ListChanged, s(10)),
    ] {
        let mut senses = quiet();
        senses.read(s(8), Cause::Notice { pid: 1 }, Some(&call));
        senses.read(s(10), Cause::Check, Some(&call));
        assert!(senses.read(s(12), cause, Some(&ended)));
        assert_eq!(line(&senses, CHROME).microphone, None);
        assert_eq!(line(&senses, CHROME).released, Some(released), "{cause:?}");
        // Said once.
        assert!(!senses.read(s(14), Cause::Check, Some(&ended)));
        assert_eq!(line(&senses, CHROME).released, None);
    }
}

/// AC-10: a process that is gone has let go, although macOS gave no last change.
#[test]
fn a_process_that_is_gone_has_let_go() {
    let mut senses = quiet();
    let call = [process(1, CHROME, true, true)];
    senses.read(s(8), Cause::Notice { pid: 1 }, Some(&call));
    assert!(senses.read(s(11), Cause::ListChanged, Some(&[])));
    assert_eq!(line(&senses, CHROME).microphone, None);
    assert_eq!(line(&senses, CHROME).released, Some(s(8)));
    assert!(!senses.read(s(12), Cause::Check, Some(&[])));
    assert_eq!(senses.reading(), &Reading::Apps(vec![]));
}

/// AC-10: with two processes of one app, the app lets go with the last of them.
#[test]
fn an_app_lets_go_with_its_last_process() {
    let mut senses = quiet();
    let both = [
        process(1, "com.google.Chrome.helper", true, false),
        process(2, "com.google.Chrome.helper", true, false),
    ];
    senses.read(s(1), Cause::ListChanged, Some(&both));
    assert!(!senses.read(s(2), Cause::ListChanged, Some(&both[1..])));
    assert_eq!(line(&senses, CHROME).microphone, seen(s(1)));
    assert!(senses.read(s(3), Cause::ListChanged, Some(&[])));
}

/// AC-10, 6.5: "cannot tell" is not "nobody", and what is found afterwards has no known start.
#[test]
fn unreadable_is_not_nobody() {
    let mut senses = quiet();
    let call = [process(1, CHROME, true, true)];
    senses.read(s(1), Cause::Notice { pid: 1 }, Some(&call));
    assert!(senses.read(s(5), Cause::Check, None));
    assert_eq!(senses.reading(), &Reading::Unreadable { since: s(5) });
    assert!(!senses.read(s(7), Cause::Check, None));
    assert_eq!(senses.reading(), &Reading::Unreadable { since: s(5) });
    assert!(senses.read(s(9), Cause::Check, Some(&call)));
    assert_eq!(
        line(&senses, CHROME).microphone,
        Some(Since {
            at: s(9),
            seen: false
        })
    );
}
