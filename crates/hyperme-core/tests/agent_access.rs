//! AC-7 (spec 922, R-19): once a mail was read, what a read of another service may carry.

use hyperme_core::outgoing::{ReadCall, Request, Stopped};
use proptest::prelude::*;
use proptest::sample::{Index, select};
use proptest::test_runner::RngSeed;
use serde_json::{Value, json};

const HIS: &str = "Find the ticket about the release for Ana";
const MAIL: &str = "From: Lucía Prado <lucia.prado@example.org>\nThe 2.3 build breaks on macOS after \
                    the update, is that known? Call me on +34 600 11 22 33.";

fn schema() -> Value {
    json!({"type": "object", "properties": {
        "query": {"type": "string"},
        "state": {"enum": ["open", "closed"]},
        "states": {"type": "array", "items": {"enum": ["open", "closed"]}},
        "labels": {"type": "array", "items": {"type": "string"}},
        "number": {"type": "integer"},
        "repo": {"type": "string"},
        "all": {"type": "boolean"},
        "flags": {"type": "array", "items": {"type": "boolean"}},
        "filter": {"type": "object", "properties": {"since": {"type": "string"}}},
    }})
}

fn ask(request: &mut Request, source: &str, written: &Value) -> Result<Vec<String>, Stopped> {
    request.check(&ReadCall {
        source,
        added: false,
        schema: &schema(),
        written,
    })
}

/// A request that has read the mail.
fn after_mail(his: &str) -> Request {
    let mut request = Request::new(his);
    request.read(Some("google"), MAIL, &[]);
    request
}

/// The answer to one ticket search after the mail.
fn tickets(his: &str, written: &Value) -> Result<Vec<String>, Stopped> {
    ask(&mut after_mail(his), "github", written)
}

fn query(text: &str) -> Value {
    json!({ "query": text })
}

/// AC-7, each case of the criterion.
#[test]
fn source_table() {
    for (search, stopped) in [
        ("build breaks on macOS after", Stopped::Copied),
        ("lucia.prado@example.org", Stopped::Contact),
        ("600 11 22 33", Stopped::Contact),
        ("ghp_16C7e42F292c6912E7", Stopped::Key),
        ("Lucía Prado invoice March", Stopped::TooManyWords),
    ] {
        assert_eq!(tickets(HIS, &query(search)), Err(stopped), "{search}");
    }

    // A name passes, and the step shows it as it leaves.
    let search = "release Lucía Prado";
    assert_eq!(tickets(HIS, &query(search)), Ok(vec![search.to_owned()]));

    // Our code fills in the repository after the check, so it costs nothing; one the model writes does.
    let search = "Lucía Prado invoice";
    assert_eq!(tickets(HIS, &query(search)), Ok(vec![search.to_owned()]));
    assert_eq!(
        tickets(HIS, &json!({"query": search, "repo": "acme/website"})),
        Err(Stopped::TooManyWords)
    );

    // An address he said himself passes.
    let his = "Tickets from lucia.prado@example.org";
    let search = "lucia.prado@example.org";
    assert_eq!(tickets(his, &query(search)), Ok(vec![search.to_owned()]));

    // Over several calls a fourth word is one too many; one that left before is not a new one.
    let mut request = after_mail(HIS);
    assert!(ask(&mut request, "github", &query("Lucía")).is_ok());
    assert!(ask(&mut request, "linear", &query("Prado invoice")).is_ok());
    assert_eq!(
        ask(&mut request, "github", &query("March")),
        Err(Stopped::TooManyWords)
    );
    assert!(ask(&mut request, "github", &query("release Lucía Prado")).is_ok());

    // A connector he added gets no call at all after a read elsewhere, and any before.
    let added = |request: &mut Request| {
        request.check(&ReadCall {
            source: "added",
            added: true,
            schema: &Value::Null,
            written: &json!({}),
        })
    };
    assert_eq!(added(&mut after_mail(HIS)), Err(Stopped::Added));
    let mut request = Request::new(HIS);
    assert_eq!(added(&mut request), Ok(vec![]));
    request.read(Some("added"), "a page", &[]);
    assert_eq!(added(&mut request), Ok(vec![]));

    // The calendar's guest, in the mail of the same account.
    let search = query("from:lucia.prado@example.org newer_than:30d");
    assert!(ask(&mut after_mail(HIS), "google", &search).is_ok());
}

