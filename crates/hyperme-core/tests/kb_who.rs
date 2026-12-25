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
    let (mut unlinked, mut offers) = (Vec::new(), Vec::new());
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
        if want != got {
            let list = match (want.0, got.0) {
                (_, "one") => &mut wrong,
                ("one", _) => &mut unlinked,
                _ => &mut offers,
            };
            list.push(n);
        }
        if want != got && half.is_some() {
            println!("{n}: {asked:?} want {want:?} got {got:?}: {}", case["why"]);
        }
    }
    println!(
        "{right} of {seen} as labelled; {} of {} links made; wrong links {wrong:?}",
        links.0, links.1
    );
    // AC-9 allows 3.
    assert!(wrong.is_empty(), "linked wrongly: {wrong:?}");
    // Each answer that is not as labelled, so that none hides behind another: a link not made, and
    // an offer with too few or too many. A change here is made one case at a time, with its reason
    // in docs/results/2026-12-24-knowledge-names.md.
    if half.is_none() {
        assert_eq!(unlinked, [24, 36, 60, 174, 198, 246, 286], "links not made");
        assert_eq!(
            offers,
            [20, 63, 104, 164, 250, 280, 281, 290, 299],
            "offers"
        );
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
    // Four times as many uses, not two or three.
    assert_eq!(alex(&[], [11, 3]), ("ask", both()));
    assert_eq!(alex(&[], [12, 3]), ("one", vec!["a".to_owned()]));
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
        page("taller", Kind::Organisation, "Taller Olmedo", 9, ""),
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
        ("el taller", None, "suggest", "taller"),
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

/// AC-9: what the fourth review found: words round a name that change whom it means, who else fits
/// as well, and an address or a domain that says less than it seems.
#[test]
fn words_round_a_name() {
    let one = |id: &str, name: &str, uses| person(id, name, uses);
    let at = |id: &str, name: &str, email: &str| Known {
        email: vec![email.to_owned()],
        ..person(id, name, 1)
    };
    let firm = |id: &str, name: &str, domain: &str| Known {
        kind: Kind::Organisation,
        domains: vec![domain.to_owned()],
        ..person(id, name, 0)
    };
    let bobs = [
        one("example", "Robert Example", 1),
        one("sample", "Robert Sample", 9),
    ];
    let alex = [one("alex", "Alex Example", 1)];
    let rosas = [
        one("oscar", "Oscar de la Rosa", 1),
        one("rosa", "Rosa Vidal", 20),
    ];
    let vega = [one("vega", "Tina Vega", 1)];
    let juans = [
        one("carlos", "Juan Carlos Pérez", 40),
        one("gil", "Juan Pérez Gil", 1),
    ];
    let alexes = [
        one("b", "Alex B. Example", 40),
        one("soto", "Alex Example Soto", 1),
    ];
    let morgans = [
        firm("firm", "Morgan Stanfield", "morgan.example"),
        one("vera", "Vera Morgan", 9),
    ];
    let surname = [
        firm("firm", "Morgan", "morgan.example"),
        one("vera", "Vera Morgan", 9),
    ];
    let home = "casa@home.example";
    let cases: Vec<Case<'_>> = vec![
        // What is in brackets is left out, and what follows it is not.
        (&bobs, "Robert (Bob) Example", None, "one", "example"),
        (
            &bobs[1..],
            "Robert (Bob) Example",
            None,
            "suggest",
            "sample",
        ),
        (&alex, "Alex (Sample)", None, "suggest", "alex"),
        (&alex, "Alex Example (Acme)", None, "one", "alex"),
        // A surname with its particle is nobody's first name.
        (&rosas[1..], "De la Rosa", None, "nobody", ""),
        (&rosas, "De la Rosa", None, "one", "oscar"),
        (&rosas, "Rosa", None, "one", "rosa"),
        // Words that are also first names, and a family.
        (&alex, "Don Example", None, "suggest", "alex"),
        (&alex, "Example, Don", None, "suggest", "alex"),
        (&alex, "Don Alex", None, "one", "alex"),
        (&alex, "Mr. Example", None, "one", "alex"),
        (&alex, "Del Example", None, "suggest", "alex"),
        (&alex, "Van Example", None, "suggest", "alex"),
        (&vega, "los Vega", None, "suggest", "vega"),
        // Someone who may be meant as well does not drop out, however usual the other is.
        (&juans, "Juan Pérez", None, "ask", "carlos gil"),
        (&alexes, "Alex Example", None, "ask", "b soto"),
        // The company of the domain is not a person who fits, nor is half its name.
        (
            &morgans,
            "Morgan",
            Some("morgan@morgan.example"),
            "suggest",
            "firm vera",
        ),
        (
            &morgans[..1],
            "Morgan",
            Some("morgan@morgan.example"),
            "suggest",
            "firm",
        ),
        (
            &morgans,
            "Morgan Stanfield",
            Some("x@morgan.example"),
            "one",
            "firm",
        ),
        // Not even with the firm's whole name, when a person has it too.
        (
            &surname,
            "Morgan",
            Some("morgan@morgan.example"),
            "suggest",
            "firm vera",
        ),
        // More of a name than the page has is not somebody new.
        (&vega, "Tina Vega Gil", None, "suggest", "vega"),
        (
            &morgans[..1],
            "Morgan Stanfield Inc",
            None,
            "suggest",
            "firm",
        ),
    ];
    for (known, said, address, want, ids) in cases {
        let asked = Asked {
            said: Some(said),
            address,
            present: &["carlos".to_owned()],
        };
        let ids: Vec<_> = ids.split_whitespace().map(str::to_owned).collect();
        assert_eq!(given(who(asked, known)), (want, ids), "{said} {address:?}");
    }
    // At a shared address another name is another person, however near it is written.
    for (owner, said, same) in [
        ("María Soler", "Mario Soler", false),
        ("Julia Vega", "Julio Vega", false),
        ("Luis Vega", "Luisa Vega", false),
        ("Paul Vega", "Paula Vega", false),
        ("Daniel Ruiz", "Daniela Ruiz", false),
        ("Martín Alonso", "Alonso Vega", false),
        ("Tina James", "James Vega", false),
        ("Luis Vega", "Luiz Vega", true),
        ("Tina Ruiz", "Tina Ruis", true),
    ] {
        let known = [at("owner", owner, home)];
        let asked = Asked {
            said: Some(said),
            address: Some(home),
            present: &[],
        };
        let want = if same { "one" } else { "suggest" };
        assert_eq!(given(who(asked, &known)).0, want, "{said}");
    }
    // The O of an Irish surname is no initial.
    let asked = |said| Asked {
        said: Some(said),
        ..Asked::default()
    };
    assert_ne!(
        given(who(asked("O'Brien"), &[one("o", "Olivia Brien", 1)])).0,
        "one"
    );
    // Names in a mail come from strangers: a page of text is no name.
    let long = "alex ".repeat(5_000);
    assert_eq!(who(asked(&long), &alex), Who::Nobody);
}

