//! Where the log says that each fact should be, from changes written by hand (spec 12, `by-hand.md`).
//! What is done with it is tested in `hyperme-platform`.

use hyperme_core::knowledge::change::{Change, NewPage, PageEdit};
use hyperme_core::knowledge::deleted::{Is, Places, showed};
use hyperme_core::knowledge::page::{LineEdit, Placed, Section};

const ANA: &str = "people/Ana Ruiz.md";
const TEA: &str = "factabout1";

fn line(words: &str, fact: &str) -> String {
    format!("- {words} (2026-03-03) ^{fact}")
}

/// Ana's page, with one fact.
fn ana(path: &str, line: &str) -> NewPage {
    NewPage {
        path: path.to_owned(),
        text: format!("---\nid: ana\ntype: person\n---\n# Ana Ruiz\n\n## Now\n{line}\n"),
    }
}

/// The places after `changes`, each with the pages that it left as they were. No fact is on a page now.
fn add(places: &mut Places, changes: &[(Change, &[&str])]) {
    for (n, (change, left)) in (0..).zip(changes) {
        let left: Vec<_> = left.iter().map(|path| (*path).to_owned()).collect();
        places.add(n, change, &left, |_| false);
    }
}

fn makes(page: NewPage) -> Change {
    Change {
        new_pages: vec![page],
        ..Change::default()
    }
}

/// AC-107, R-141: a merge takes a page away with its facts. One that could not be taken away still has those
/// that the merge did not move, so a line that the user had deleted there is still missed.
#[test]
fn a_page_that_a_merge_could_not_take_away_keeps_its_facts() {
    let page = ana(ANA, &line("likes green tea", TEA));
    let merge = Change {
        gone_pages: vec![page.clone()],
        ..Change::default()
    };
    let gone: [(&[&str], _); 2] = [(&[], None), (&[ANA], Some(Is::There))];
    for (left, now) in gone {
        let mut places = Places::default();
        add(
            &mut places,
            &[(makes(page.clone()), &[]), (merge.clone(), left)],
        );
        let last = places.of(places.key(TEA));
        assert_eq!(last.map(|last| last.now), now, "{left:?}");
    }
}

/// AC-116, R-26: the log says what a page's line has of the private mark only when that page was written. On
/// the page the fact is private now.
#[test]
fn a_page_that_was_not_written_says_nothing_of_the_mark() {
    let plain = line("likes green tea", TEA);
    let private = plain.replace(" ^", " #private ^");
    let cases: [(&str, &[&str], &[&str]); 3] = [
        // The user's own mark, which the log does not say yet.
        (&plain, &[], &[TEA]),
        // The log has it already.
        (&private, &[], &[]),
        // That line never came to the page, so it says nothing of what the user did to it.
        (&plain, &[ANA], &[]),
    ];
    for (line, left, marked) in cases {
        let mut places = Places::default();
        places.are_private(vec![TEA.to_owned()]);
        add(&mut places, &[(makes(ana(ANA, line)), left)]);
        assert_eq!(places.marked(), marked, "{line} {left:?}");
    }
}

/// R-7: a page is known by its id, and is called by the path where it was last seen.
#[test]
fn a_page_is_where_it_was_last_seen() {
    let renamed = "people/Ana R.md";
    let other = PageEdit {
        page: "ana".to_owned(),
        path: renamed.to_owned(),
        edit: LineEdit {
            fact: "factabout2".to_owned(),
            from: None,
            to: Some(Placed {
                section: Section::Now,
                line: line("sails on Sundays", "factabout2"),
            }),
        },
    };
    let later = Change {
        edits: vec![other],
        ..Change::default()
    };
    let mut places = Places::default();
    let first = makes(ana(ANA, &line("likes green tea", TEA)));
    add(&mut places, &[(first, &[]), (later, &[])]);
    let last = places.of(places.key(TEA)).unwrap();
    assert_eq!(places.page(last).path, renamed);
}

/// AC-112, AC-116: the other pages that showed a fact when its line was deleted, each with its mark. Not one that
/// another fact was taken off, nor one that got a line, nor its own page.
#[test]
fn the_pages_that_showed_a_deleted_fact() {
    let edit = |page: &str, fact: &str, from, to| PageEdit {
        page: page.to_owned(),
        path: format!("people/{page}.md"),
        edit: LineEdit {
            fact: fact.to_owned(),
            from,
            to,
        },
    };
    let placed = |section, mark: &str| {
        let line = format!("- likes green tea (2026-03-03){mark} ^{TEA}");
        Some(Placed { section, line })
    };
    let change = Change {
        edits: vec![
            edit("ana", TEA, placed(Section::Now, ""), None),
            edit("acme", TEA, placed(Section::Others, " #private"), None),
            edit("bea", TEA, placed(Section::Others, ""), None),
            edit("carl", TEA, None, placed(Section::Others, "")),
            edit("dina", "factabout2", placed(Section::Others, ""), None),
        ],
        ..Change::default()
    };
    let showed = showed(&change, TEA);
    assert_eq!(
        showed,
        [("acme".to_owned(), true), ("bea".to_owned(), false)]
    );
}