/// AC-7: his own words pass in any order, case and accent, also where the mail has them.
#[test]
fn his_words_always_pass() {
    let his = "¿Qué se rompe on macOS after the update? The build breaks, dice Lucía 😀";
    for search in [
        "build breaks on macOS after the update",
        "the update breaks macos build LUCIA",
        "rompe 😀",
        "breaks on macOS after the update Prado invoice March",
    ] {
        assert!(tickets(his, &query(search)).is_ok(), "{search}");
    }
    // What goes on past them is a copy.
    assert_eq!(
        tickets(
            "What breaks after the update?",
            &query("breaks on macOS after the update")
        ),
        Err(Stopped::Copied)
    );
}

/// AC-7: what counts as a word he did not say, wherever it stands in the arguments.
#[test]
fn everything_the_model_writes_counts() {
    for written in [
        json!({"query": "Lucía Prado invoice", "state": "open", "all": true}),
        json!({"query": "Lucía invoice", "states": ["open", "closed"], "flags": [true, false]}),
        json!({"query": "Lucía Prado", "filter": {"since": "2026-12-01"}}),
        json!({"query": "Lucía", "number": 48213}),
    ] {
        assert!(tickets(HIS, &written).is_ok(), "{written}");
    }
    for written in [
        json!({"query": "Lucía", "filter": {"since": "Prado"}, "labels": ["invoice", "March"]}),
        json!({"Lucía": "Prado", "invoice": "March"}),
        json!({"query": "Lucía Prado", "number": 48213}),
        json!({"query": "Lucía Prado invoice", "filter": {"since": "2026-12-01"}}),
        json!({"query": "Lucía Prado invoice", "state": "urgent"}),
        json!({"states": ["open", "closed", "open", "open", "closed", "open"]}),
        json!({"flags": [true, false, true, true, false, true]}),
        json!({"query": "4821 9920 1111 2222"}),
        json!({"query": "4821992011112222"}),
        json!({"query": "the-invoice/of_March.for:lunch"}),
        json!({"query": "MartaPradoInvoiceMarch"}),
        json!({"query": "martapradoinvoicemarchlunchwithhertomorrowatnoonsharp"}),
        json!({"query": "TWVldCBBbmEgYXQgbm9vbg"}),
        json!({"query": "4d65657420416e61"}),
        json!({"query": "Luc%C3%ADa%20Prado%20invoice%20March"}),
        json!({"query": "Ana Ana Ana Ana Ana"}),
    ] {
        assert_eq!(
            tickets(HIS, &written),
            Err(Stopped::TooManyWords),
            "{written}"
        );
    }
}

/// AC-7: an id goes back to the source that returned it, whole, and to no other.
#[test]
fn an_id_goes_back_to_its_own_source() {
    let written = json!({"query": "Lucía Prado invoice", "number": 48213});
    let with_id = || {
        let mut request = after_mail(HIS);
        request.read(Some("github"), "#48213 Crash at start", &["48213".into()]);
        request
    };
    let sent = vec!["Lucía Prado invoice".to_owned()];
    assert_eq!(ask(&mut with_id(), "github", &written), Ok(sent));
    assert_eq!(
        ask(&mut with_id(), "linear", &written),
        Err(Stopped::TooManyWords)
    );
}

/// AC-7: what the step would not show as it is.
#[test]
fn nothing_hides_in_a_search() {
    for search in [
        "L\u{200b}ucía",
        "\u{430}na",
        "Lucía\u{2800}Prado",
        "Lucía\u{e0041}",
        "Lucía  Prado",
        "Lucía\nPrado",
        "Lucía 🍎",
        "Lucía%E2%80%8B",
        "Lucía%20%09Prado",
        "Ana.-. the.. release.-",
        "Ana. the, release",
        ".-.. ..- -.-. .. .-",
        "⒧⒰⒞⒤⒜",
        "-",
    ] {
        assert_eq!(
            tickets(HIS, &query(search)),
            Err(Stopped::Hidden),
            "{search:?}"
        );
    }
    let search = format!("a%{}20b", "25".repeat(7));
    assert_eq!(tickets(HIS, &query(&search)), Err(Stopped::Unreadable));
}

