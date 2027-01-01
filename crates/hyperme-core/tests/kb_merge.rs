//! New pages and merges (spec 12, AC-10, the parts that need no index).

use hyperme_core::knowledge::change::{Change, PageEdit};
use hyperme_core::knowledge::copies::{Names, by_hand};
use hyperme_core::knowledge::fact::{Before, Fact, FactKind, Now, Page, tell, undo};
use hyperme_core::knowledge::merge::{NoPage, Stayed, merge, new_page, renamed, stayed};
use hyperme_core::knowledge::page::{
    Applied, Kind, LineEdit, Part, PartEdit, Placed, Section, apply, apply_part, facts, header,
    known,
};

const ALEX: &str = "---\nid: alex\ntype: person\naliases: [Lexi]\nemail:\n  - alex@acme.example\ncolour: blue\n---\n# Alex Example\n\n*mine*\n\n## Now\n- plays chess ^faaaaaaaaa\n\n## History\n- worked at [[Globex]] ^fbbbbbbbbb\n";
const A: &str = "---\nid: a\ntype: person\naliases: Lexi\nemail: ALEX@acme.example\n---\n# A. Example\n\nMet in Lisbon.\n\n## Now\n- prefers calls · told ^fccccccccc\n- typed in a hurry\n### Work\n- [ ] sends it ^fddddddddd\n\n## History\n- was away ^feeeeeeeee\n\n## Notes\n- likes tea\n";

fn page<'a>(id: &'a str, path: &'a str, text: &'a str) -> Page<'a> {
    Page { id, path, text }
}

/// The page a merge keeps, after the change.
#[track_caller]
fn after(text: &str, change: &Change) -> String {
    let changed = |done| match done {
        Ok(Applied::Changed(new)) => new,
        other => panic!("{other:?}"),
    };
    // The heading is there with its first line, and stays with lines of the user's.
    let part = |text: String, part: &PartEdit| match (apply_part(&text, part), &part.part) {
        (Ok(Applied::Already), Part::Heading(_) | Part::LastLine) => text,
        (done, _) => changed(done),
    };
    let text = change
        .edits
        .iter()
        .fold(text.to_owned(), |t, e| changed(apply(&t, &e.edit)));
    let text = change.parts.iter().fold(text, |t, e| part(t, &e.edit));
    for part in &change.parts {
        assert_eq!(apply_part(&text, &part.edit), Ok(Applied::Already));
    }
    text
}

/// AC-10: a merge keeps every fact, name, address and word of the user's, and undone it gives both
/// pages back to the byte.
#[test]
fn merge_undone() {
    for windows in [false, true] {
        let form = |t: &str| {
            if windows {
                t.replace('\n', "\r\n")
            } else {
                t.to_owned()
            }
        };
        let (alex, a) = (form(ALEX), form(A));
        let change = merge(
            page("alex", "people/Alex Example.md", &alex),
            page("a", "people/A. Example.md", &a),
            "c1",
            "",
        )
        .unwrap();
        let one = after(&alex, &change);
        let head = header(&one).unwrap();
        assert_eq!(head.id, "alex");
        assert_eq!(head.aliases.as_slice(), ["Lexi", "A. Example"]);
        assert_eq!(head.email.as_slice(), ["alex@acme.example"]);
        let (mut all, had) = (facts(&one), [facts(&alex), facts(&a)].concat());
        all.sort_by(|x, y| x.0.cmp(&y.0));
        assert_eq!(
            all,
            had.into_iter()
                .collect::<std::collections::BTreeMap<_, _>>()
                .into_iter()
                .collect::<Vec<_>>()
        );
        let own = "\n## From A. Example\n\nMet in Lisbon.\n\n- typed in a hurry\n### Work\n\n\n## Notes\n- likes tea\n";
        assert!(one.ends_with(&form(own)), "{one:?}");
        assert!(one.contains("colour: blue") && change.gone_pages[0].text == a);

        let back = undo(&change, "c2", "");
        assert_eq!(after(&one, &back), alex);
        assert_eq!(
            (&back.new_pages, back.gone_pages.len()),
            (&change.gone_pages, 0)
        );
        // An undo undone is the merge again.
        let again = undo(&back, "c3", "");
        assert_eq!(after(&alex, &again), one);
        assert_eq!(
            (&again.gone_pages, again.new_pages.len()),
            (&change.gone_pages, 0)
        );
    }
}