/// AC-9: what the second look at those found: the same faults by another way of writing the name.
#[test]
fn the_same_by_another_way() {
    let one = |id: &str, name: &str, uses| person(id, name, uses);
    let firm = |id: &str, name: &str, domain: &str| Known {
        kind: Kind::Organisation,
        domains: vec![domain.to_owned()],
        ..person(id, name, 0)
    };
    let veras = [
        one("here", "Vera Carmen de la Fuente", 40),
        one("gil", "Vera de la Fuente Gil", 1),
    ];
    let juans = [
        one("here", "Juan Carlos Pérez", 40),
        one("gil", "Juan Pérez Gil", 1),
    ];
    let tina = [Known {
        email: vec!["casa@home.example".into()],
        ..one("tina", "Tina Vega", 1)
    }];
    let fuente = [Known {
        email: vec!["casa@home.example".into()],
        ..one("fuente", "Vera de la Fuente Gil", 1)
    }];
    let home = Some("casa@home.example");
    let acme = [firm("acme", "Acme", "acme.example")];
    let foods = [
        firm("here", "Tina Foods", "tina.example"),
        firm("drinks", "Tina Drinks", "tina.example"),
    ];
    let brackets = [
        firm("here", "Acme (Labs)", "none.example"),
        firm("iberia", "Acme (Iberia)", "none.example"),
    ];
    let sales = [one("sales", "Alex (Sales)", 1)];
    let hale = [one("hale", "Oliver Grantham-Hale", 1)];
    let paul = [one("paul", "Jean-Paul Martin", 1)];
    let cases: Vec<Case<'_>> = vec![
        (&veras, "Vera de la Fuente", None, "ask", "gil here"),
        (&veras, "Vera Fuente", None, "ask", "gil here"),
        (&juans, "J. Pérez", None, "ask", "gil here"),
        (&juans, "Juan P.", None, "ask", "gil here"),
        // At an address too, a word that may be another first name is one.
        (&tina, "Don Vega", home, "suggest", "tina"),
        (&tina, "Van Vega", home, "suggest", "tina"),
        (&tina, "Del Vega", home, "suggest", "tina"),
        (&tina, "Van", home, "suggest", "tina"),
        (&tina, "Vega", home, "one", "tina"),
        (&tina, "Mrs. Vega", home, "one", "tina"),
        (&fuente, "De la Fuente", home, "one", "fuente"),
        (&acme, "Van", Some("van@acme.example"), "suggest", "acme"),
        (&acme, "", Some("van@acme.example"), "one", "acme"),
        // Half the name two companies share says neither, though one is there.
        (
            &foods,
            "Tina",
            Some("tina@tina.example"),
            "ask",
            "drinks here",
        ),
        // Only the brackets tell them apart.
        (&brackets, "Acme (Iberia)", None, "one", "iberia"),
        (&sales, "Alex (Sales)", None, "one", "sales"),
        (&sales, "Alex (Sample)", None, "suggest", "sales"),
        // A surname of two words with a hyphen is one; a first name is not.
        (&hale, "Grantham-Hale", None, "one", "hale"),
        (&paul, "Paul", None, "suggest", "paul"),
        (&paul, "Paul Martin", None, "suggest", "paul"),
    ];
    for (known, said, address, want, ids) in cases {
        let asked = Asked {
            said: Some(said),
            address,
            present: &["here".to_owned()],
        };
        let ids: Vec<_> = ids.split_whitespace().map(str::to_owned).collect();
        assert_eq!(given(who(asked, known)), (want, ids), "{said} {address:?}");
    }
}