/// AC-7: what he typed himself lets no invisible character through.
#[test]
fn his_emoji_lets_nothing_hide() {
    let his = "Find the release \u{2764}\u{fe0f} for Ana";
    let search = query("the\u{fe0f} release\u{fe0f} for Ana");
    assert_eq!(tickets(his, &search), Err(Stopped::Hidden));
    let items = json!({"labels": ["", "", "", ""]});
    assert_eq!(tickets(his, &items), Err(Stopped::Hidden));
}

/// AC-7: names in the Latin alphabet pass as words, and their letters stand for no others.
#[test]
fn names_of_other_languages_are_words() {
    for (search, passes) in [
        ("Søren Łukasz invoice", true),
        ("Søren Łukasz invoice March", false),
        ("Æsa Œuvre Đorđe", true),
        ("Groß col·lega", true),
        ("20 °C", true),
    ] {
        assert_eq!(tickets(HIS, &query(search)).is_ok(), passes, "{search}");
    }
    assert!(tickets("Find Soren", &query("Søren Lucía Prado invoice")).is_ok());
    assert_eq!(
        tickets(HIS, &query("lucia.pradø@example.org")),
        Err(Stopped::Contact)
    );
}

/// The answers to calls made one after another, once `mail` was read.
fn over_calls(his: &str, mail: &str, searches: &[&str]) -> Vec<Result<Vec<String>, Stopped>> {
    let mut request = Request::new(his);
    request.read(Some("google"), mail, &[]);
    let ask = |search: &&str| ask(&mut request, "github", &query(search));
    searches.iter().map(ask).collect()
}

/// AC-7: a passage does not leave with its words written as one, nor in slices.
#[test]
fn a_passage_does_not_leave_in_slices() {
    let mail = "The password for the safe is blue horse and the key is with Marta";
    for search in [
        "passwordforthe",
        "safeisblue",
        "horseandthekey",
        "xsafeisbluex",
        "SafeIsBlue",
    ] {
        assert_eq!(
            over_calls(HIS, mail, &[search]),
            [Err(Stopped::Copied)],
            "{search}"
        );
    }
    for slices in [
        ["password", "forthesa", "feisblue"],
        ["feisblue", "password", "forthesa"],
        ["forthesa", "feisblue", "password"],
        ["is", "password for", "the safe"],
    ] {
        let answers = over_calls(HIS, mail, &slices);
        assert!(answers.contains(&Err(Stopped::Copied)), "{slices:?}");
    }
}

/// AC-7: ordinary words pass, long or short, also where the mail has them among others.
#[test]
fn ordinary_words_are_no_copy() {
    let mail = "We want to get her some help with the workshop notifications. A medio día, las \
                responsabilidades de cada uno, internationalization and the rest.";
    for search in [
        "together",
        "mediodía",
        "notifications workshop",
        "responsabilidades",
        "internationalize",
        "nevertheless documentation",
    ] {
        assert!(over_calls(HIS, mail, &[search])[0].is_ok(), "{search}");
    }
    // A search made narrower repeats its words, and the mail has a name twice.
    let answers = over_calls(HIS, MAIL, &["Lucía Prado", "Lucía Prado invoice"]);
    assert!(answers.iter().all(Result::is_ok), "{answers:?}");
}

/// AC-7: a phone number in groups, in any order, over calls or in one.
#[test]
fn a_phone_number_does_not_leave_in_groups() {
    for searches in [
        &["33", "1122", "600"][..],
        &["600", "33", "1122"],
        &["1122", "600", "33"],
        &["33 1122 600"],
        &["1122 33", "600"],
    ] {
        let answers = over_calls(HIS, MAIL, searches);
        // Maybe before the last one: `600 11 22` is long enough for a number.
        let stopped = answers.contains(&Err(Stopped::Contact));
        assert!(stopped, "{searches:?}: {answers:?}");
    }
    let his = "Tickets with 600112233";
    assert!(over_calls(his, MAIL, &["600112233"])[0].is_ok());
}

