//! "Hyper, remember …": whose page, what is saved, and the card's answers (spec 12, AC-12, AC-14,
//! R-13, R-21, R-22, R-25). All names are invented.

use std::collections::BTreeMap;

use hyperme_core::knowledge::change::{Change, How};
use hyperme_core::knowledge::copies::Names;
use hyperme_core::knowledge::fact::Page;
use hyperme_core::knowledge::page::{self, Applied, Kind};
use hyperme_core::knowledge::remember::Told;
use hyperme_core::knowledge::telling::{Choices, Folder, NotSaved, Saved, Stamp, To, Whose};
use hyperme_core::knowledge::who::Known;
use serde_json::{Value, json};
use time::macros::datetime;

const STAMP: Stamp<'static> = Stamp {
    change: "c1",
    at: "2026-12-24T10:00:00Z",
    today: "2026-12-24",
};

type Texts = BTreeMap<String, String>;

fn folder() -> Texts {
    let page = |id: &str, kind: &str, path: &str, facts: &str| {
        let name = path.rsplit('/').next().unwrap().trim_end_matches(".md");
        let text = format!("---\nid: {id}\ntype: {kind}\n---\n# {name}\n\n## Now\n\n{facts}");
        (path.to_owned(), text)
    };
    [
        page("me", "me", "me.md", ""),
        page(
            "alex",
            "person",
            "people/Alex Example.md",
            "- likes email #preference (2026-01-05) ^old0000001\n",
        ),
        page("ana", "person", "people/Ana Ruiz.md", ""),
        page("sam", "person", "people/Sam Sample.md", ""),
        page("ortiz", "person", "people/Sam Ortiz.md", ""),
        page("acme", "organisation", "organisations/Acme.md", ""),
        page("pilot", "context", "contexts/Acme pilot.md", ""),
        page("nj", "organisation", "organisations/Nightjar.md", ""),
        page("njp", "context", "contexts/Nightjar.md", ""),
        page("apollo", "context", "contexts/Apollo.md", ""),
    ]
    .into()
}