/// AC-10: the headings a merge makes go with it, unless the user wrote under them since.
#[test]
fn a_merge_undone_leaves_no_heading() {
    let bare = "---\nid: alex\ntype: person\n---\n# Alex Example";
    let past = "\n\n## History\n- was here ^faaaaaaaaa\n";
    let other = "---\nid: a\ntype: person\n---\n## Now\n- likes tea ^fbbbbbbbbb\n\n## History\n- lived abroad ^fccccccccc\n\n## Notes\nmine\n";
    for keep in [
        bare.to_owned(),
        format!("{bare}\n"),
        format!("{bare}{past}"),
        format!("{bare}\n\n"),
    ] {
        for keep in [keep.clone(), keep.replace('\n', "\r\n")] {
            let on = page("alex", "people/Alex Example.md", &keep);
            let change = merge(on, page("a", "people/A.md", other), "c1", "").unwrap();
            let one = after(&keep, &change);
            assert_eq!(after(&one, &undo(&change, "c2", "")), keep, "{one:?}");
            let theirs = one.replace("- likes tea", "- typed since\n- likes tea");
            let back = after(&theirs, &undo(&change, "c2", ""));
            assert!(
                back.contains("## Now") && back.contains("- typed since"),
                "{back:?}"
            );
        }
    }
}

/// AC-10: what the user wrote round a heading the merge made is as it was when the merge is undone.
#[test]
fn a_merge_undone_leaves_what_was_written_since() {
    let other = "---\nid: a\ntype: person\n---\n## Now\n- likes tea ^fbbbbbbbbb\n";
    let head = "---\nid: alex\ntype: person\n---\n# Alex Example";
    let tea = "- likes tea ^fbbbbbbbbb\n";
    let work = "### Work\n- leads sales ^fddddddddd\n";
    let past = "## History\n- was here ^fddddddddd\n";
    for (keep, from, to, want) in [
        // Under it, below a smaller heading.
        (
            format!("{head}\n"),
            tea,
            format!("{tea}{work}"),
            format!("{head}\n\n## Now\n{work}"),
        ),
        // Right below its line, on a page whose last line had no ending.
        (
            head.to_owned(),
            tea,
            format!("{tea}{past}"),
            format!("{head}\n{past}"),
        ),
        (
            head.to_owned(),
            tea,
            format!("{tea}## Notes\nmine\n"),
            format!("{head}\n## Notes\nmine\n"),
        ),
        // Below copies of facts of other pages, which are under it too.
        (
            format!("{head}\n"),
            tea,
            format!("{tea}### From other pages\n- a copy ^fccccccccc\n{work}"),
            format!("{head}\n\n## Now\n### From other pages\n- a copy ^fccccccccc\n{work}"),
        ),
        (
            format!("{head}\n"),
            tea,
            format!("{tea}### From other pages\n- a copy ^fccccccccc\n"),
            format!("{head}\n\n## Now\n### From other pages\n- a copy ^fccccccccc\n"),
        ),
        // The empty line above it typed over.
        (
            format!("{head}\n"),
            "\n\n## Now\n- likes tea ^fbbbbbbbbb\n",
            format!("\nA friend\n## Now\n{tea}## Notes\n"),
            format!("{head}\nA friend\n## Notes\n"),
        ),
    ] {
        for form in ["\n", "\r\n"] {
            let form = |t: &str| t.replace('\n', form);
            let keep = form(&keep);
            let on = page("alex", "people/Alex Example.md", &keep);
            let change = merge(on, page("a", "people/A.md", other), "c1", "").unwrap();
            let one = after(&keep, &change);
            let theirs = one.replace(&form(from), &form(&to));
            assert_ne!(theirs, one);
            let back = after(&theirs, &undo(&change, "c2", ""));
            assert_eq!(back, form(&want));
        }
    }
}

/// AC-10: a line typed right below the other page's text, or over the empty line above it, is not
/// joined to the line above when that text goes.
#[test]
fn what_is_typed_below_the_other_text_stays_a_line() {
    let other = "---\nid: a\ntype: person\n---\nMet in Lisbon.\n";
    let head = "---\nid: alex\ntype: person\n---";
    let was = format!("{head}\n## History\n- was here ^fccccccccc");
    for (keep, from, to, want) in [
        (
            was.clone(),
            "Lisbon.\n",
            "Lisbon.\ntyped last",
            format!("{was}\ntyped last"),
        ),
        // A page that is a header alone.
        (
            head.to_owned(),
            "Lisbon.\n",
            "Lisbon.\nmore\n",
            format!("{head}\nmore\n"),
        ),
        (
            format!("{head}\nmine\n"),
            "\n## From A\n\nMet in Lisbon.\n",
            "typed over\n## From A\n\nMet in Lisbon.\nbelow\n",
            format!("{head}\nmine\ntyped over\nbelow\n"),
        ),
    ] {
        let on = page("alex", "people/Alex Example.md", &keep);
        let change = merge(on, page("a", "people/A.md", other), "c1", "").unwrap();
        let one = after(&keep, &change);
        let theirs = one.replace(from, to);
        assert_ne!(theirs, one);
        assert_eq!(after(&theirs, &undo(&change, "c2", "")), want, "{theirs:?}");
    }
}