/// AC-9: what the third look found: a surname that is a first name too, half a first name, and
/// titles and brackets on either side.
#[test]
fn surnames_that_are_first_names() {
    let one = person;
    let alonsos = [
        one("here", "Juan Carlos Alonso", 40),
        one("vega", "Alonso Vega", 1),
    ];
    let paul = [one("paul", "Jean-Paul Martin", 40)];
    let jeans = [
        one("paul", "Jean-Paul Martin", 40),
        one("gil", "Jean Martin Gil", 1),
    ];
    let annes = [
        one("here", "Anne-Marie Louise Vega", 40),
        one("gil", "Anne-Marie Vega Gil", 1),
    ];
    let vera = [one("vera", "Vera de la Fuente", 1)];
    let hale = [one("hale", "Vera Grantham-Hale", 1)];
    let doctor = [one("juan", "Dr. Juan Carlos Pérez", 1)];
    let firm = [one("juan", "Juan Pérez Gil (Acme)", 1)];
    let don = [one("don", "Don Vega", 1)];
    let tina = [Known {
        email: vec!["casa@home.example".into()],
        ..one("tina", "Tina Vega", 1)
    }];
    let turned = [
        one("here", "Alonso Vega Gil", 40),
        one("gil", "Gil Alonso Vega", 1),
    ];
    let order = [
        one("four", "Carlos Juan Pérez Gil", 1),
        one("three", "Juan Pérez Carlos", 1),
    ];
    let rosa = [one("rosa", "Carlos de la Rosa", 1)];
    let long = [one("juan", "Don Juan Carlos Pérez", 1)];
    let home = Some("casa@home.example");
    let cases: Vec<Case<'_>> = vec![
        (&alonsos, "Alonso", None, "ask", "here vega"),
        (&alonsos, "Sr. Alonso", None, "ask", "here vega"),
        (&alonsos, "Alonso Vega", None, "one", "vega"),
        (&paul, "Jean Martin", None, "suggest", "paul"),
        (&paul, "Jean", None, "one", "paul"),
        (&paul, "Jean-Paul", None, "one", "paul"),
        (&jeans, "Jean Martin", None, "one", "gil"),
        (&annes, "Anne-Marie Vega", None, "ask", "gil here"),
        (&vera, "de la Fuente (Juan)", None, "suggest", "vera"),
        (&hale, "Grantham-Hale (Juan)", None, "suggest", "hale"),
        (&doctor, "Carlos", None, "suggest", "juan"),
        (&doctor, "Juan", None, "one", "juan"),
        (&firm, "Gil", None, "suggest", "juan"),
        (&firm, "Juan Pérez", None, "one", "juan"),
        (&don, "Don", None, "one", "don"),
        (&tina, "Vega (Alex)", home, "suggest", "tina"),
        (&tina, "Tina (Acme)", home, "one", "tina"),
        (&turned, "Gil Alonso Vega", None, "one", "gil"),
        // Said in another order it may be somebody else's name, when somebody else fits.
        (&order, "Carlos Juan Pérez", None, "ask", "four three"),
        (&rosa, "de la Rosa Carlos", None, "suggest", "rosa"),
        (&long, "Carlos", None, "suggest", "juan"),
    ];
    for (known, said, address, want, ids) in cases {
        let asked = Asked {
            said: Some(said),
            address,
            present: &["here".to_owned()],
        };
        let ids: Vec<_> = ids.split_whitespace().map(str::to_owned).collect();
        assert_eq!(given(who(asked, known)), (want, ids), "{said} {address:?}");
    }
}