/// Calls `f` with the folder as it is.
fn with<T>(texts: &Texts, f: impl FnOnce(Folder<'_>) -> T) -> T {
    let ids: Vec<_> = texts
        .values()
        .map(|text| page::header(text).unwrap().id)
        .collect();
    let all = texts.iter().zip(&ids);
    let pages: Vec<_> = all
        .map(|((path, text), id)| Page { id, path, text })
        .collect();
    let known: Vec<_> = pages
        .iter()
        .filter_map(|p| Known::of(p.path, Some(p.text)))
        .collect();
    let files = Names::of(&pages);
    f(Folder {
        pages: &pages,
        known: &known,
        files: &files,
    })
}

/// The folder after a change, as the store writes it.
fn after(texts: &Texts, change: &Change) -> Texts {
    let mut texts = texts.clone();
    for new in &change.new_pages {
        texts.insert(new.path.clone(), new.text.clone());
    }
    for edit in &change.edits {
        let text = texts.get_mut(&edit.path).unwrap();
        match page::apply(text, &edit.edit).unwrap() {
            Applied::Changed(new) => *text = new,
            other => panic!("{other:?}"),
        }
    }
    texts
}

fn told(heard: &str, sentence: &str, about: &str, names: &[&str], more: Value) -> Told {
    let name = |said: &&str| json!({"said": said, "whole": said, "other": ""});
    let names: Vec<_> = names.iter().map(name).collect();
    let mut answer = json!({"sentence": sentence, "names": names, "sensitive": false});
    if !about.is_empty() {
        answer["about"] = name(&about);
    }
    answer
        .as_object_mut()
        .unwrap()
        .extend(more.as_object().unwrap().clone());
    Told::read(&answer, heard, datetime!(2026-12-24 10:00)).unwrap()
}

fn whose(told: &Told, heard: &str) -> Whose {
    with(&folder(), |f| f.whose(told, heard))
}

fn save(texts: &Texts, told: &Told, heard: &str, to: &To) -> Result<Saved, NotSaved> {
    with(texts, |f| f.save(told, heard, to, "new0000001", STAMP))
}

const HEARD: &str = "remember that Alex prefers a call, and Ana knows Acme";

/// AC-12: one clear name needs no question; the line is on that page and on those it names.
#[test]
fn a_clear_name_is_saved() {
    let told = told(
        HEARD,
        "prefers a call, and Ana knows Acme",
        "Alex",
        &["Ana", "Acme"],
        json!({"kind": "preference"}),
    );
    assert_eq!(whose(&told, HEARD), Whose::Page("alex".into()));
    let saved = save(&folder(), &told, HEARD, &To::Page("alex".into())).unwrap();
    let texts = after(&folder(), &saved.change);
    let line = "- prefers a call, and [[Ana Ruiz|Ana]] knows [[Acme]] #preference (2026-12-24) \u{b7} told ^new0000001";
    for path in [
        "people/Alex Example.md",
        "people/Ana Ruiz.md",
        "organisations/Acme.md",
    ] {
        assert!(texts[path].contains(line), "{}", texts[path]);
    }
    let detail = &saved.change.details[0];
    assert_eq!(
        (detail.said.as_str(), detail.links.len(), detail.open.len()),
        (HEARD, 2, 0)
    );

    // R-13: the one of its kind is offered, and one key ends it.
    assert_eq!(saved.page, "alex");
    let old = &saved.may_replace[..];
    assert_eq!((old.len(), old[0].id.as_str()), (1, "old0000001"));
    let change = with(&texts, |f| f.ends(&old[0], "alex", STAMP)).unwrap();
    let texts = after(&texts, &change);
    let (now, history) = texts["people/Alex Example.md"]
        .split_once("## History")
        .unwrap();
    assert!(
        !now.contains("likes email") && history.contains("(2026-01-05 \u{2192} 2026-12-24)"),
        "{history}"
    );
}

/// AC-14: a private one is saved at once, with its mark on every page.
#[test]
fn a_private_one_has_its_mark() {
    let heard = "remember that Alex is on sick leave, Ana knows";
    for sensitive in [json!(true), Value::Null] {
        let more = json!({"sensitive": sensitive});
        let told = told(heard, "is on sick leave, Ana knows", "Alex", &["Ana"], more);
        let saved = save(&folder(), &told, heard, &To::Page("alex".into())).unwrap();
        let texts = after(&folder(), &saved.change);
        assert!(saved.fact.private);
        for path in ["people/Alex Example.md", "people/Ana Ruiz.md"] {
            let line = texts[path]
                .lines()
                .find(|l| l.contains("^new0000001"))
                .unwrap();
            assert!(line.contains("#private"), "{line}");
        }
    }
}

/// AC-14: private by what was said, though the sentence and the model leave it out.
#[test]
fn private_by_what_was_said() {
    let heard = "remember that Alex is on sick leave, back in March";
    let told = told(heard, "is back in March", "Alex", &[], json!({}));
    let saved = save(&folder(), &told, heard, &To::Page("alex".into())).unwrap();
    assert!(saved.fact.private);
    let texts = after(&folder(), &saved.change);
    let line = texts["people/Alex Example.md"]
        .lines()
        .find(|l| l.contains("^new0000001"));
    assert!(line.unwrap().contains("#private"));
}

/// R-25: nobody known, two that fit, somebody else of that name, or no name: the card asks.
#[test]
fn the_card_asks_whose() {
    let ask = |heard: &str, about: &str, more: Value| match whose(
        &told(heard, "likes tea", about, &["Ana", "Acme"], more),
        heard,
    ) {
        Whose::Ask(choices) => choices,
        page => panic!("{page:?}"),
    };
    let choices = |said: &str, pages: &[&str], new: &str| Choices {
        said: Some(said.into()),
        pages: pages.iter().map(|&p| p.to_owned()).collect(),
        new: Some(new.into()),
        owes: false,
    };
    assert_eq!(
        ask("Dana likes tea", "Dana", json!({})),
        choices("Dana", &[], "Dana")
    );
    assert_eq!(
        ask("Sam likes tea", "Sam", json!({})),
        choices("Sam", &["ortiz", "sam"], "Sam")
    );
    let other = json!({"about": {"said": "Alex", "whole": "Alex", "other": "my cousin"}});
    assert_eq!(
        ask("my cousin Alex likes tea", "Alex", other),
        choices("Alex", &["alex"], "Alex")
    );
    assert_eq!(ask("likes tea", "", json!({})), Choices::default());
    // A project owes nothing: who of the sentence may.
    let owes = json!({"kind": "commitment"});
    let asked = ask("the Acme pilot likes tea, Ana and Acme", "Acme pilot", owes);
    assert_eq!(
        asked,
        Choices {
            new: None,
            owes: true,
            ..choices("Acme pilot", &["ana", "acme"], "")
        }
    );

    // Nor is one offered, among those of the name or of the sentence.
    let owes = json!({"kind": "commitment"});
    assert_eq!(
        ask("Nightjar likes tea", "Nightjar", owes),
        choices("Nightjar", &["nj"], "Nightjar")
    );
    let heard = "Apollo likes tea, Ana and the Acme pilot";
    let apollo = told(
        heard,
        "likes tea, Ana and the Acme pilot",
        "Apollo",
        &["Acme pilot", "Ana"],
        json!({"kind": "commitment"}),
    );
    let Whose::Ask(asked) = whose(&apollo, heard) else {
        panic!()
    };
    assert_eq!(asked.pages, ["ana"]);
    // Three at most.
    let mut many = folder();
    for name in ["Sam Vega", "Sam Gil"] {
        many.insert(
            format!("people/{name}.md"),
            format!("---\nid: {}\ntype: person\n---\n# {name}\n", &name[4..]),
        );
    }
    let sam = told("Sam likes tea", "likes tea", "Sam", &[], json!({}));
    let Whose::Ask(asked) = with(&many, |f| f.whose(&sam, "Sam likes tea")) else {
        panic!()
    };
    assert_eq!(asked.pages.len(), 3);

    let me = told(
        "I like tea",
        "likes tea",
        "me",
        &[],
        json!({"kind": "commitment"}),
    );
    assert_eq!(whose(&me, "I like tea"), Whose::Page("me".into()));
}

/// R-22, R-25: a new page is made in the same change; on another page the name goes in front.
#[test]
fn where_the_user_says() {
    let heard = "Dana Vega likes tea with Ana";
    let whole = json!({"about": {"said": "Dana", "whole": "Dana Vega", "other": ""}});
    let told_dana = told(heard, "likes tea with Ana", "Dana", &["Ana"], whole);
    let new = To::New {
        id: "dana".into(),
        kind: Kind::Person,
    };
    let saved = save(&folder(), &told_dana, heard, &new).unwrap();
    assert_eq!(
        (saved.page.as_str(), saved.change.new_pages.len()),
        ("dana", 1)
    );
    let texts = after(&folder(), &saved.change);
    assert!(
        texts["people/Dana Vega.md"].contains("- likes tea with [[Ana Ruiz|Ana]] (2026-12-24)")
    );
    assert!(texts["people/Ana Ruiz.md"].contains("^new0000001"));

    let saved = save(&folder(), &told_dana, heard, &To::Another("me".into())).unwrap();
    let texts = after(&folder(), &saved.change);
    assert!(
        texts["me.md"].contains("- Dana: likes tea with [[Ana Ruiz|Ana]]"),
        "{}",
        texts["me.md"]
    );

    let owes = told(
        heard,
        "pays",
        "Dana Vega",
        &[],
        json!({"kind": "commitment"}),
    );
    for (to, why) in [
        (To::Page("pilot".into()), NotSaved::OwesNothing),
        (
            To::New {
                id: "x".into(),
                kind: Kind::Context,
            },
            NotSaved::OwesNothing,
        ),
        (To::Page("gone".into()), NotSaved::NoPage),
    ] {
        assert_eq!(save(&folder(), &owes, heard, &to).err(), Some(why));
    }
}

/// R-10, R-21: a tie on another name is saved as it was said; the answer links it, and "not this one"
/// changes that link only. The lines on other pages follow.
#[test]
fn a_link_can_be_changed() {
    let heard = "Alex works with Sam and Ana";
    let told = told(
        heard,
        "works with Sam and Ana",
        "Alex",
        &["Sam", "Ana"],
        json!({}),
    );
    let saved = save(&folder(), &told, heard, &To::Page("alex".into())).unwrap();
    assert_eq!(saved.change.details[0].open[0].pages, ["ortiz", "sam"]);
    let first = after(&folder(), &saved.change);
    let relink = |texts: &Texts, said: &str, was: Option<&str>, to: Option<&str>| {
        with(texts, |f| {
            f.relink(("new0000001", "alex"), said, was, to, STAMP)
        })
    };
    let on = |texts: &Texts, path: &str| texts[path].contains("^new0000001");
    let alex = "people/Alex Example.md";

    let change = relink(&first, "Sam", None, Some("sam")).unwrap();
    assert_eq!(
        (
            change.details[0].links[0].how,
            change.details[0].links.len()
        ),
        (How::User, 1)
    );
    let sample = after(&first, &change);
    assert!(
        sample[alex].contains("- works with [[Sam Sample|Sam]] and [[Ana Ruiz|Ana]]"),
        "{}",
        sample[alex]
    );
    assert!(on(&sample, "people/Sam Sample.md") && on(&sample, "people/Ana Ruiz.md"));

    // Not that Sam: the other one, or nobody known.
    let ortiz = after(
        &sample,
        &relink(&sample, "Sam", Some("sam"), Some("ortiz")).unwrap(),
    );
    assert!(ortiz[alex].contains("- works with [[Sam Ortiz|Sam]] and [[Ana Ruiz|Ana]]"));
    assert!(!on(&ortiz, "people/Sam Sample.md") && on(&ortiz, "people/Sam Ortiz.md"));
    let nobody = after(&sample, &relink(&sample, "Sam", Some("sam"), None).unwrap());
    assert!(nobody[alex].contains("- works with Sam and [[Ana Ruiz|Ana]]"));
    assert!(!on(&nobody, "people/Sam Sample.md") && on(&nobody, "people/Ana Ruiz.md"));

    // What is not there changes nothing.
    for (said, was, to) in [
        ("Dana", None, Some("sam")),
        ("Sam", Some("ortiz"), None),
        ("Sam", None, Some("gone")),
        ("Sam", None, None),
        ("Sam", Some("sam"), Some("gone")),
    ] {
        assert_eq!(
            relink(&sample, said, was, to),
            None,
            "{said} {was:?} {to:?}"
        );
    }

    // A longer name is not the short one.
    let mut texts = folder();
    let line = "\n- runs the Acme pilot (2026-12-24) ^new0000001\n";
    *texts.get_mut(alex).unwrap() += line;
    assert_eq!(relink(&texts, "Acme", None, Some("acme")), None);
    assert!(relink(&texts, "Acme pilot", None, Some("pilot")).is_some());
}