/// AC-10, R-16: a merged line the user moved is named also when the page was read back before the
/// undo, which gives the line an id of its own and counts it as told. The kept page's own line, given
/// one too, is not.
#[test]
fn a_merged_line_read_back_is_named() {
    let keep = "---\nid: k\ntype: person\n---\n## Now\n- plays chess ^faaaaaaaaa\n- mine\n";
    let other = "---\nid: g\ntype: person\n---\nMet in Lisbon.\n\n## Now\n- b two ^fbbbbbbbbb\n- typed there #private\n";
    let on = page("k", "people/K.md", keep);
    let change = merge(on, page("g", "people/G.md", other), "c1", "").unwrap();
    let one = after(keep, &change);
    let chess = "- plays chess ^faaaaaaaaa\n";
    let end = one.find("\n## From G").unwrap();
    for (typed, cut, want) in [
        ("- typed there #private\n", false, vec!["typed there"]),
        (
            "- Met in Lisbon.\n- typed there #private\n",
            true,
            vec!["Met in Lisbon.", "typed there"],
        ),
        ("- b two\n", true, vec!["b two"]),
    ] {
        let theirs = if cut { &one[..end + 1] } else { &one };
        let theirs = theirs.replacen(chess, &format!("{chess}{typed}- sails\n"), 1);
        let before = Before {
            page: "k",
            path: "people/K.md",
            facts: &facts(&one),
            now: Now::Read,
        };
        let mut n = 0;
        let read = by_hand(
            &[before],
            &[page("k", "people/K.md", &theirs)],
            &Names::default(),
            || {
                n += 1;
                format!("fnew00000{n}")
            },
        );
        assert_eq!(read.edits.len(), want.len() + 2, "{typed}");
        let mut left = theirs;
        for edit in read.edits.iter().chain(&undo(&change, "c2", "").edits) {
            if let Ok(Applied::Changed(new)) = apply(&left, &edit.edit) {
                left = new;
            }
        }
        let named = stayed(&undo(&change, "c2", ""), &left);
        let new = named.iter().filter(|s| s.line.contains(" ^fnew"));
        let (came, since): (Vec<_>, Vec<_>) = new.partition(|s| s.brought);
        let words = |all: Vec<&Stayed<'_>>| -> Vec<_> {
            let read = all.iter().filter_map(|s| Fact::read(s.line));
            read.map(|f| f.words).collect()
        };
        assert_eq!(words(came), want, "{left}");
        assert_eq!(words(since), ["sails"], "{left}");
    }
}