/// AC-9: of two people, however alike, a way of saying one is never a link to the other, unless it
/// is the other's whole name. With the other in the meeting or the usual one it may be (E-3), but
/// not when it says a first name the other does not have.
#[test]
fn never_the_other_one() {
    let mut people: Vec<(Vec<&str>, Vec<&str>)> = Vec::new();
    let two = |all: [&'static str; 4]| -> Vec<Vec<&str>> {
        let one = all.iter().map(|a| vec![*a]);
        let pairs = all.iter().flat_map(|a| all.iter().map(|b| vec![*a, *b]));
        one.chain(pairs.filter(|p| p[0] != p[1])).collect()
    };
    // Rosa and Carlos are surnames as well.
    for given in two(["Juan", "Carlos", "Rosa", "Jean-Paul"]) {
        for surnames in two(["Pérez", "de la Rosa", "Grantham-Hale", "Carlos"]) {
            people.push((given.clone(), surnames));
        }
    }
    let name =
        |(given, surnames): &(Vec<&str>, Vec<&str>)| [&given[..], &surnames[..]].concat().join(" ");
    let initial = |word: &str| word.trim_start_matches("de la ").chars().next().unwrap();
    // One pair in 211; KB_NAMES=1/4 takes a quarter of them all, which is slow.
    let part = std::env::var("KB_NAMES").ok();
    let part = part.as_deref().and_then(|p| p.split_once('/'));
    let part = part.map(|(n, of)| (n.parse().unwrap(), of.parse().unwrap()));
    let (from, step): (usize, usize) = part.unwrap_or((0, 211));
    let (mut pairs, mut links, mut wrong) = (0, 0, Vec::new());
    for (n, a) in people.iter().enumerate() {
        let (given, surnames) = a;
        let (first, last) = (given[0], surnames[0]);
        let half = first.split('-').next().unwrap();
        // Each with the first name it says, if any.
        let ways = [
            (name(a), first),
            (first.to_owned(), first),
            (given.join(" "), first),
            (last.to_owned(), ""),
            (surnames.join(" "), ""),
            (format!("{first} {last}"), first),
            (format!("{half} {last}"), half),
            (format!("{first} {}", surnames.join(" ")), first),
            (format!("{first} {}.", initial(last)), first),
            (format!("{}. {last}", initial(first)), &first[..1]),
            (format!("{} {last}", given.join(" ")), first),
            (format!("Don {first}"), first),
            (format!("Sra. {last}"), ""),
            (format!("{} (Acme)", name(a)), first),
            (format!("{first} (Nick) {last}"), first),
            (format!("{last} ({first})"), first),
            (
                format!("{}, {}", surnames.join(" "), given.join(" ")),
                first,
            ),
            (format!("{last}, {first}"), first),
        ];
        for b in people.iter().skip((n + from) % step).step_by(step) {
            if name(a) == name(b) {
                continue;
            }
            pairs += 1;
            for (uses, present) in [(1, false), (1, true), (40, false)] {
                let known = [person("a", &name(a), 1), person("b", &name(b), uses)];
                for (said, first) in &ways {
                    let here = ["b".to_owned()];
                    let asked = Asked {
                        said: Some(said),
                        present: if present { &here } else { &[] },
                        ..Asked::default()
                    };
                    match who(asked, &known) {
                        Who::One(id) if id == "b" => {
                            // Also as mail names and lists have it.
                            let plain = said.replace(" (Acme)", "").replace(" (Nick)", "");
                            let plain = plain.replace(['(', ')'], "");
                            let plain = match plain.split_once(", ") {
                                Some((last, first)) => format!("{first} {last}"),
                                None => plain,
                            };
                            let b_name = name(b);
                            let mut words = b_name.split([' ', '-']);
                            let has = first.is_empty()
                                || first.split('-').all(|f| {
                                    words.any(|w| w == f || (f.len() == 1 && w.starts_with(f)))
                                });
                            let usual = present || uses > 1;
                            if plain != b_name && !(usual && has) {
                                let how = if present { "present" } else { "" };
                                wrong
                                    .push(format!("{said}: {} for {b_name} {uses} {how}", name(a)));
                            }
                        }
                        Who::One(_) => links += 1,
                        _ => {}
                    }
                }
            }
        }
    }
    println!("{pairs} pairs, {links} links, {} wrong", wrong.len());
    wrong.truncate(200);
    assert!(wrong.is_empty(), "{wrong:#?}");
    // Asking about everything would pass.
    assert!(links > pairs * 5, "{links} of {pairs}");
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
    // Neither a form the user corrects nor a name of any length goes with them.
    let corrected = Dictionary::new(vec![Term {
        written: "Jon Example".into(),
        heard: vec!["John Example".into()],
    }]);
    let names_of = ["John Example".to_owned(), "x".repeat(20_000)];
    let line = corrected.with_names(&names_of).prompt_line(PROMPT_CAP);
    assert!(!line.contains("John") && !line.contains("xxx"));
    let without = with.with_names(&names[1..]);
    assert!(!without.prompt_line(PROMPT_CAP).contains("Ana"));
    assert!(!without.speech_terms().iter().any(|w| w.contains("Ana")));
}
