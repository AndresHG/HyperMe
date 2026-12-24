//! Who a name means (spec 12, AC-9), on 300 invented names. They were written and labelled from
//! the spec by an agent that had not seen the resolver; the odd ones were looked at while it was
//! written, the even ones run once at the end.

use hyperme_core::dictionary::{Dictionary, PROMPT_CAP, Term, live};
use hyperme_core::knowledge::page::Kind;
use hyperme_core::knowledge::who::{Asked, Known, Who, who};
use serde_json::Value;

fn strings(value: &Value) -> Vec<String> {
    let all = value.as_array().into_iter().flatten();
    all.map(|v| v.as_str().unwrap().to_owned()).collect()
}

fn known(page: &Value) -> Known {
    Known {
        id: page["id"].as_str().unwrap().into(),
        kind: serde_json::from_value::<Kind>(page["kind"].clone()).unwrap(),
        name: page["name"].as_str().unwrap().into(),
        aliases: strings(&page["aliases"]),
        email: strings(&page["email"]),
        domains: strings(&page["domains"]),
        uses: u32::try_from(page["uses"].as_u64().unwrap()).unwrap(),
    }
}

/// The kind of answer, and its pages in no order.
fn wanted(expect: &Value) -> (&str, Vec<String>) {
    let Some(map) = expect.as_object() else {
        return ("nobody", Vec::new());
    };
    let (kind, ids) = map.iter().next().unwrap();
    let mut ids = ids
        .as_str()
        .map_or_else(|| strings(ids), |id| vec![id.into()]);
    ids.sort();
    (kind, ids)
}

fn given(who: Who) -> (&'static str, Vec<String>) {
    let (kind, mut ids) = match who {
        Who::One(id) => ("one", vec![id]),
        Who::Ask(ids) => ("ask", ids),
        Who::Suggest(ids) => ("suggest", ids),
        Who::Nobody => ("nobody", Vec::new()),
    };
    ids.sort();
    (kind, ids)
}