/// AC-10: any two pages, made of parts at random, are as they were to the byte once their merge is
/// undone, also when the undo is done twice over, as after a crash. What the user wrote in between is
/// on lines of its own, and no fact of theirs stops being one. Whatever they wrote, copied or moved,
/// each line that was not there before the merge is named, and no other.
#[test]
fn any_merge_undone() {
    let mut seed = 20_261_224_u64;
    let mut roll = |n: usize| {
        seed = seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        usize::try_from(seed >> 33).unwrap() % n
    };
    // More of them by hand: `KB_MERGES=100000`.
    let cases = std::env::var("KB_MERGES").map_or(1_000, |n| n.parse().unwrap());
    let mut made = 0;
    for case in 0..cases {
        let mut text = |id: &str, fact: char| {
            let mut text = format!("---\nid: {id}\ntype: person\n");
            text += [
                "",
                "aliases: [Lexi] # mine\n",
                "email:\n  - alex@acme.example\n",
            ][roll(3)];
            text += "---\n";
            let parts = [
                format!("# Page {id}\n"),
                "Met in Lisbon.\n".to_owned(),
                format!(
                    "## Now\n- likes tea ^{fact}aaaaaaaaa\n- mine\n### Work\n- sells ^{fact}bbbbbbbbb\n"
                ),
                "## Now\n".to_owned(),
                format!("## History\n- was away ^{fact}ccccccccc\n"),
                "## Notes\nCafé 🙂\n".to_owned(),
                "```\n## Now\n```\n".to_owned(),
            ];
            for part in parts {
                if roll(3) == 0 {
                    text += &"\n".repeat(roll(3));
                    text += &part;
                }
            }
            text += &"\n".repeat(roll(3));
            if roll(3) == 0 {
                text.truncate(text.trim_end().len());
            }
            if roll(4) == 0 {
                text.replace('\n', "\r\n")
            } else {
                text
            }
        };
        let (keep, gone) = (text("k", 'k'), text("g", 'g'));
        let on = page("k", "people/K.md", &keep);
        let Some(change) = merge(on, page("g", "people/G.md", &gone), "c1", "") else {
            panic!("{case} {keep:?} {gone:?}");
        };
        let step_on = |mut text: String, change: &Change, typed: bool| {
            let next = |done| match done {
                Ok(Applied::Changed(new)) => Some(new),
                Ok(Applied::Already) => None,
                // Under another heading since: the store refuses the whole undo.
                Ok(Applied::Theirs) if typed => None,
                other => panic!("{case} {other:?} {keep:?} {gone:?}"),
            };
            for edit in &change.edits {
                text = next(apply(&text, &edit.edit)).unwrap_or(text);
            }
            for edit in &change.parts {
                text = next(apply_part(&text, &edit.edit)).unwrap_or(text);
            }
            text
        };
        let step = |text: String, change: &Change| step_on(text, change, false);
        let one = step(keep.clone(), &change);
        let mut theirs = one.clone();
        let end = if keep.contains("\r\n") { "\r\n" } else { "\n" };
        let mut typed = Vec::new();
        for n in 0..1 + roll(3) {
            let line = match roll(8) {
                0 => "## History".to_owned(),
                1 => format!("## Mine {n}"),
                2 => format!("### Mine {n}"),
                3 => "### From other pages".to_owned(),
                4 => format!("typed {n}"),
                5 => "- likes tea".to_owned(),
                6 => "x Met in Lisbon.".to_owned(),
                _ => format!("- typed {n} ^u{n}aaaaaaaa"),
            };
            let ends: Vec<_> = theirs.match_indices('\n').map(|(at, _)| at + 1).collect();
            // Below the header, and often at the end.
            let from = theirs.match_indices("---").nth(1).unwrap().0;
            let ends: Vec<_> = ends.into_iter().filter(|at| *at > from).collect();
            let at = ends.get(roll(ends.len() + 2)).copied();
            let at = at.unwrap_or(theirs.len());
            let (before, after) = theirs.split_at(at);
            let gap = if before.ends_with('\n') { "" } else { end };
            let more = if after.is_empty() && roll(2) == 0 {
                ""
            } else {
                end
            };
            theirs = format!("{before}{gap}{line}{more}{after}");
            typed.push(line);
        }
        let left = step_on(theirs.clone(), &undo(&change, "c2", ""), true);
        let show = || format!("{case} {keep:?} {gone:?}\n{theirs}\n=>\n{left}");
        for line in typed.iter().map(String::as_str).chain(keep.lines()) {
            let count = |t: &str| t.lines().filter(|l| *l == line).count();
            let least = count(&keep) + typed.iter().filter(|t| *t == line).count();
            assert!(count(&left) >= least, "{line:?} {}", show());
        }
        let body = |t: &str| t.match_indices("---").nth(1).unwrap().0 + 3;
        let mut before: Vec<_> = keep[body(&keep)..].lines().map(str::trim).collect();
        let mut new: Vec<_> = left[body(&left)..].lines().map(str::trim).collect();
        new.retain(|l| {
            let known = before.iter().position(|b| b == l);
            let empty = l.is_empty() || *l == "```";
            let part = matches!(*l, "## Now" | "## History" | "### From other pages");
            known.map(|at| before.swap_remove(at)).is_none() && !empty && !part
        });
        let named: Vec<_> = stayed(&undo(&change, "c2", ""), &left)
            .iter()
            .map(|s| s.line)
            .collect();
        // Of two lines with the same words, either may be named.
        let words = |l: &str| Fact::read(l).map_or_else(|| l.to_owned(), |f| f.words);
        let mut new: Vec<_> = new.into_iter().map(words).collect();
        let mut named: Vec<_> = named.into_iter().map(words).collect();
        new.sort_unstable();
        named.sort_unstable();
        assert_eq!(named, new, "{}", show());
        let own = |t: &str| -> Vec<_> {
            let of = |id: &String| id.starts_with(['k', 'u']);
            let own = facts(t).into_iter().filter(|(id, _)| of(id));
            own.map(|(id, p)| (id, p.section, p.line)).collect()
        };
        let still = own(&left);
        assert!(own(&theirs).iter().all(|f| still.contains(f)), "{}", show());
        made += usize::from(one != keep);
        let back = undo(&change, "c2", "");
        let two = step(one.clone(), &back);
        assert_eq!(two, keep, "{case} {gone:?} {one:?}");
        assert_eq!(stayed(&back, &two), [], "{case}");
        assert_eq!(step(two.clone(), &back), keep, "{case} twice {gone:?}");
        assert_eq!(
            step(two, &undo(&back, "c3", "")),
            one,
            "{case} again {gone:?}"
        );
    }
    assert!(made * 5 > cases * 4, "{made}");
}

