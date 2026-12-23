//! Who a name means (spec 12, AC-9), on 300 invented names. They were written and labelled from
//! the spec by an agent that had not seen the resolver; the odd ones were looked at while it was
//! written, the even ones run once at the end.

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
    // Asking about everything would link nothing wrongly. The 13 links not made are all a surname
    // said alone, which is asked about on purpose: it may be a second given name.
    assert!(links.0 * 100 >= links.1 * 91, "links made: {links:?}");
    assert!(right * 100 >= seen * 92, "as labelled: {right} of {seen}");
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
        ("Vera Fuente", None, "one", "fuente"),
        ("Prof. Vidal", None, "suggest", "rosa"),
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