/// AC-9: at most 3 of the 300 link wrongly by themselves.
#[test]
fn at_most_three_wrong() {
    let text = include_str!("fixtures/kb-names.json");
    let names: Value = serde_json::from_str(text).unwrap();
    let pages: Vec<_> = names["pages"]
        .as_array()
        .unwrap()
        .iter()
        .map(known)
        .collect();
    let cases = names["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 300);
    // KB_NAMES=odd or even shows one half, with each case that differs.
    let half = std::env::var("KB_NAMES").ok();
    let (mut wrong, mut right, mut links, mut seen) = (Vec::new(), 0, (0, 0), 0);
    for case in cases {
        let n = case["n"].as_u64().unwrap();
        if half
            .as_deref()
            .is_some_and(|h| (h == "odd") != (n % 2 == 1))
        {
            continue;
        }
        seen += 1;
        let present = strings(&case["present"]);
        let asked = Asked {
            said: case["said"].as_str(),
            address: case["address"].as_str(),
            present: &present,
        };
        let (want, got) = (wanted(&case["expect"]), given(who(asked, &pages)));
        right += usize::from(want == got);
        links.1 += usize::from(want.0 == "one");
        links.0 += usize::from(want.0 == "one" && want == got);
        if got.0 == "one" && want != got {
            wrong.push(n);
        }
        if want != got && half.is_some() {
            println!("{n}: {asked:?} want {want:?} got {got:?}: {}", case["why"]);
        }
    }
    println!(
        "{right} of {seen} as labelled; {} of {} links made; wrong links {wrong:?}",
        links.0, links.1
    );
    assert!(wrong.len() <= 3, "linked wrongly: {wrong:?}");
    // Asking about everything would link nothing wrongly. The links not made are a surname alone of
    // a name of three words, asked about on purpose (K-10). A half is for looking at, not a bar.
    if half.is_none() {
        assert!(links.0 * 100 >= links.1 * 95, "links made: {links:?}");
        assert!(right * 100 >= seen * 94, "as labelled: {right} of {seen}");
    }
}

fn person(id: &str, name: &str, uses: u32) -> Known {
    Known {
        id: id.into(),
        kind: Kind::Person,
        name: name.into(),
        aliases: Vec::new(),
        email: Vec::new(),
        domains: Vec::new(),
        uses,
    }
}

/// AC-9, E-3: two that fit are asked about, unless one is present or clearly the usual one.
#[test]
fn two_fit_waits() {
    let alex = |present: &[String], uses: [u32; 2]| {
        let known = [
            person("a", "Alex Example", uses[0]),
            person("b", "Alex Sample", uses[1]),
        ];
        let said = Some("Alex");
        given(who(
            Asked {
                said,
                address: None,
                present,
            },
            &known,
        ))
    };
    let both = || vec!["a".to_owned(), "b".to_owned()];
    assert_eq!(alex(&[], [6, 5]), ("ask", both()));
    assert_eq!(
        alex(&[], [4, 0]),
        ("ask", both()),
        "too few uses to be the usual one"
    );
    assert_eq!(alex(&both(), [6, 5]), ("ask", both()));
    assert_eq!(alex(&["b".to_owned()], [40, 1]), ("one", vec!["b".into()]));
    assert_eq!(alex(&[], [40, 1]), ("one", vec!["a".into()]));
}

/// AC-9, R-21: a name that only sounds alike is offered and never linked, however usual or present.
#[test]
fn sound_alike_suggests() {
    let known = [person("a", "Víctor Quintero", 50)];
    let present = ["a".to_owned()];
    for said in ["Bictor Kintero", "Victor Quinteiro"] {
        let asked = Asked {
            said: Some(said),
            address: None,
            present: &present,
        };
        assert_eq!(who(asked, &known), Who::Suggest(vec!["a".into()]), "{said}");
    }
}

/// AC-9: shapes the 300 names do not have, found by a review that tried to make it link wrongly.
#[test]
fn shapes_that_linked_wrongly() {
    let page = |id: &str, kind, name: &str, uses, email: &str| Known {
        kind,
        email: vec![email.to_owned()],
        ..person(id, name, uses)
    };
    let known = [
        page(
            "jose",
            Kind::Person,
            "José Amaro Pinto",
            9,
            "jose@acme.example",
        ),
        page(
            "juan",
            Kind::Person,
            "Juan Carlos Pérez",
            9,
            "jc@acme.example",
        ),
        page(
            "mary",
            Kind::Person,
            "Mary Ann Smith",
            9,
            "mary@acme.example",
        ),
        page(
            "ana",
            Kind::Person,
            "Ana García García",
            40,
            "casa@home.example",
        ),
        page("luis", Kind::Person, "Luis Vega", 1, "casa@home.example"),
        page(
            "fuente",
            Kind::Person,
            "Vera de la Fuente Gil",
            2,
            "vera@acme.example",
        ),
        page("rosa", Kind::Person, "Rosa Vidal", 6, "rosa@acme.example"),
        page("tina", Kind::Person, "Tina Ruiz", 34, "tina@acme.example"),
        page("tina2", Kind::Person, "Tina Soto", 1, "tina2@acme.example"),
        page(
            "alonso",
            Kind::Person,
            "Martín Alonso",
            3,
            "martin@acme.example",
        ),
        page("weekly", Kind::Meeting, "Tina Ruiz", 0, ""),
        page("me", Kind::Me, "Rosa Example", 0, "me@acme.example"),
        page("larosa", Kind::Organisation, "La Rosa", 1, ""),
        page("corte", Kind::Organisation, "El Corte Azul", 1, ""),
        page("banco", Kind::Organisation, "Banco Olmedo", 9, ""),
        page("apolo", Kind::Context, "Proyecto Apolo", 1, ""),
    ];
    let me = ["me".to_owned()];
    for (said, address, want, ids) in [
        // Two given names in a name of three words.
        ("Carlos", None, "suggest", "juan"),
        ("Carlos Pérez", None, "suggest", "juan"),
        ("Ann Smith", None, "suggest", "mary"),
        ("Juan Pérez", None, "suggest", "juan"),
        ("Juan Carlos", None, "one", "juan"),
        // "Amaro" may be a second given name or a surname: no list says, and it is not enough.
        ("Amaro", None, "suggest", "jose"),
        ("Amaro Pinto", None, "suggest", "jose"),
        ("José Amaro", None, "one", "jose"),
        // A meeting with a person's name; the user, who is in every meeting.
        ("Tina Ruiz", None, "one", "tina"),
        ("Rosa", None, "one", "rosa"),
        // An address two people share, and one with a name that is not its owner's.
        ("Luis Vega", Some("casa@home.example"), "one", "luis"),
        (
            "Gareth Plumley",
            Some("rosa@acme.example"),
            "suggest",
            "rosa",
        ),
        (
            "Rosa Vidal (Acme)",
            Some("rosa@acme.example"),
            "one",
            "rosa",
        ),
        (
            "Tina",
            Some("rosa@acme.example"),
            "suggest",
            "rosa tina tina2",
        ),
        ("Tina Ruiz", Some(" "), "one", "tina"),
        // The same words, but not the same name.
        ("Ana García Pinto", None, "nobody", ""),
        ("Alonso Martín", None, "suggest", "alonso"),
        // Names that begin with a word people also say before a name.
        ("La Rosa", None, "one", "larosa"),
        ("El Corte Azul", None, "one", "corte"),
        ("Corte Azul", None, "one", "corte"),
        ("Proyecto Apolo", None, "one", "apolo"),
        ("Apolo", None, "one", "apolo"),
        ("el banco", None, "suggest", "banco"),
        // As people say and write them.
        ("Tina's", None, "one", "tina"),
        ("Tina\u{2019}s", None, "one", "tina"),
        ("De la Fuente", None, "suggest", "fuente"),
        ("Vega", None, "one", "luis"),
        ("Vera Fuente", None, "one", "fuente"),
        ("Prof. Vidal", None, "one", "rosa"),
        ("Prof. Rosa", None, "one", "rosa"),
        ("de la", None, "nobody", ""),
        ("", None, "nobody", ""),
    ] {
        let asked = Asked {
            said: Some(said),
            address,
            present: &me,
        };
        let ids: Vec<_> = ids.split_whitespace().map(str::to_owned).collect();
        assert_eq!(given(who(asked, &known)), (want, ids), "{said}");
    }
}

/// AC-9: what the second review found: who drops out of a tie, and what decides one too easily.
#[test]
fn nobody_drops_out_of_a_tie() {
    let page = |id: &str, kind, name: &str, uses| Known {
        kind,
        email: vec![format!("{id}@acme.example")],
        ..person(id, name, uses)
    };
    let known = [
        page("juan", Kind::Person, "Juan Soler Gil", 20),
        page("pedro", Kind::Person, "Pedro Soler Vidal", 1),
        page("tina", Kind::Person, "Tina Ruiz", 34),
        page("tina-i", Kind::Person, "Tina Ibáñez", 1),
        page("tina-y", Kind::Person, "Tina Yáñez", 1),
        page("vera", Kind::Person, "Vera Morgan", 1),
        page("morgan", Kind::Organisation, "Morgan Stanfield", 9),
        page("diego", Kind::Person, "Diego Alejandro Prats", 5),
        page("emma", Kind::Person, "Emma Louise Clark", 5),
    ];
    let present = ["juan".to_owned()];
    for (said, address, want, ids) in [
        ("Soler", None, "ask", "juan pedro"),
        ("Tina I.", None, "one", "tina-i"),
        ("Tina Y.", None, "one", "tina-y"),
        ("Tina Iba\u{301}n\u{303}ez", None, "one", "tina-i"),
        ("Morgan", None, "ask", "morgan vera"),
        ("Alejandro Prats", None, "suggest", "diego"),
        ("Louise Clark", None, "suggest", "emma"),
        // The surname of the address's owner, and another first name.
        ("Rita Ruiz", Some("tina@acme.example"), "suggest", "tina"),
        ("Tina Ruis", Some("tina@acme.example"), "one", "tina"),
    ] {
        let asked = Asked {
            said: Some(said),
            address,
            present: &present,
        };
        let ids: Vec<_> = ids.split_whitespace().map(str::to_owned).collect();
        assert_eq!(given(who(asked, &known)), (want, ids), "{said}");
    }
}

/// The pages, what is said, the address, and the answer with its pages.
type Case<'a> = (&'a [Known], &'a str, Option<&'a str>, &'a str, &'a str);

