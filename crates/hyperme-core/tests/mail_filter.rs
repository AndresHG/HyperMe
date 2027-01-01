//! What a mail thread is, and what is new in it (spec 12, AC-43 and AC-44; #1367). All invented.

use hyperme_core::mail::filter::{Head, Rules, Thread, WritesWith, new_text, what};
use hyperme_core::people::Mailbox;

fn all(text: &str) -> Vec<Mailbox> {
    Mailbox::parse_list(text)
}

fn list(text: &str) -> Vec<String> {
    text.split_whitespace().map(str::to_owned).collect()
}

/// A thread from `senders`, with `others` in it and these labels; `me` among the senders is the user.
fn is(senders: &str, others: &str, labels: &str) -> Thread {
    let (senders, others, labels) = (all(senders), all(others), list(labels));
    let wrote = senders
        .iter()
        .any(|s| s.address.as_deref() == Some("me@home.test"));
    let head = Head {
        senders: &senders,
        others: &others,
        labels: &labels,
        wrote,
    };
    let mine = (
        all("me@home.test"),
        all("Sam <Sam@acme.test>, lee@acme.test"),
    );
    let mut writes_with = WritesWith::default();
    writes_with.add(&Head {
        senders: &mine.0,
        others: &mine.1,
        labels: &[],
        wrote: true,
    });
    let news = all("news@shop.test");
    writes_with.add(&Head {
        senders: &news,
        others: &mine.0,
        labels: &[],
        wrote: false,
    });
    let (people, never) = (
        list("@bank.test  Kim@home.test"),
        list("SPAM CATEGORY_PROMOTIONS Family"),
    );
    let no_reply = list("no-reply notifications");
    what(
        &head,
        &Rules {
            people: &people,
            labels: &never,
            no_reply: &no_reply,
        },
        &writes_with,
    )
}

/// AC-43, R-72, R-73: the five answers, each with its reason, the user's own rules first.
#[test]
fn five_answers() {
    let out = |by: &str| Thread::Excluded(by.into());
    for (senders, others, labels, expected) in [
        (
            "sam@ACME.test",
            "me@home.test",
            "INBOX",
            Thread::Known("sam@acme.test".into()),
        ),
        ("news@shop.test", "me@home.test", "INBOX", Thread::Unknown),
        ("Ana <ana@new.test>", "sam@acme.test", "", Thread::Unknown),
        ("ana@new.test, me@home.test", "", "", Thread::Wrote),
        (
            "No Reply <no.reply+7@acme.test>",
            "sam@acme.test",
            "",
            Thread::Automatic,
        ),
        (
            "notifications@code.test, sam@acme.test",
            "",
            "",
            Thread::Known("sam@acme.test".into()),
        ),
        (
            "notifications@code.test, me@home.test",
            "",
            "",
            Thread::Wrote,
        ),
        // An excluded one is out wherever it is in the thread, also when he wrote in it.
        (
            "me@home.test, sam@acme.test",
            "Pat <pat@Mail.Bank.test>",
            "",
            out("@bank.test"),
        ),
        ("sam@acme.test", "kim@home.test", "", out("Kim@home.test")),
        ("me@home.test", "", "Family", out("Family")),
        (
            "news@shop.test, me@home.test",
            "",
            "CATEGORY_PROMOTIONS",
            out("CATEGORY_PROMOTIONS"),
        ),
        // Only the domain itself and what is under it.
        (
            "sam@acme.test",
            "pat@notbank.test",
            "",
            Thread::Known("sam@acme.test".into()),
        ),
        // Nobody known to have written it.
        ("", "sam@acme.test", "", Thread::Unknown),
        ("Sam", "", "", Thread::Unknown),
    ] {
        assert_eq!(
            is(senders, others, labels),
            expected,
            "{senders} / {others} / {labels}"
        );
    }
}

/// An empty rule excludes nobody.
#[test]
fn an_empty_rule_is_no_rule() {
    let senders = all("sam@acme.test, x@");
    let empty = [String::new(), " @ ".into()];
    let rules = Rules {
        people: &empty,
        ..Rules::default()
    };
    let head = Head {
        senders: &senders,
        others: &[],
        labels: &[],
        wrote: false,
    };
    assert_eq!(what(&head, &rules, &WritesWith::default()), Thread::Unknown);
}

const FIRST: &str = "Hello Lee,\n\nThe offer for the second warehouse goes out on Friday, and Sam signs it for Acme.\nIs that fine?\n\nAna";

/// AC-44, R-74: what an earlier message of the thread says is not sent again, however it is
/// quoted, and nothing new is lost.
#[test]
fn only_new_text() {
    let quoted = "> Hello Lee,\n>\n> The offer for the second warehouse goes out on\n> Friday, and Sam signs it for Acme.\n> Is that fine?\n>\n> Ana";
    let plain = quoted.replace("> ", "").replace('>', "");
    let twice = quoted.replace('>', ">>");
    for (above, below) in [
        (
            "Yes. Better on Monday.",
            "\nOn Tue, 3 Mar 2026, Ana <ana@new.test> wrote:",
        ),
        (
            "Sí, mejor el lunes.",
            "\nEl mar, 3 mar 2026, Ana (<ana@new.test>) escribió:",
        ),
        (
            "Sí, mejor el lunes.",
            "\n-----Mensaje original-----\nDe: Ana",
        ),
    ] {
        for quote in [quoted, &plain, &twice] {
            let message = format!("{above}\n{below}\n{quote}");
            let new = new_text(&message, &[FIRST]);
            assert_eq!(new, format!("{above}\n{below}"), "{message}");
        }
    }
}

/// An answer between the quoted lines stays, and so do a few words that were also said before, a
/// quote of something that is not in the thread, and a line with one word changed.
#[test]
fn what_is_new_stays() {
    let same = |text: &str| assert_eq!(new_text(text, &[FIRST]), text);
    same("Is that fine?");
    same("> The price is 40,000 euros, says the other supplier.");
    same("The offer for the second warehouse goes out on Monday, and Sam signs it for Acme.");
    let between = "> Is that fine?\nYes.\n> Ana\nAna";
    assert_eq!(new_text(between, &[FIRST]), "Yes.\nAna");
    assert_eq!(new_text(FIRST, &[]), FIRST);
    assert_eq!(new_text(FIRST, &[FIRST]), "");
    assert_eq!(new_text("", &[FIRST]), "");
}