/// AC-10: nothing is added inside a block of code the user left open.
#[test]
fn nothing_goes_into_open_code() {
    let keep = format!("{ALEX}\n```\nopen\n");
    let other = "---\nid: a\ntype: person\n---\nMet in Lisbon\n";
    let on = page("alex", "people/Alex Example.md", &keep);
    let change = merge(on, page("a", "people/A.md", other), "c1", "").unwrap();
    let end = change.parts.last().unwrap();
    assert_eq!(apply_part(&keep, &end.edit), Ok(Applied::Hidden));
}

/// AC-10: what is not two people or two companies is not merged, nor a page with itself, nor two
/// that say one fact differently.
#[test]
fn not_merged() {
    let alex = page("alex", "people/Alex Example.md", ALEX);
    let other = |text: &str| merge(alex, page("a", "people/A.md", text), "c1", "").is_some();
    assert!(other(A));
    assert!(!other(&A.replace("id: a\n", "id: alex\n")));
    assert!(!other(&A.replace("type: person", "type: organisation")));
    assert!(!other(&A.replace("type: person", "type: [")));
    assert!(!other(&A.replace("fccccccccc", "faaaaaaaaa")));
    let project = |id: &str| format!("---\nid: {id}\ntype: context\n---\n# P\n");
    let (p, q) = (project("p"), project("q"));
    assert_eq!(
        merge(
            page("p", "contexts/P.md", &p),
            page("q", "contexts/Q.md", &q),
            "c1",
            ""
        ),
        None
    );
}

/// AC-10: names and texts that would break the page: quotes, no header key yet, a block of code
/// never closed, no line ending at the end.
#[test]
fn merge_of_awkward_pages() {
    let bare = "---\nid: alex\ntype: person\n---\n# Alex";
    let a = "---\nid: a\ntype: person\naliases: ['A: \"the\" one', 'no']\n---\nx\n~~~~\ncode ^fccccccccc\n";
    let change = merge(
        page("alex", "people/Alex.md", bare),
        page("a", "people/A.md", a),
        "c1",
        "",
    )
    .unwrap();
    let one = after(bare, &change);
    assert_eq!(
        header(&one).unwrap().aliases.as_slice(),
        ["A", "A: \"the\" one", "no"]
    );
    assert_eq!(after(&one, &undo(&change, "c2", "")), bare);
    let fact = Fact {
        id: "f0q7r4c9ze".into(),
        words: "plays chess".into(),
        ..Fact::default()
    };
    let (_, edits) = tell(
        &fact,
        None,
        page("alex", "people/Alex.md", &one),
        "2026-12-24",
    );
    assert!(
        matches!(apply(&one, &edits[0].edit), Ok(Applied::Changed(_))),
        "{one}"
    );
}

/// AC-10: a new page is what the user said yes to and no more, in a file any Mac can hold; telling
/// and undoing make none and take none away.
#[test]
fn nothing_new_without_a_yes() {
    let new = new_page(
        "p1",
        Kind::Person,
        " Ana  N\u{fa}\u{f1}ez ",
        Some("ana@acme.example"),
        &Names::default(),
    )
    .unwrap();
    assert_eq!(new.path, "people/Ana N\u{fa}\u{f1}ez.md");
    assert_eq!(
        new.text,
        "---\nid: p1\ntype: person\nemail: [\"ana@acme.example\"]\n---\n# Ana N\u{fa}\u{f1}ez\n"
    );
    let odd = new_page(
        "p2",
        Kind::Organisation,
        "../A/B: C",
        None,
        &Names::default(),
    )
    .unwrap();
    assert_eq!(odd.path, "organisations/-A-B- C.md");
    assert_eq!(header(&odd.text).unwrap().aliases.as_slice(), ["../A/B: C"]);
    let long = new_page(
        "p3",
        Kind::Context,
        &"\u{f1}".repeat(300),
        None,
        &Names::default(),
    )
    .unwrap();
    assert!(long.path.len() < 230);
    for (kind, name) in [
        (Kind::Person, " .. "),
        (Kind::Meeting, "Weekly"),
        (Kind::Me, "me"),
    ] {
        assert_eq!(
            new_page("p4", kind, name, None, &Names::default()),
            Err(NoPage::Name)
        );
    }

    let fact = Fact {
        id: "f0q7r4c9ze".into(),
        words: "met [[Somebody New]]".into(),
        kind: Some(FactKind::Event),
        ..Fact::default()
    };
    let (_, edits) = tell(
        &fact,
        None,
        page("alex", "people/Alex.md", ALEX),
        "2026-12-24",
    );
    assert!(edits.iter().all(|e| e.page == "alex"));
    let told = Change {
        id: "c1".into(),
        new_pages: vec![new],
        edits,
        ..Change::default()
    };
    let back = undo(&told, "c2", "");
    assert!(back.new_pages.is_empty() && back.gone_pages.is_empty());
}

