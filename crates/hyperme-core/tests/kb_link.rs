//! The other names of a fact become links when it is saved (spec 12, R-9 and R-20 to R-22).

use hyperme_core::knowledge::change::{Change, How, Open, Settled};
use hyperme_core::knowledge::copies::{Names, spread};
use hyperme_core::knowledge::fact::{Fact, Page, tell};
use hyperme_core::knowledge::link::{Linked, Means, Mentions, Name, plain};
use hyperme_core::knowledge::page::Kind;
use hyperme_core::knowledge::remember::Told;
use hyperme_core::knowledge::who::Known;
use serde_json::json;
use time::macros::datetime;

/// Path and text; the id is the first word after `id:`.
type Folder = Vec<(&'static str, Option<String>)>;

fn page(id: &str, kind: &str, title: &str) -> Option<String> {
    Some(format!("---\nid: {id}\ntype: {kind}\n---\n# {title}\n"))
}

fn folder() -> Folder {
    let (person, company, project) = ("person", "organisation", "context");
    vec![
        ("me.md", page("me", "me", "Me")),
        (
            "people/Alex Example.md",
            page("alex", person, "Alex Example"),
        ),
        ("people/Ana Ruiz.md", page("ana", person, "Ana Ruiz")),
        ("people/Diego Vega.md", page("diego", person, "Diego Vega")),
        ("people/Inés Núñez.md", page("ines", person, "Inés Núñez")),
        ("people/Sam Sample.md", page("sam", person, "Sam Sample")),
        ("people/Sam Ortiz.md", page("ortiz", person, "Sam Ortiz")),
        ("organisations/Acme.md", page("acme", company, "Acme")),
        (
            "contexts/Acme pilot.md",
            page("pilot", project, "Acme pilot"),
        ),
        ("organisations/Nightjar.md", page("nj", company, "Nightjar")),
        ("contexts/Nightjar.md", page("njp", project, "Nightjar")),
    ]
}

/// A name that is whole as it was said, with nothing to say that it is somebody else.
fn name(said: &str) -> Name {
    Name {
        said: said.into(),
        whole: Some(said.into()),
        other: Some(String::new()),
        ..Name::default()
    }
}

/// What a command does; `chosen` is what the user answered: the name and the page.
fn link_all(
    folder: &Folder,
    own: &str,
    source: &str,
    words: &str,
    names: &[Name],
    chosen: &[(&str, &str)],
) -> Linked {
    let mut files = Names::default();
    let mut known = Vec::new();
    for (path, text) in folder {
        files.add(path, text.as_deref());
        known.extend(Known::of(path, text.as_deref()));
    }
    let all = Mentions {
        names,
        source,
        known: &known,
        files: &files,
        own,
    };
    let link = |words: &str| {
        let found = all.find(words);
        let means = found
            .iter()
            .map(|f| match chosen.iter().find(|(said, _)| *said == f.said) {
                Some((_, page)) => (Means::Page((*page).to_owned()), How::User),
                None => (plain(&f.fits), How::Plain),
            });
        all.write(words, &found, &means.collect::<Vec<_>>())
    };
    let linked = link(words);
    // Whatever is linked, the user reads the words as they were, and a second time changes nothing.
    assert_eq!(shown(&linked.words), shown(words));
    assert_eq!(link(&linked.words).words, linked.words);
    linked
}

fn link_in(
    folder: &Folder,
    own: &str,
    words: &str,
    said: &[&str],
    chosen: &[(&str, &str)],
) -> Linked {
    let names: Vec<_> = said.iter().map(|said| name(said)).collect();
    link_all(folder, own, words, words, &names, chosen)
}

fn shown(words: &str) -> String {
    let mut out = String::new();
    for (n, part) in words.split("[[").enumerate() {
        match part.split_once("]]").filter(|_| n > 0) {
            Some((link, rest)) => out += &format!("{}{rest}", link.rsplit('|').next().unwrap()),
            None => out += part,
        }
    }
    out
}

fn open(said: &str, pages: &[&str]) -> Open {
    Open {
        said: said.into(),
        pages: pages.iter().map(|&p| p.to_owned()).collect(),
    }
}

/// Saved on the page "own", which none of the names is.
#[track_caller]
fn check(words: &str, names: &[&str], linked: &str, asks: &[Open]) {
    let found = link_in(&folder(), "own", words, names, &[]);
    assert_eq!(
        (found.words.as_str(), found.open.as_slice()),
        (linked, asks)
    );
}

/// R-20, R-21: a clear name is a link, a tie is asked, nobody's is left as it was said.
#[test]
fn a_clear_name_is_a_link() {
    check(
        "runs the Acme pilot",
        &["Acme pilot"],
        "runs the [[Acme pilot]]",
        &[],
    );
    check(
        "Alex lleva Acme con inés",
        &["Alex", "Acme", "inés"],
        "[[Alex Example|Alex]] lleva [[Acme]] con [[Inés Núñez|inés]]",
        &[],
    );
    check("knows ines", &["Inés"], "knows [[Inés Núñez|ines]]", &[]);
    // The accent as a letter of its own, as macOS may write it.
    check(
        "knows Ine\u{301}s",
        &["Inés"],
        "knows [[Inés Núñez|Ine\u{301}s]]",
        &[],
    );
    check(
        "works with Sam",
        &["Sam"],
        "works with Sam",
        &[open("Sam", &["ortiz", "sam"])],
    );
    check("met Dana", &["Dana"], "met Dana", &[]);
    check("met Dana", &["Acme"], "met Dana", &[]);
}

/// The costly failure: a name inside another word or a longer name leads to somebody else.
#[test]
fn never_inside_a_longer_name() {
    // The model gave the short name, or both.
    for names in [
        &["Acme"][..],
        &["Acme", "Acme pilot"],
        &["Acme pilot", "Acme"],
    ] {
        check("runs the Acme pilot", names, "runs the [[Acme pilot]]", &[]);
        check(
            "runs the Acme pilot at Acme",
            names,
            "runs the [[Acme pilot]] at [[Acme]]",
            &[],
        );
    }
    check(
        "Ana García met Ana",
        &["Ana García", "Ana"],
        "Ana García met [[Ana Ruiz|Ana]]",
        &[],
    );
    check(
        "writes to ana@acme.example, Ana-Belén and Anabel",
        &["Ana", "Acme"],
        "writes to ana@acme.example, Ana-Belén and Anabel",
        &[],
    );
    check(
        "Ana, García and Acme's team",
        &["Ana García", "Acme"],
        "Ana, García and [[Acme]]'s team",
        &[],
    );
    // A longer name beside the one given, and not over it: the model did not name it.
    check(
        "the Acme pilot began when Ana joined",
        &["Ana"],
        "the Acme pilot began when [[Ana Ruiz|Ana]] joined",
        &[],
    );
    check(
        "Ana runs the Acme pilot",
        &["Ana"],
        "[[Ana Ruiz|Ana]] runs the Acme pilot",
        &[],
    );
}

/// One link is enough for the line on the other page, and one answer is of one place.
#[test]
fn once_each() {
    check("Acme pays Acme", &["Acme"], "[[Acme]] pays Acme", &[]);
    check(
        "left [[Acme]], and Acme knows",
        &["Acme"],
        "left [[Acme]], and Acme knows",
        &[],
    );
    check(
        "left [[Acme|them]] for Alex",
        &["them", "Alex"],
        "left [[Acme|them]] for [[Alex Example|Alex]]",
        &[],
    );
}

/// R-20, the costly failure: the page of that name is somebody else's. The model says so in the name
/// whole or in what tells them apart, and with neither it is not sure.
#[test]
fn somebody_else_of_that_name() {
    let heard = "my cousin Ana called, Ana García I mean, and Juan de la Vega";
    let of = |said: &str, whole: Option<&str>, other: Option<&str>| Name {
        said: said.into(),
        whole: whole.map(Into::into),
        other: other.map(Into::into),
        ..Name::default()
    };
    let ask = |said: &str, page: &str| vec![open(said, &[page])];
    for (words, name, asks) in [
        // Nobody has that name: no question either.
        ("Ana calls", of("Ana", Some("Ana García"), Some("")), vec![]),
        (
            "Ana calls",
            of("Ana", Some("Ana"), Some("my cousin")),
            ask("Ana", "ana"),
        ),
        // Words that nobody said settle nothing, and nor does silence.
        (
            "Ana calls",
            of("Ana", Some("Ana Ruiz"), Some("")),
            ask("Ana", "ana"),
        ),
        (
            "Ana calls",
            of("Ana", Some("Ana"), Some("the plumber")),
            ask("Ana", "ana"),
        ),
        ("Ana calls", of("Ana", None, Some("")), ask("Ana", "ana")),
        ("Ana calls", of("Ana", Some("Ana"), None), ask("Ana", "ana")),
        // Somebody else's name is not this one whole.
        (
            "Ana calls",
            of("Ana", Some("Juan"), Some("")),
            ask("Ana", "ana"),
        ),
    ] {
        let linked = link_all(
            &folder(),
            "own",
            heard,
            words,
            std::slice::from_ref(&name),
            &[],
        );
        assert_eq!(
            (linked.words.as_str(), linked.open),
            (words, asks),
            "{name:?}"
        );
        assert_eq!(linked.links, []);
    }
    // A longer name of a page that stands there does not undo what was said of the short one.
    let alex = |whole, other| of("Alex", whole, other);
    let long = "asked Alex Example Prado";
    for (heard, names, linked) in [
        (
            long,
            vec![alex(Some("Alex Example Prado"), Some(""))],
            false,
        ),
        (long, vec![alex(None, Some(""))], false),
        (long, vec![alex(Some(""), Some(""))], false),
        (long, vec![alex(Some("Alex"), None)], false),
        (long, vec![alex(Some("Alex"), Some(""))], true),
        (
            "asked the new Alex Example Prado",
            vec![
                alex(Some("Alex"), Some("")),
                of("Example", Some("Alex Example"), Some("new")),
            ],
            false,
        ),
        (
            "asked Alex Example Prado, Alex Soto's friend",
            vec![alex(Some("Alex Soto"), Some(""))],
            false,
        ),
    ] {
        let got = link_all(&folder(), "own", heard, long, &names, &[]);
        assert_eq!(got.links.len(), usize::from(linked), "{names:?}");
        assert_eq!(got.open.is_empty(), linked, "{names:?}");
    }
    // One name for two people: neither is sure, in whatever order they come.
    let two = [
        alex(Some("Alex Example"), Some("")),
        alex(Some("Alex Prado"), Some("")),
    ];
    let heard = "Alex Prado gave the key to Alex Example";
    for names in [two.to_vec(), two.iter().rev().cloned().collect()] {
        let got = link_all(
            &folder(),
            "own",
            heard,
            "Alex gave the key to Alex",
            &names,
            &[],
        );
        assert_eq!((got.links, got.open), (vec![], ask("Alex", "alex")));
    }
    let two = [
        alex(Some("Alex"), Some("")),
        alex(Some("Alex"), Some("my cousin")),
    ];
    let heard = "Alex met my cousin Alex";
    let got = link_all(&folder(), "own", heard, "Alex met Alex", &two, &[]);
    assert_eq!((got.links, got.open), (vec![], ask("Alex", "alex")));
    // Said whole somewhere, it is the one it says.
    let whole = of("Sam", Some("Sam Ortiz"), Some(""));
    let linked = link_all(
        &folder(),
        "own",
        "Sam Ortiz, so Sam",
        "met Sam",
        &[whole],
        &[],
    );
    assert_eq!(linked.words, "met [[Sam Ortiz|Sam]]");
}

/// R-21: where each link leads and why is kept, to be shown and changed.
#[test]
fn why_it_is_a_link() {
    let linked = link_in(
        &folder(),
        "own",
        "Sam met Alex",
        &["Sam", "Alex"],
        &[("Sam", "ortiz")],
    );
    let link = |said: &str, page: &str, how| Settled {
        said: said.into(),
        page: page.into(),
        how,
        why: said.into(),
    };
    let mut links = linked.links;
    links.sort_by(|a, b| a.said.cmp(&b.said));
    assert_eq!(
        links,
        [
            link("Alex", "alex", How::Plain),
            link("Sam", "ortiz", How::User)
        ]
    );
}

/// What stands inside a link is not looked at.
#[test]
fn what_is_beside_it() {
    check(
        "asked [[Alex Example|Sam]] twice",
        &["Sam"],
        "asked [[Alex Example|Sam]] twice",
        &[],
    );
    check("met Ana, Ruiz too", &["Ana Ruiz"], "met Ana, Ruiz too", &[]);
}

/// Neither the page the fact is on nor the user's own.
#[test]
fn not_to_itself() {
    let on = |own: &str, words: &str, names: &[&str]| link_in(&folder(), own, words, names, &[]);
    assert_eq!(
        on("alex", "Alex owes Acme", &["Alex", "Acme"]).words,
        "Alex owes [[Acme]]"
    );
    // Nor is it asked whether the page is itself.
    let bare = Name {
        said: "Alex".into(),
        ..Name::default()
    };
    let words = "Alex owes it";
    assert_eq!(
        link_all(&folder(), "alex", words, words, &[bare], &[]).open,
        []
    );
    for (words, name) in [("Ana me debe el contrato", "me"), ("yo lo firmo", "yo")] {
        let linked = on("own", words, &[name]);
        assert_eq!((linked.words.as_str(), linked.open.len()), (words, 0));
    }
}

/// The answer to a question goes the same way, and its link leads to the page chosen.
#[test]
fn the_answer_is_a_link() {
    let with = |words: &str, said: &str, id: &str| {
        let linked = link_in(&folder(), "own", words, &[said], &[(said, id)]);
        assert_eq!(linked.open, []);
        linked.words
    };
    assert_eq!(
        with("works with Sam", "Sam", "ortiz"),
        "works with [[Sam Ortiz|Sam]]"
    );
    // Two folders have a file of that name.
    check(
        "at Nightjar",
        &["Nightjar"],
        "at Nightjar",
        &[open("Nightjar", &["nj", "njp"])],
    );
    assert_eq!(
        with("at Nightjar", "Nightjar", "njp"),
        "at [[contexts/Nightjar|Nightjar]]"
    );
    // The page is gone since: no link, and still open.
    let gone = link_in(
        &folder(),
        "own",
        "at Nightjar",
        &["Nightjar"],
        &[("Nightjar", "x")],
    );
    assert_eq!(gone.open, [open("Nightjar", &["x"])]);
}

/// R-7: a page that cannot be read may be who is meant.
#[test]
fn a_page_that_cannot_be_read_still_counts() {
    for broken in [None, Some("---\nid: [\n---\n# Sam Ortiz\n".to_owned())] {
        let mut folder = folder();
        folder[6].1 = broken;
        let linked = link_in(&folder, "own", "works with Sam", &["Sam"], &[]);
        assert_eq!(linked.words, "works with Sam");
        assert_eq!(linked.open, [open("Sam", &["people/Sam Ortiz.md", "sam"])]);
        let linked = link_in(&folder, "own", "met Sam Ortiz", &["Sam Ortiz"], &[]);
        assert_eq!(linked.open, [open("Sam Ortiz", &["people/Sam Ortiz.md"])]);
    }
}

/// Two people of one name: the second has a number in the file's name only.
#[test]
fn a_second_one_of_the_same_name() {
    let mut folder = folder();
    folder.push((
        "people/Alex Example 2.md",
        page("two", "person", "Alex Example"),
    ));
    for said in ["Alex", "Alex Example"] {
        let words = format!("met {said}");
        let linked = link_in(&folder, "own", &words, &[said], &[]);
        assert_eq!(linked.open, [open(said, &["alex", "two"])]);
        let linked = link_in(&folder, "own", &words, &[said], &[(said, "two")]);
        assert_eq!(linked.words, format!("met [[Alex Example 2|{said}]]"));
    }
}

/// Also when its title is not the kind of words that a name is.
#[test]
fn a_second_project_of_the_same_name() {
    let mut folder = folder();
    let plan = || page("q", "context", "Q4 plan");
    folder.push(("contexts/Q4 plan.md", plan()));
    folder.push((
        "contexts/Q4 plan 2.md",
        plan().map(|p| p.replace("id: q", "id: q2")),
    ));
    let linked = link_in(&folder, "own", "leads the Q4 plan", &["Q4 plan"], &[]);
    assert_eq!(linked.open, [open("Q4 plan", &["q", "q2"])]);
}

/// What `who` knows of a page: the names of the file and the header, and a title that is a name.
#[test]
fn what_a_page_is_called() {
    let of = |path: &str, text: &str| Known::of(path, Some(text));
    let known = of(
        "people/Alex.md",
        "---\nid: a\ntype: person\naliases: [Lexi, people/Alexis]\nemail: a@acme.example\n---\n# Alex Example\n",
    )
    .unwrap();
    assert_eq!((known.id.as_str(), known.name.as_str()), ("a", "Alex"));
    assert_eq!(known.aliases, ["Lexi", "Alex Example"]);
    assert_eq!(known.email, ["a@acme.example"]);
    let notes = of(
        "organisations/Acme.md",
        "---\nid: b\ntype: organisation\n---\n# Notes on Acme\n",
    );
    assert_eq!(notes.unwrap().aliases, Vec::<String>::new());
    // A note of the user's is nobody; a page with a broken header is somebody.
    assert_eq!(of("people/Notes.md", "# Notes\n"), None);
    let broken = of("organisations/Acme.md", "---\nid: [\n---\n").unwrap();
    assert_eq!(
        (broken.id.as_str(), broken.kind),
        ("organisations/Acme.md", Kind::Organisation)
    );
    for (path, kind) in [
        ("me.md", Kind::Me),
        ("contexts/Acme pilot.md", Kind::Context),
        ("meetings/Acme.md", Kind::Meeting),
        ("people/Ana Ruiz.md", Kind::Person),
    ] {
        assert_eq!(Known::of(path, None).unwrap().kind, kind, "{path}");
    }
}

/// AC-12: what was said once is on every page it concerns.
#[test]
fn from_the_sentence_to_both_pages() {
    let answer = json!({
        "sentence": "signs the Acme pilot contract on 15 January", "about": {"said": "Alex"},
        "names": [{"said": "Acme", "whole": "Acme pilot", "other": ""}], "kind": "commitment", "sensitive": false,
        "due": "15 January", "due_iso": "2027-01-15",
    });
    let heard = "remember that Alex signs the Acme pilot contract on 15 January";
    let now = datetime!(2026-12-24 10:00);
    let told = Told::read(&answer, heard, now).unwrap();
    let folder = folder();
    let linked = link_all(&folder, "alex", heard, &told.fact.words, &told.names, &[]);
    let fact = Fact {
        id: "f0q7r4c9ze".into(),
        words: linked.words,
        ..told.fact
    };
    let of = |id: &'static str, n: usize| Page {
        id,
        path: folder[n].0,
        text: folder[n].1.as_deref().unwrap(),
    };
    let pages = [of("alex", 1), of("acme", 7), of("pilot", 8)];
    let (_, edits) = tell(&fact, None, pages[0], "2026-12-24");
    let mut change = Change {
        edits,
        ..Change::default()
    };
    spread(&mut change, &pages, &Names::of(&pages));
    let lines: Vec<_> = change
        .edits
        .iter()
        .map(|e| (e.page.as_str(), e.edit.to.as_ref().unwrap().line.as_str()))
        .collect();
    let line = "- signs the [[Acme pilot]] contract on 15 January #commitment \
        \u{1f4c5} 2027-01-15 (2026-12-24) \u{b7} told ^f0q7r4c9ze";
    assert_eq!(lines, [("alex", line), ("pilot", line)]);
}

/// A path that one page had and a new file has by now is nobody's: the old links meant the first.
#[test]
fn a_path_of_two_pages() {
    let moved = "---\nid: moved\ntype: context\naliases: [organisations/Sam, Globex]\n---\n";
    let words = "asked [[organisations/Sam|Sam]] with Globex";
    let mut folder: Folder = vec![("contexts/Sam.md", Some(moved.into()))];
    // It is linked already.
    let linked = link_in(&folder, "own", words, &["Globex"], &[]);
    assert_eq!(linked.words, words);
    folder.push(("organisations/Sam.md", page("new", "organisation", "Sam")));
    let linked = link_in(&folder, "own", words, &["Globex"], &[]);
    assert_eq!(
        linked.words,
        "asked [[organisations/Sam|Sam]] with [[contexts/Sam|Globex]]"
    );
}
