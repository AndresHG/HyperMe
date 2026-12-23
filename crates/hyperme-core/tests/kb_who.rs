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