/// AC-10: nothing the user wrote is dropped without a trace: a title of its own, their own keys and
/// the comments beside the ones that change.
#[test]
fn merge_keeps_what_is_beside() {
    let alex = ALEX.replace("aliases: [Lexi]", "aliases: [Lexi] # since school");
    let a = A.replace("# A. Example", "# Alexandra Example").replace(
        "email: ALEX@acme.example",
        "email: old@acme.example # do not use\nbirthday: 3 May",
    );
    let on = |id, path, text| Page { id, path, text };
    let keep = on("alex", "people/Alex Example.md", alex.as_str());
    let change = merge(keep, on("a", "people/A. Example.md", &a), "c1", "").unwrap();
    let one = after(&alex, &change);
    for kept in [
        "since school",
        "do not use",
        "birthday: 3 May",
        "Alexandra Example",
    ] {
        assert!(one.contains(kept), "{kept}: {one}");
    }
    let head = header(&one).unwrap();
    assert_eq!(
        head.aliases.as_slice(),
        ["Lexi", "A. Example", "Alexandra Example"]
    );
    assert_eq!(after(&one, &undo(&change, "c2", "")), alex);

    // A title that is a sentence is text, not a name.
    let said = a.replace(
        "# Alexandra Example",
        "# Alexandra, whom I met in Lisbon in 2019",
    );
    let change = merge(keep, on("a", "people/A. Example.md", &said), "c1", "").unwrap();
    let one = after(&alex, &change);
    assert_eq!(header(&one).unwrap().aliases.as_slice().len(), 2);
    assert!(one.contains("whom I met in Lisbon in 2019"));
    // One id twice with different words has to be settled first (R-16).
    let twice = A.replace("## History\n", "## History\n- something else ^fccccccccc\n");
    assert_eq!(
        merge(keep, on("a", "people/A. Example.md", &twice), "c1", ""),
        None
    );
}

/// AC-10: a header is read by its lines: a key of the user's that ends like one of ours stays whole,
/// and so does a # in a name.
#[test]
fn merge_reads_a_header_by_its_lines() {
    let own = "subtype: person\nnote: |\n  type: person\n  ```\nwork_email: x@a.example\n";
    let a = A.replacen("type: person\n", &format!("{own}type: person\n"), 1);
    let alex = ALEX.replace(
        "aliases: [Lexi]",
        "aliases: [\"C# guru\", F#, Lexi, Rock 'n Roll] # note",
    );
    let on = |id, path, text| Page { id, path, text };
    let keep = on("alex", "people/Alex Example.md", alex.as_str());
    let change = merge(keep, on("a", "people/A. Example.md", &a), "c1", "").unwrap();
    let one = after(&alex, &change);
    assert!(one.contains(own.trim_end()), "{one}");
    assert_eq!(
        header(&one).unwrap().aliases.as_slice(),
        ["C# guru", "F#", "Lexi", "Rock 'n Roll", "A. Example"]
    );
    assert_eq!(one.matches("guru").count(), 1, "{one}");
    assert_eq!(one.matches("Lexi").count(), 1, "{one}");
    assert!(one.contains("] # note\n"), "{one}");
    assert_eq!(one.matches("```").count() % 2, 0, "{one}");

    let said = A.replace("# A. Example", "# Met in Lisbon");
    let change = merge(keep, on("a", "people/A. Example.md", &said), "c1", "").unwrap();
    let one = after(&alex, &change);
    assert!(
        !header(&one)
            .unwrap()
            .aliases
            .as_slice()
            .contains(&"Met in Lisbon".to_owned())
    );
    assert!(one.contains("Met in Lisbon"));
}

/// AC-10, R-10: a merge brings the other page's lines from other pages too, a fact at home on one
/// of the two has no such line beside it, and an undo gives back both to the byte.
#[test]
fn a_merge_with_lines_from_other_pages() {
    let head = |id: &str| format!("---\nid: {id}\ntype: person\n---\n");
    let (a, b) = (
        "- knows [[K]] ^faaaaaaaaa",
        "- sells tea with [[G]] ^fbbbbbbbbb",
    );
    let keep = format!("{}## Now\n- mine\n\n### From other pages\n{a}\n", head("k"));
    let gone = format!("{}## Now\n{a}\n\n### From other pages\n{b}\n", head("g"));
    let change = merge(
        page("k", "people/K.md", &keep),
        page("g", "people/G.md", &gone),
        "c1",
        "",
    )
    .unwrap();
    let one = after(&keep, &change);
    let all = known(&one);
    let at = |id: &str| -> Vec<_> {
        let of = all.iter().filter(|(fact, _)| fact == id);
        of.map(|(_, p)| p.section).collect()
    };
    assert_eq!(at("faaaaaaaaa"), [Section::Now], "{one}");
    assert_eq!(at("fbbbbbbbbb"), [Section::Others], "{one}");
    assert!(one.contains("- mine\n"));
    assert_eq!(after(&one, &undo(&change, "c2", "")), keep);
}

