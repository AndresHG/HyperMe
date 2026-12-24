//! The other names of a fact become links when it is saved (spec 12, R-9 and R-20 to R-22).

use hyperme_core::knowledge::change::{Change, Open};
use hyperme_core::knowledge::copies::{Names, spread};
use hyperme_core::knowledge::fact::{Fact, Page, tell};
use hyperme_core::knowledge::link::{Linked, Mentions};
use hyperme_core::knowledge::page::Kind;
use hyperme_core::knowledge::remember::Told;
use hyperme_core::knowledge::who::Known;
use hyperme_core::tasks::DayRules;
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

fn link_in(
    folder: &Folder,
    own: &str,
    words: &str,
    said: &[&str],
    chosen: &[(&str, &str)],
) -> Linked {
    let mut files = Names::default();
    let mut known = Vec::new();
    for (path, text) in folder {
        files.add(path, text.as_deref());
        known.extend(Known::of(path, text.as_deref()));
    }
    let names: Vec<_> = said.iter().map(|&n| n.to_owned()).collect();
    let chosen: Vec<_> = chosen
        .iter()
        .map(|&(said, id)| (said.to_owned(), id.to_owned()))
        .collect();
    let all = Mentions {
        names: &names,
        known: &known,
        files: &files,
        own,
        present: &[],
        chosen: &chosen,
    };
    let linked = all.link(words);
    // Whatever is linked, the user reads the words as they were, and a second time changes nothing.
    assert_eq!(shown(&linked.words), shown(words));
    assert_eq!(all.link(&linked.words).words, linked.words);
    linked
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
        "Ana García met Ana",
        &["Ana"],
        "Ana García met [[Ana Ruiz|Ana]]",
        &[],
    );
    check(
        "met Ana García",
        &["Ana"],
        "met Ana García",
        &[open("Ana", &["ana"])],
    );
    check(
        "met Inés Ana",
        &["Ana"],
        "met Inés Ana",
        &[open("Ana", &["ana"])],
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

/// A name with more of a name beside it may be somebody else's, whatever is between them and
/// whichever name the model gave first.
#[test]
fn what_may_be_a_longer_name_is_asked() {
    for (words, names, said, page) in [
        ("met Ana de la Fuente", &["Ana"][..], "Ana", "ana"),
        ("met Ana van Dijk", &["Ana"], "Ana", "ana"),
        ("met Diego del Valle", &["Diego"], "Diego", "diego"),
        ("met Ana García", &["García", "Ana"], "Ana", "ana"),
        ("met Ana GARCÍA", &["Ana"], "Ana", "ana"),
        ("met Ana (García)", &["Ana"], "Ana", "ana"),
        ("met Juan Vega", &["Juan", "Vega"], "Vega", "diego"),
        ("met Juan de Vega", &["Vega"], "Vega", "diego"),
        ("met Juan de Vega", &["Juan", "Vega"], "Vega", "diego"),
        ("met Ana de la Fuente", &["Ana", "Fuente"], "Ana", "ana"),
        ("met J. Vega", &["Vega"], "Vega", "diego"),
        ("met Ana ten Hag", &["Ana"], "Ana", "ana"),
        ("met Ana el Fassi", &["Ana"], "Ana", "ana"),
        ("met Ana DIAZ", &["Ana"], "Ana", "ana"),
        ("met Á. Vega", &["Vega"], "Vega", "diego"),
        ("met J.M. Vega", &["Vega"], "Vega", "diego"),
        ("met Ana d'Angelo", &["Ana"], "Ana", "ana"),
        ("met Ana al-Farsi", &["Ana"], "Ana", "ana"),
        ("met Ana 'Pili' García", &["Ana"], "Ana", "ana"),
        ("met **Ana** García", &["Ana"], "Ana", "ana"),
        ("Juan Vega owes it", &["Vega"], "Vega", "diego"),
        // An abbreviation, three capitals, and a word that may be a surname in small letters.
        ("met Fco. Vega", &["Vega"], "Vega", "diego"),
        ("met fco. Vega", &["Vega"], "Vega", "diego"),
        ("met Mª Vega", &["Vega"], "Vega", "diego"),
        ("met Ana GIL", &["Ana"], "Ana", "ana"),
        ("met Ana garcía", &["Ana"], "Ana", "ana"),
        ("met Ana de la fuente", &["Ana"], "Ana", "ana"),
        ("met ana garcía", &["ana"], "ana", "ana"),
        ("visto con juan vega", &["vega"], "vega", "diego"),
        ("met mª Vega", &["Vega"], "Vega", "diego"),
        ("met Guill. Vega", &["Vega"], "Vega", "diego"),
        (
            "met juan diego vega",
            &["diego vega"],
            "diego vega",
            "diego",
        ),
        ("met ana ruiz garcía", &["ana ruiz"], "ana ruiz", "ana"),
        ("met Ana 陳", &["Ana"], "Ana", "ana"),
        ("met guill. Vega", &["Vega"], "Vega", "diego"),
        ("vio a a. Vega", &["Vega"], "Vega", "diego"),
        ("vio a fco Vega", &["Vega"], "Vega", "diego"),
        ("met Ana e. garcía", &["Ana"], "Ana", "ana"),
        ("met Ana Ruiz garcía", &["Ana Ruiz"], "Ana Ruiz", "ana"),
        // Ordinary words that are names as well.
        ("met Ana domingo", &["Ana"], "Ana", "ana"),
        ("met Ana mas", &["Ana"], "Ana", "ana"),
        ("met Ana may", &["Ana"], "Ana", "ana"),
        ("met Ana still", &["Ana"], "Ana", "ana"),
        ("cenó con los Vega", &["Vega"], "Vega", "diego"),
        ("met will vega", &["vega"], "vega", "diego"),
        ("met ella vega", &["vega"], "vega", "diego"),
        // A needless question, and the price of the line above.
        ("Ayer Ana firmó", &["Ana"], "Ana", "ana"),
    ] {
        check(words, names, words, &[open(said, &[page])]);
    }
    check(
        "met Ana [[Acme|García]]",
        &["Ana"],
        "met Ana [[Acme|García]]",
        &[open("Ana", &["ana"])],
    );
    // What a link shows is beside it, not where it leads.
    let words = "met Ana [[people/garcía|García]]";
    check(words, &["Ana"], words, &[open("Ana", &["ana"])]);
    check(
        "knows Diego de Acme",
        &["Diego", "Acme"],
        "knows [[Diego Vega|Diego]] de [[Acme]]",
        &[],
    );
    check(
        "met Ana\u{2011}Belén and Ana\u{2013}Belén",
        &["Ana"],
        "met Ana\u{2011}Belén and Ana\u{2013}Belén",
        &[],
    );
    check(
        "the CEO Ana asked",
        &["Ana"],
        "the CEO [[Ana Ruiz|Ana]] asked",
        &[],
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
    assert_eq!(
        with("met Ana García", "Ana", "ana"),
        "met [[Ana Ruiz|Ana]] García"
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
}

/// AC-12: what was said once is on every page it concerns.
#[test]
fn from_the_sentence_to_both_pages() {
    let answer = json!({
        "sentence": "signs the Acme pilot contract on 15 January", "about": "Alex",
        "names": ["Acme"], "kind": "commitment", "sensitive": false,
        "due": "15 January", "due_iso": "2027-01-15",
    });
    let heard = "remember that Alex signs the Acme pilot contract on 15 January";
    let now = datetime!(2026-12-24 10:00);
    let told = Told::read(&answer, heard, now, &DayRules::default()).unwrap();
    let folder = folder();
    let linked = link_in(&folder, "alex", &told.fact.words, &["Acme"], &[]);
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

/// Only a company or a project is a name of its own past a "de": not a meeting called so.
#[test]
fn a_meeting_is_no_company() {
    let mut folder = folder();
    folder.push(("meetings/Fuente.md", page("call", "meeting", "Fuente")));
    let words = "met Ana de la Fuente";
    let linked = link_in(&folder, "own", words, &["Ana", "Fuente"], &[]);
    assert!(linked.open.contains(&open("Ana", &["ana"])), "{linked:?}");
}

/// A word that is no surname leaves no doubt: small words, a role, and what follows a company.
#[test]
fn ordinary_words_beside_a_name() {
    for (words, name, link) in [
        ("met Ana at the office", "Ana", "[[Ana Ruiz|Ana]]"),
        ("vio a Ana en la oficina", "Ana", "[[Ana Ruiz|Ana]]"),
        ("quiere que Ana lo firme", "Ana", "[[Ana Ruiz|Ana]]"),
        ("met the CTO Ana", "Ana", "[[Ana Ruiz|Ana]]"),
        ("Ana will sign", "Ana", "[[Ana Ruiz|Ana]]"),
        ("met ana at the office", "ana", "[[Ana Ruiz|ana]]"),
        ("met Ana, garcía too", "Ana", "[[Ana Ruiz|Ana]]"),
        ("signs the Acme contract", "Acme", "[[Acme]]"),
        ("saw Ana Ruiz last week", "Ana Ruiz", "[[Ana Ruiz]]"),
        ("Ana moved to Leeds", "Ana", "[[Ana Ruiz|Ana]]"),
        ("Ana vive en León", "Ana", "[[Ana Ruiz|Ana]]"),
    ] {
        let wanted = words.replacen(name, link, 1);
        assert_eq!(link_in(&folder(), "own", words, &[name], &[]).words, wanted);
    }
}