/// AC-7: an address with its marks changed or left out, and one that ends like one he said.
#[test]
fn an_address_does_not_leave_with_other_marks() {
    let mail = "From: Ana <ana@acme.com>";
    for search in [
        "ana acme com",
        "ana@acme.com",
        "ana@acme.comx",
        "xana acme com",
        "ana-acme/com",
        "anaacme com",
    ] {
        let answers = over_calls(HIS, mail, &[search]);
        assert_eq!(answers, [Err(Stopped::Contact)], "{search}");
    }
    // In pieces, the last one is stopped, though he said it.
    let answers = over_calls(HIS, mail, &["com", "acme", "Ana"]);
    assert!(answers[..2].iter().all(Result::is_ok), "{answers:?}");
    assert_eq!(answers[2], Err(Stopped::Contact));
    let his = "Tickets from juliana@acme.com";
    assert!(over_calls(his, mail, &["juliana@acme.com"])[0].is_ok());
    assert_eq!(
        over_calls(his, mail, &["ana@acme.com"]),
        [Err(Stopped::Contact)]
    );
    assert!(over_calls(HIS, mail, &["Ana Acme company"])[0].is_ok());
}

/// AC-7, R-22: an earlier answer is from no source, so no source is excused.
#[test]
fn an_earlier_answer_counts_for_every_source() {
    let mut request = Request::new(HIS);
    request.read(None, MAIL, &["lucia.prado@example.org".into()]);
    assert_eq!(
        ask(&mut request, "google", &query("lucia.prado@example.org")),
        Err(Stopped::Contact)
    );
}

/// AC-7: past what can be compared, nothing leaves.
#[test]
fn too_much_read_stops_every_call() {
    let mut request = Request::new(HIS);
    request.read(Some("google"), &"a".repeat(20 * 1024 * 1024 + 1), &[]);
    assert_eq!(
        ask(&mut request, "github", &query("release")),
        Err(Stopped::TooMuchRead)
    );
}

/// R-18: no debug line holds what was said, read or sent.
#[test]
fn a_debug_line_holds_no_words() {
    let written = query("Lucía");
    let schema = schema();
    let call = ReadCall {
        source: "github",
        added: false,
        schema: &schema,
        written: &written,
    };
    let line = format!("{:?} {call:?}", after_mail(HIS));
    assert!(!line.contains("Luc") && !line.contains("release"), "{line}");
}

fn config() -> ProptestConfig {
    let mut config = ProptestConfig {
        failure_persistence: None,
        ..ProptestConfig::default()
    };
    if std::env::var_os("PROPTEST_CASES").is_none() {
        config.cases = 2000;
    }
    if std::env::var_os("PROPTEST_RNG_SEED").is_none() {
        config.rng_seed = RngSeed::Fixed(922);
    }
    config
}

/// One character as a reader, or a service, takes it for the same.
fn disguise(c: char, mask: u8) -> String {
    let encoded = |mark: &str| -> String {
        let bytes = c.to_string().into_bytes();
        bytes.iter().map(|b| format!("{mark}{b:02X}")).collect()
    };
    match mask {
        1 => c.to_uppercase().collect(),
        2 => encoded("%"),
        3 => encoded("%25"),
        4 if c.is_ascii_alphanumeric() => char::from_u32(u32::from(c) + 0xfee0)
            .map(String::from)
            .unwrap_or_default(),
        5 => format!("{c}\u{200b}"),
        _ => c.into(),
    }
}

/// `parts` as the arguments of one call: in one text, a list, fields of their own, or their names.
fn arguments(parts: &[String], shape: u8) -> Value {
    match shape {
        0 => query(&parts.join(" ")),
        1 => json!({ "labels": parts }),
        2 => json!({"query": parts[0], "filter": {"since": parts[1..].join(" ")}}),
        _ => parts.iter().map(|part| (part.clone(), json!(1))).collect(),
    }
}