fn names(pages: &[(&str, Option<&str>)]) -> Names {
    let mut names = Names::default();
    for (path, text) in pages {
        names.add(path, *text);
    }
    names
}

const SAM: &str = "---\nid: sam\ntype: person\naliases: [Sammy]\n---\n# Sam Sample\n";

/// A new page never takes a name that leads somewhere: not a file's, in any folder, nor another
/// name, whatever its case and accents, nor that of a page that is gone.
#[test]
fn a_new_page_takes_nobodys_name() {
    let mut all = names(&[
        ("people/Sam Sample.md", Some(SAM)),
        ("Notes/Apollo.md", Some("mine\n")),
    ]);
    all.gone("people/Dana Old.md");
    let make = |all: &Names, kind, name: &str| new_page("p", kind, name, None, all).unwrap();
    for (name, file) in [
        ("Sam Sample", "Sam Sample 2"),
        ("sam sámple", "sam sámple 2"),
        ("Sammy", "Sammy 2"),
        ("Apollo", "Apollo 2"),
        ("Dana Old", "Dana Old 2"),
        ("Sam", "Sam"),
    ] {
        let new = make(&all, Kind::Person, name);
        assert_eq!(new.path, format!("people/{file}.md"));
        // The name said is its title, and no other name of it: the old links stay where they led.
        assert!(
            new.text.ends_with(&format!("---\n# {name}\n")),
            "{}",
            new.text
        );
        assert_eq!(header(&new.text).unwrap().aliases.as_slice(), [""; 0]);
    }
    all.add(
        "organisations/Sam Sample 2.md",
        Some("---\nid: o\ntype: organisation\n---\n"),
    );
    assert_eq!(
        make(&all, Kind::Person, "Sam Sample").path,
        "people/Sam Sample 3.md"
    );
    // The name said counts too, where the file has to be called something else.
    let other = names(&[(
        "contexts/Sharp.md",
        Some("---\nid: s\ntype: context\naliases: [C#]\n---\n"),
    )]);
    let new = make(&other, Kind::Context, "C#");
    assert_eq!(new.path, "contexts/C- 2.md");
    assert_eq!(header(&new.text).unwrap().aliases.as_slice(), [""; 0]);
    // What a link cannot hold is not in the name of a file.
    let odd = make(&all, Kind::Context, "C# [old]|x^y");
    assert_eq!(odd.path, "contexts/C- -old--x-y.md");
    assert_eq!(
        header(&odd.text).unwrap().aliases.as_slice(),
        ["C# [old]|x^y"]
    );
}

/// A page whose header cannot be read may have the name, so only what surely is not there is made.
#[test]
fn a_page_that_cannot_be_read_may_have_the_name() {
    let broken = "---\nid: [\naliases: [Dana Vega]\n---\n# Alex\n";
    let path = "people/Alex.md";
    let make =
        |all: &Names, name: &str| new_page("p", Kind::Person, name, None, all).map(|p| p.path);
    let all = names(&[(path, Some(broken))]);
    assert_eq!(make(&all, "Dana Vega"), Err(NoPage::Unread(path.into())));
    assert_eq!(make(&all, "dána"), Err(NoPage::Unread(path.into())));
    assert_eq!(make(&all, "Noa"), Ok("people/Noa.md".into()));
    assert_eq!(make(&all, "Alex"), Err(NoPage::Unread(path.into())));
    // Nothing but a mark that goes on a letter, which is no word to look for.
    assert!(make(&all, "\u{345}").is_ok());
    let all = names(&[(path, None)]);
    assert_eq!(make(&all, "Noa"), Err(NoPage::Unread(path.into())));
}