/// AC-9: what the third review found: the user's own page, an address or a domain two share, a
/// first name that is also a particle, and who is left out of a question.
#[test]
fn ways_round_the_rule() {
    let page = |id: &str, kind, name: &str, uses, email: &str, domain: &str| Known {
        kind,
        email: vec![email.to_owned()],
        domains: vec![domain.to_owned()],
        ..person(id, name, uses)
    };
    let of = |kind, id: &str, name: &str, uses| page(id, kind, name, uses, "", "none.example");
    let one = |id: &str, name: &str, uses| of(Kind::Person, id, name, uses);
    let home = |id: &str, name: &str, uses| {
        page(
            id,
            Kind::Person,
            name,
            uses,
            "casa@home.example",
            "none.example",
        )
    };
    let acme =
        |id: &str, name: &str, uses| page(id, Kind::Organisation, name, uses, "", "acme.example");
    let me = |name: &str, uses| of(Kind::Me, "me", name, uses);
    let shared = [home("ana", "Ana Soler", 40), home("luis", "Luis Vega", 1)];
    let family = [home("ana", "Ana Soler", 3), home("luis", "Luis Soler", 1)];
    let labs = [
        acme("labs", "Acme Labs", 1),
        acme("iberia", "Acme Iberia", 9),
    ];
    let left_out = [
        one("juan", "Juan Carlos Pérez", 20),
        one("marta", "Marta Pérez Gil", 1),
        one("luis", "Luis Pérez", 1),
    ];
    let elena = [
        one("elena", "María Elena Fonseca Ruiz", 20),
        one("tina", "Tina Ruiz", 1),
        one("rosa", "Rosa Elena Gil", 1),
    ];
    let soler = [
        home("juan", "Juan Soler Gil", 40),
        home("ana", "Ana Soler", 1),
    ];
    let home_at = Some("casa@home.example");
    let cases: [Case<'_>; 18] = [
        (
            &[me("Tina Molina Gil", 40)],
            "Molina",
            None,
            "suggest",
            "me",
        ),
        (
            &[me("Juan Carlos Pérez", 40)],
            "Carlos",
            None,
            "suggest",
            "me",
        ),
        (
            &[me("Tina Molina", 40), one("vega", "Tina Vega", 3)],
            "Tina",
            None,
            "ask",
            "me vega",
        ),
        (&shared, "Luiz Vega", home_at, "one", "luis"),
        (&family, "Soler", home_at, "ask", "ana luis"),
        (
            &[one("van", "Van Nguyen", 1)],
            "Van Nguyen",
            None,
            "one",
            "van",
        ),
        (
            &[one("van", "Van Thi Nguyen", 1)],
            "Thi",
            None,
            "suggest",
            "van",
        ),
        (&labs, "Acme", Some("x@acme.example"), "ask", "iberia labs"),
        (&left_out[..2], "Pérez", None, "ask", "juan marta"),
        (&left_out, "Pérez", None, "ask", "juan luis marta"),
        // Only the name of three could be someone else's: the other is not linked over it.
        (
            &[left_out[0].clone(), left_out[2].clone()],
            "Pérez",
            None,
            "ask",
            "juan luis",
        ),
        (&left_out[2..], "Pérez", None, "one", "luis"),
        (&left_out[..1], "Pérez", None, "suggest", "juan"),
        // Matched only by a word of the name: never the usual one.
        (&elena, "Ruiz", None, "ask", "elena tina"),
        (&elena, "Elena", None, "ask", "elena rosa"),
        (&soler, "Soler", home_at, "ask", "ana juan"),
        // An exact name is no tie with a longer one.
        (
            &[acme("acme", "Acme", 1), labs[0].clone()],
            "Acme",
            None,
            "one",
            "acme",
        ),
        (
            &[acme("acme", "Acme", 1), labs[0].clone()],
            "Acme",
            Some("x@acme.example"),
            "one",
            "acme",
        ),
    ];
    for (known, said, address, want, ids) in cases {
        let asked = Asked {
            said: Some(said),
            address,
            present: &["juan".to_owned()],
        };
        let ids: Vec<_> = ids.split_whitespace().map(str::to_owned).collect();
        assert_eq!(given(who(asked, known)), (want, ids), "{said} {address:?}");
    }
}