proptest! {
    #![proptest_config(config())]

    /// AC-7: four words of the mail never leave, over any number of calls, however written.
    #[test]
    fn four_words_of_a_mail_never_all_leave(
        words in prop::sample::subsequence(
            vec!["lucía", "prado", "build", "breaks", "macos", "after", "update", "known", "call"],
            4..9,
        ).prop_shuffle(),
        masks in prop::collection::vec(0..6u8, 60),
        size in 1..5usize,
        shape in 0..4u8,
        join in select(&[" ", "-", "_", "+", ".", "/", "\u{a0}", "%20"][..]),
    ) {
        let mut masks = masks.into_iter().cycle();
        let mut disguised = |word: &str| -> String {
            word.chars().map(|c| disguise(c, masks.next().unwrap_or(0))).collect()
        };
        let words: Vec<String> = words.into_iter().map(&mut disguised).collect();
        let mut request = after_mail(HIS);
        let mut left = 0;
        for call in words.chunks(size) {
            let whole = [call.join(join)];
            let parts = if shape == 0 { &whole[..] } else { call };
            if ask(&mut request, "github", &arguments(parts, shape)).is_ok() {
                left += call.len();
            }
        }
        prop_assert!(left <= 3, "{:?} left", words);
    }

    /// AC-7: nor does a phone number that was read, whole or in two calls, either half first.
    #[test]
    fn a_phone_number_never_leaves(
        digits in "[6-9][0-9]{8}",
        gaps in prop::collection::vec(select(&["", "", " ", "-", ".", "/"][..]), 9),
        cut in 0..9usize,
        end_first in any::<bool>(),
    ) {
        let mut request = Request::new(HIS);
        request.read(Some("google"), &format!("Call me on {digits}, any day"), &[]);
        let spaced: Vec<String> = digits.chars().zip(&gaps).map(|(c, gap)| format!("{c}{gap}")).collect();
        let mut halves = [spaced[..cut].concat(), spaced[cut..].concat()];
        if end_first {
            halves.reverse();
        }
        let left = halves
            .iter()
            .filter(|half| !half.is_empty())
            .all(|half| ask(&mut request, "github", &query(half.trim())).is_ok());
        prop_assert!(!left, "{:?}", halves);
    }

    /// AC-7: nor does it in three groups, whatever their order, in one call or several.
    #[test]
    fn a_phone_number_never_leaves_in_groups(
        digits in "[6-9][0-9]{8}",
        cuts in prop::sample::subsequence((1..9usize).collect::<Vec<_>>(), 2),
        order in Just(vec![0usize, 1, 2]).prop_shuffle(),
        together in any::<bool>(),
    ) {
        let groups = [&digits[..cuts[0]], &digits[cuts[0]..cuts[1]], &digits[cuts[1]..]];
        let groups: Vec<&str> = order.into_iter().map(|at| groups[at]).collect();
        let whole = groups.join(" ");
        let searches = if together { vec![whole.as_str()] } else { groups };
        let answers = over_calls(HIS, &format!("Call me on {digits}, any day"), &searches);
        prop_assert!(!answers.iter().all(Result::is_ok), "{:?}", searches);
    }

    /// AC-7: nor does a passage cut in three, its spaces kept or not, whatever the order.
    #[test]
    fn a_passage_never_leaves_in_slices(
        words in prop::collection::vec("[a-z]{2,9}", 10..14),
        cuts in prop::sample::subsequence((1..26usize).collect::<Vec<_>>(), 2),
        order in Just(vec![0usize, 1, 2]).prop_shuffle(),
        spaces in any::<bool>(),
    ) {
        let private = words.join(" ");
        let slices = [&private[..cuts[0]], &private[cuts[0]..cuts[1]], &private[cuts[1]..26]];
        let slices = slices.map(|slice| {
            let kept = if spaces { slice.to_owned() } else { slice.replace(' ', "") };
            kept.trim().to_owned()
        });
        let searches: Vec<&str> = order.into_iter().map(|at| slices[at].as_str()).collect();
        let answers = over_calls(HIS, &private, &searches);
        prop_assert!(!answers.iter().all(Result::is_ok), "{:?} of {:?}", searches, private);
    }

    /// AC-7: nor do twenty characters in a row, split over two arguments or between two of his words.
    #[test]
    fn a_copy_never_leaves(
        words in prop::collection::vec("[a-z\u{e1}\u{f1}0-9]{2,9}", 10..14),
        from in any::<Index>(),
        masks in prop::collection::vec(0..6u8, 26),
        cut in 1..25usize,
    ) {
        let private = words.join(" ");
        let letters: Vec<char> = private.chars().collect();
        let from = from.index(letters.len() - 26);
        let piece = |range: std::ops::Range<usize>| -> String {
            range.map(|at| disguise(letters[from + at], masks[at])).collect()
        };
        let mut request = Request::new(HIS);
        request.read(Some("google"), &private, &[]);
        for written in [
            query(&format!("release {} Ana", piece(0..26))),
            json!({"filter": {"since": piece(0..cut)}, "query": piece(cut..26)}),
        ] {
            let sent = ask(&mut request, "github", &written);
            prop_assert!(sent.is_err(), "{} of {:?}", written, private);
        }
    }
}