/// A page renamed by hand keeps its old name, so that old links still lead to it.
#[test]
fn a_renamed_page_keeps_its_old_name() {
    let sam = |path: &'static str| page("sam", path, SAM);
    let after = |was: &str, path: &'static str, others: &[(&str, Option<&str>)]| {
        let mut all = names(others);
        all.add(path, Some(SAM));
        let done = renamed(was, sam(path), &all).unwrap();
        let text = done.edit.map(|part| {
            assert_eq!((part.page.as_str(), part.path.as_str()), ("sam", path));
            let Ok(Applied::Changed(text)) = apply_part(SAM, &part.edit) else {
                panic!("{part:?}")
            };
            text
        });
        let aliases = text.map(|t| header(&t).unwrap().aliases.as_slice().to_vec());
        (aliases.unwrap_or_default(), done.taken)
    };
    let list = |all: &[&str]| all.iter().map(|&n| n.to_owned()).collect::<Vec<_>>();
    let was = "people/Sam Sample.md";
    assert_eq!(
        after(was, "people/Samuel.md", &[]),
        (list(&["Sammy", "Sam Sample"]), false)
    );
    // Case and accents, or a name it has already: links lead there as they are.
    assert_eq!(after(was, "people/SAM Sámple.md", &[]), (list(&[]), false));
    // In another folder, the links that had the old one still lead there.
    assert_eq!(
        after(was, "people/old/Sam Sample.md", &[]),
        (list(&["Sammy", "people/Sam Sample"]), false)
    );
    assert_eq!(
        after("people/Sammy.md", "people/Samuel.md", &[]),
        (list(&[]), false)
    );
    // Somebody else is called so too: then the link is nobody's, and never theirs.
    let other = "---\nid: other\ntype: person\naliases: [Sam Sample]\n---\n";
    let others = [("people/Samantha.md", Some(other))];
    assert_eq!(
        after(was, "people/Samuel.md", &others),
        (list(&["Sammy", "Sam Sample", "people/Sam Sample"]), false)
    );
    // Another file has the name by now: a link by name is theirs, which only the user can tell, and
    // one with its folder still leads here.
    let others = [("organisations/Sam Sample.md", Some(other))];
    assert_eq!(
        after(was, "people/Samuel.md", &others),
        (list(&["Sammy", "Sam Sample", "people/Sam Sample"]), true)
    );
    assert!(
        renamed(
            was,
            page("sam", "people/S.md", "---\nid: [\n---\n"),
            &Names::default()
        )
        .is_none()
    );
}

/// Both of two with one name are renamed, one after the other: the links that had to say which
/// folder still lead to each.
#[test]
fn both_namesakes_are_renamed() {
    let text = |id: &str, kind: &str, aliases: &str| {
        format!("---\nid: {id}\ntype: {kind}\n{aliases}---\n# {id}\n")
    };
    let first = text("p", "person", "aliases: [Sam, people/Sam]\n");
    let second = text("o", "organisation", "");
    let all = names(&[
        ("people/P.md", Some(&first)),
        ("organisations/O.md", Some(&second)),
    ]);
    let done = renamed(
        "organisations/Sam.md",
        page("o", "organisations/O.md", &second),
        &all,
    );
    let part = done.unwrap().edit.unwrap();
    let Ok(Applied::Changed(second)) = apply_part(&second, &part.edit) else {
        panic!("{part:?}")
    };
    let aliases = header(&second).unwrap().aliases.as_slice().to_vec();
    assert_eq!(aliases, ["Sam", "organisations/Sam"]);
}

/// AC-10, R-16: a fact at home on the page that is kept stays there, without its line from the other
/// page; two that say it differently, or have it in different parts, are not merged.
#[test]
fn a_fact_on_both_pages() {
    let of = |id: &str, lines: &str| format!("---\nid: {id}\ntype: person\n---\n{lines}\n");
    let line = "- plays chess ^faaaaaaaaa";
    let now = format!("## Now\n{line}");
    let copy = format!("## Now\n### From other pages\n{line}");
    let merged = |keep: &str, gone: &str| {
        let (keep, gone) = (of("k", keep), of("g", gone));
        let keep = page("k", "people/K.md", &keep);
        let change = merge(keep, page("g", "people/G.md", &gone), "c1", "")?;
        Some((change.edits.len(), known(&after(keep.text, &change))))
    };
    let home = Placed {
        section: Section::Now,
        line: line.to_owned(),
    };
    // And no line of it is written again.
    let home = Some((0, vec![("faaaaaaaaa".to_owned(), home)]));
    assert_eq!(merged(&now, &copy), home);
    assert_eq!(merged(&now, &now), home);
    assert_eq!(merged(&copy.replace("chess", "go"), &now), None);
    assert_eq!(merged(&now, &now.replace("Now", "History")), None);
}

/// AC-10: a line that an undo takes from another page is not one that it left on this one.
#[test]
fn a_line_taken_from_another_page_is_not_left_here() {
    let line = "- plays chess ^faaaaaaaaa";
    let undo = |page: &str| Change {
        edits: vec![PageEdit {
            page: page.into(),
            path: "people/Alex Example.md".into(),
            edit: LineEdit {
                fact: "faaaaaaaaa".into(),
                from: Some(Placed {
                    section: Section::Now,
                    line: line.into(),
                }),
                to: None,
            },
        }],
        ..Change::default()
    };
    assert_eq!(stayed(&undo("sam"), ALEX), []);
    let left = Stayed {
        line,
        brought: true,
    };
    assert_eq!(stayed(&undo("alex"), ALEX), [left]);
}