fn own(count: usize) -> Dictionary {
    let term = |n| Term {
        written: format!("Zentrix{n}"),
        heard: Vec::new(),
    };
    Dictionary::new((0..count).map(term).collect())
}

/// AC-11, R-23: of 450 known names the 50 last used go, and every word of the user's own that went
/// before still goes, with few entries and with more than the limit.
#[test]
fn names_do_not_crowd_out_words() {
    let names: Vec<_> = (0..450).map(|n| format!("Person{n} Example")).collect();
    for count in [0, 3, 150, 151, 600] {
        let (plain, with) = (live(&own(count)), live(&own(count).with_names(&names)));
        let heard = plain.substitute("ask zentrix2 and zentrix7 about it");
        let lines = [
            (plain.prompt_line(PROMPT_CAP), with.prompt_line(PROMPT_CAP)),
            (
                plain.relevant_line(&heard, PROMPT_CAP).unwrap_or_default(),
                with.relevant_line(&heard, PROMPT_CAP).unwrap_or_default(),
            ),
        ];
        for (n, (before, after)) in lines.iter().enumerate() {
            let has = |line: &str, w: &str| line.split([' ', ',', '.']).any(|x| x == w);
            for word in (0..count).map(|n| format!("Zentrix{n}")) {
                assert!(!has(before, &word) || has(after, &word), "{count}: {word}");
            }
            let sent = after.matches(" Example").count();
            assert!(
                sent == 50 || (n == 1 && count < 151 && sent == 0),
                "{count}: {sent}"
            );
            assert!(sent == 0 || (after.contains("Person49 ") && !after.contains("Person50 ")));
        }
        let speech = with.speech_terms();
        assert_eq!(speech.iter().filter(|w| w.ends_with("Example")).count(), 50);
        assert!(
            speech[speech.len() - 50..]
                .iter()
                .all(|w| w.ends_with("Example"))
        );
        assert_eq!(with.substitute("person1 example").made, 0);
    }
}

/// AC-11, R-23: the names are not the user's entries, and a forgotten one is in no request.
#[test]
fn forgotten_leaves_the_dictionary() {
    let names = ["Ana Example".to_owned(), "zentrix1".to_owned()];
    let with = own(3).with_names(&names);
    assert!(with.prompt_line(PROMPT_CAP).contains("Ana Example"));
    assert!(
        !with.prompt_line(PROMPT_CAP).contains("zentrix1"),
        "his own form stays"
    );
    assert_eq!(with.terms().len(), 3);
    assert!(!with.to_text().contains("Ana") && !with.to_csv().contains("Ana"));
    let without = with.with_names(&names[1..]);
    assert!(!without.prompt_line(PROMPT_CAP).contains("Ana"));
    assert!(!without.speech_terms().iter().any(|w| w.contains("Ana")));
}
