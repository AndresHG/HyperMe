//! Facts told, replaced, undone, struck and edited by hand (spec 12, AC-6, AC-7 and AC-14, the
//! parts that need no index).

use hyperme_core::knowledge::change::{Change, PageEdit, Struck};
use hyperme_core::knowledge::copies::{self, Names, spread};
use hyperme_core::knowledge::fact::{
    Before, ByHand, Fact, FactKind, Now, Page, fingerprint, follow, may_replace, strike, tell,
    undo, undo_what_stands,
};
use hyperme_core::knowledge::page::{
    Applied, LineEdit, Placed, Section, apply, copies as lines_from_others, facts, known,
    lines_of_facts,
};
use hyperme_core::knowledge::private::is_sensitive;

const TODAY: &str = "2026-12-23";
const ROLE: &str = "- works at [[Acme]] #role (2024-03 →) ^f3k9p2x7qa";
const CALLS: &str = "- prefers a call to email #preference (2026-11-12) · told ^f8d1x0m4rt";

fn text() -> String {
    format!(
        "---\nid: alex\ntype: person\n---\n# Alex Example\n\n*mine*\n\n## Now\n{ROLE}\n{CALLS}\n\n## History\n- worked at [[Globex]] (2021 → 2024-02) ^f1a4c6h3vy\n"
    )
}

fn page(text: &str) -> Page<'_> {
    let path = "people/Alex Example.md";
    Page {
        id: "alex",
        path,
        text,
    }
}

#[track_caller]
fn after(text: &str, edits: &[PageEdit]) -> String {
    edits.iter().fold(text.to_owned(), |text, e| {
        match apply(&text, &e.edit).unwrap() {
            Applied::Changed(new) => new,
            other => panic!("{other:?}: {e:?}"),
        }
    })
}

/// By hand on the one page.
fn by_hand(
    before: &[(String, Placed)],
    page: Page<'_>,
    new_id: impl FnMut() -> String,
) -> Vec<PageEdit> {
    let before = Before {
        page: page.id,
        path: page.path,
        facts: before,
        now: Now::Read,
    };
    hyperme_core::knowledge::copies::by_hand(&[before], &[page], &Names::default(), new_id).edits
}

fn new(words: &str, kind: FactKind) -> Fact {
    Fact {
        id: "f0q7r4c9ze".into(),
        words: words.into(),
        kind: Some(kind),
        dates: Some(TODAY.into()),
        ..Fact::default()
    }
}

/// R-9: every line of the page's form is read and written back as it was, whatever it holds.
#[test]
fn a_line_is_read_whole() {
    for line in [
        ROLE,
        CALLS,
        "- [ ] sends the [[Acme]] report by 2026-12-25 #commitment (2026-12-22) [[2026-12-22 Acme weekly]] ^f0q7r4c9ze",
        "- ~~is based in Lisbon~~ (wrong, 2026-12-23) ^f2m5c8j6us",
        "- was away (→ 2026-12-23) · told #private ^f2m5c8j6us",
        "- works with [[Globex]] ^f2m5c8j6us",
        "- likes C# (the language) and #music ^f2m5c8j6us",
        "- typed by hand",
    ] {
        assert_eq!(Fact::read(line).unwrap().line(), line);
    }
    let read = Fact::read(CALLS).unwrap();
    assert_eq!(read.words, "prefers a call to email");
    assert_eq!(read.kind, Some(FactKind::Preference));
    assert!(read.told && !read.private);
    assert_eq!(Fact::read(ROLE).unwrap().words, "works at [[Acme]]");
    let weekly = "- owes the report #commitment (2026-12-22) [[Acme weekly]] ^f0q7r4c9ze";
    let read = Fact::read(weekly).unwrap();
    assert_eq!(read.source.as_deref(), Some("Acme weekly"));
    assert_eq!(
        (read.kind, read.words.as_str()),
        (Some(FactKind::Commitment), "owes the report")
    );
    // A number in brackets is not a date, or striking it would lose it.
    assert_eq!(
        Fact::read("- desk phone (4512) ^f2m5c8j6us").unwrap().words,
        "desk phone (4512)"
    );
    for none in [
        "- ",
        "* a star",
        "words",
        "-  ^f2m5c8j6us",
        "- ^f2m5c8j6us",
        "- - -",
        "- [ ]",
    ] {
        assert_eq!(Fact::read(none), None, "{none}");
    }
}

/// AC-7, R-13: only current facts of the same kind on the page are offered, two at most, the
/// newest first; the one chosen goes to History with its end.
#[test]
fn told_offers_to_replace() {
    let text = text();
    let fact = new("prefers email", FactKind::Preference);
    let offered = may_replace(&fact, page(&text));
    assert_eq!(offered, [Fact::read(CALLS).unwrap()]);
    assert_eq!(may_replace(&new("x", FactKind::Risk), page(&text)), []);
    let more = text.replace(
        CALLS,
        &format!("{CALLS}\n- b #preference ^fbbbbbbbbb\n- c #preference ^fccccccccc"),
    );
    let words: Vec<_> = may_replace(&fact, page(&more))
        .into_iter()
        .map(|f| f.words)
        .collect();
    assert_eq!(words, ["c", "b"]);

    let (_, edits) = tell(&fact, offered.first(), page(&text), TODAY);
    let line = "- prefers email #preference (2026-12-23) · told ^f0q7r4c9ze";
    let ended =
        "- prefers a call to email #preference (2026-11-12 → 2026-12-23) · told ^f8d1x0m4rt";
    let want = text.replace(CALLS, line) + ended + "\n";
    assert_eq!(after(&text, &edits), want);
}

/// AC-7, R-14: undo gives back the page, what was replaced included, wherever it is asked from;
/// a second one changes nothing, and a line edited since is not written over.
#[test]
fn one_undo_two_places() {
    let text = text();
    let old = Fact::read(CALLS).unwrap();
    let (_, edits) = tell(
        &new("prefers email", FactKind::Preference),
        Some(&old),
        page(&text),
        TODAY,
    );
    let told = Change {
        id: "c1".into(),
        edits,
        ..Change::default()
    };
    let now = after(&text, &told.edits);
    let back = undo(&told, "c2", "");
    let undone = after(&now, &back.edits);
    let sorted = |t: &str| {
        let mut all = facts(t);
        all.sort_by(|a, b| a.0.cmp(&b.0));
        all
    };
    assert_eq!(sorted(&undone), sorted(&text));
    for e in &back.edits {
        assert_eq!(apply(&undone, &e.edit), Ok(Applied::Already));
    }
    let theirs = now.replace("prefers email", "prefers letters");
    assert_eq!(apply(&theirs, &back.edits[0].edit), Ok(Applied::Theirs));
}

/// AC-7, R-14: a wrong fact is struck on its page and known again by its words, however written;
/// undoing that forgets it was wrong.
#[test]
fn wrong_is_not_learned_again() {
    let text = text();
    let change = strike(&Fact::read(CALLS).unwrap(), page(&text), TODAY, "c1", "");
    let struck = "- ~~prefers a call to email~~ #preference (wrong, 2026-12-23) · told ^f8d1x0m4rt";
    assert!(after(&text, &change.edits).ends_with(&format!("{struck}\n")));
    assert_eq!(change.struck, [wrong("alex", "Prefers a  call, to EMAIL.")]);
    assert_ne!(change.struck, [wrong("alex", "prefers a call")]);
    let back = undo(&change, "c2", "");
    assert_eq!((back.struck.len(), back.undoes.as_deref()), (0, Some("c1")));
}

/// AC-6, R-16: a line typed under Now gets an id and counts as told, an edited one counts as told,
/// and lines of the user's elsewhere are left alone.
#[test]
fn typed_and_edited_lines() {
    let before = facts(&text());
    let text = text()
        .replace("(2024-03 →)", "(2024-04 →)")
        .replace(
            CALLS,
            &format!("{CALLS}\n- plays chess\n- plays chess\n* a star"),
        )
        .replace("## History\n", "## History\n- typed in History\n")
        + "\n## Notes\n- mine\n";
    let mut n = 0;
    let edits = by_hand(&before, page(&text), || {
        n += 1;
        format!("fnew00000{n}")
    });
    let want = text
        .replace("(2024-04 →) ^", "(2024-04 →) · told ^")
        .replacen("- plays chess\n", "- plays chess · told ^fnew000001\n", 1)
        .replacen("- plays chess\n", "- plays chess · told ^fnew000002\n", 1);
    let done = after(&text, &edits);
    assert_eq!(done, want);
    assert_eq!(by_hand(&facts(&done), page(&done), || unreachable!()), []);
}

/// AC-6, AC-14, R-26: the word list marks what is told about sick leave, and only suggests it for a
/// typed line (K-11); an edit never takes the mark off.
#[test]
fn private_marks_stay() {
    let text = text();
    let (fact, edits) = tell(
        &new("is on sick leave", FactKind::Status),
        None,
        page(&text),
        TODAY,
    );
    let line = "- is on sick leave #status (2026-12-23) · told #private ^f0q7r4c9ze";
    assert!(fact.private && after(&text, &edits).contains(line));

    let typed = text.replace(CALLS, "- está de baja médica\n- prefers tea");
    let ids = ["fnew000001", "fnew000002"];
    let mut ids = ids.iter().map(|i| (*i).to_owned());
    let done = after(&typed, &by_hand(&[], page(&typed), || ids.next().unwrap()));
    assert!(done.contains("- está de baja médica · told ^fnew000001\n"));
    assert!(done.contains("- prefers tea · told ^fnew000002\n"));
    assert!(is_sensitive("está de baja médica") && !is_sensitive("prefers tea"));
    let edited = text.replace("a call to email", "to work from home, on sick leave");
    let done = after(
        &edited,
        &by_hand(&facts(&text), page(&edited), || unreachable!()),
    );
    assert!(done.contains("on sick leave #preference (2026-11-12) · told ^f8d1x0m4rt\n"));

    let marked = (
        "fnew000001".to_owned(),
        Placed {
            section: Section::Now,
            line: "- is away · told #private ^fnew000001".into(),
        },
    );
    let edited = text.replace(CALLS, "- is back in May · told ^fnew000001");
    let done = after(
        &edited,
        &by_hand(&[marked], page(&edited), || unreachable!()),
    );
    assert!(done.contains("- is back in May · told #private ^fnew000001\n"));
}

/// R-26: a private word with a possessive is still one.
#[test]
fn possessives_are_private() {
    for said in ["He has HIV's symptoms", "his stroke\u{2019}s effects"] {
        assert!(
            hyperme_core::knowledge::private::is_sensitive(said),
            "{said}"
        );
    }
}

/// R-26: words of one's work that begin like a private one are not marked.
#[test]
fn ordinary_work_is_not_private() {
    for line in [
        "prefers a call to email",
        "lleva el proyecto Atalaya",
        "sin embargo, prefiere el correo",
        "lleva el proceso judicial de Acme",
        "nominated for the design award",
        "disabled the old page",
        "revisa el diagnóstico del servidor",
        "sells to hospitals",
        "Acme se opera desde Madrid",
        "his ex-colleague runs Globex",
        "da de baja el servidor antiguo",
        "owes us the usage report",
        "trabaja en Transportes Vega",
    ] {
        assert!(!is_sensitive(line), "{line}");
    }
    for line in [
        "Está DE BAJA hasta mayo",
        "is pregnant",
        "le han subido el sueldo",
        "se ha divorciado",
        "tiene migrañas",
        "la operan de la rodilla",
        "cobra 60.000 al año",
        "earns 85k",
        "se ha separado",
        "permiso de maternidad desde mayo",
        "had a stroke",
        "her ex-husband",
        "embargo de su casa",
        "de baja me\u{301}dica",
        "had a heart attack",
        "ha perdido a su madre",
        "es judía",
    ] {
        assert!(is_sensitive(line), "{line}");
    }
}

fn placed(line: &str) -> (String, Placed) {
    let id = line.rsplit('^').next().unwrap().to_owned();
    let line = line.to_owned();
    (
        id,
        Placed {
            section: Section::Now,
            line,
        },
    )
}

/// Edits by hand until nothing is left to do, as at each opening of the folder.
fn settled(before: &[(String, Placed)], text: &str) -> String {
    let mut n = 0;
    let mut new_id = || {
        n += 1;
        format!("fnew00000{n}")
    };
    let done = after(text, &by_hand(before, page(text), &mut new_id));
    assert_eq!(
        by_hand(&facts(&done), page(&done), &mut new_id),
        [],
        "again: {done}"
    );
    done
}

/// AC-6, R-26: the private mark taken off alone comes back, and the user's own counts wherever
/// they put it and however they write it.
#[test]
fn the_private_mark_is_the_users_to_put_anywhere() {
    let marked = placed("- is away · told #private ^fnew000001");
    let off = text().replace(CALLS, "- is away · told ^fnew000001");
    assert!(settled(&[marked], &off).contains("- is away · told #private ^fnew000001\n"));
    for own in [
        "leaves soon #private #hr",
        "#private leaves soon",
        "leaves #Private.",
        "leaves (#private)",
    ] {
        let typed = text().replace(CALLS, &format!("- {own}"));
        let done = settled(&[], &typed);
        assert!(
            done.contains(&format!("- {own} · told #private ^fnew000001\n")),
            "{done}"
        );
        let (fact, _) = tell(&new(own, FactKind::Status), None, page(&text()), TODAY);
        assert!(fact.private, "{own}");
    }
    assert!(!is_sensitive("moves to #privateer"));
}

/// AC-7, R-4: a line the user wrote in their own way can be struck and replaced like any other.
#[test]
fn a_line_in_the_users_own_form_can_be_struck() {
    for own in [
        "- prefers tea (2026-11-12) #preference ^f8d1x0m4rt",
        "- prefers  tea   #preference ^f8d1x0m4rt",
    ] {
        let text = text().replace(CALLS, own);
        let fact = page(&text).current().pop().unwrap();
        let done = after(&text, &strike(&fact, page(&text), TODAY, "c1", "").edits);
        assert!(
            !done.contains(own)
                && done.contains("tea~~ #preference (wrong, 2026-12-23) ^f8d1x0m4rt")
        );
        let (_, edits) = tell(
            &new("prefers milk", FactKind::Preference),
            Some(&fact),
            page(&text),
            TODAY,
        );
        assert!(after(&text, &edits).contains("tea #preference ("), "{own}");
    }
}

/// AC-6, R-16: what is typed after a line's id is part of the same fact.
#[test]
fn typed_after_the_id() {
    let before = [placed(CALLS)];
    let typed = text().replace(CALLS, &format!("{CALLS} #private"));
    let want = "- prefers a call to email #preference (2026-11-12) · told #private ^f8d1x0m4rt\n";
    assert!(settled(&before, &typed).contains(want));
    let typed = text().replace(CALLS, &format!("{CALLS} on Mondays"));
    let done = settled(&before, &typed);
    assert!(
        done.contains("on Mondays · told ^f8d1x0m4rt\n") && !done.contains("fnew"),
        "{done}"
    );
    // The words are gone: nothing is made of an id alone.
    let cleared = text().replace(CALLS, "- ^f8d1x0m4rt");
    assert_eq!(settled(&before, &cleared), cleared);
}

/// AC-6: a line copied by hand with its id settles, and is not written again at each opening.
#[test]
fn a_copied_line_settles() {
    let before = [placed(CALLS)];
    let edited = CALLS.replace("a call", "a letter").replace(" · told", "");
    for copies in [format!("{edited}\n{edited}"), format!("{CALLS}\n{edited}")] {
        let done = settled(&before, &text().replace(CALLS, &copies));
        assert_eq!(done.matches(" · told ^f8d1x0m4rt").count(), 2, "{done}");
    }
}

/// AC-7: the edges of telling, ending and undoing.
#[test]
fn told_whole_and_ended_once() {
    let text = text();
    let mut fact = new("prefers\n  email ", FactKind::Preference);
    fact.private = true;
    let (told, edits) = tell(&fact, None, page(&text), TODAY);
    assert_eq!((told.words.as_str(), told.private), ("prefers email", true));
    assert!(
        after(&text, &edits).contains("- prefers email #preference (2026-12-23) · told #private ^")
    );
    for (dates, want) in [
        ("2024-03 →", "(2024-03 → 2026-12-23)"),
        ("", "(→ 2026-12-23)"),
    ] {
        let old = if dates.is_empty() {
            "- a role #role ^f3k9p2x7qa".into()
        } else {
            format!("- a role #role ({dates}) ^f3k9p2x7qa")
        };
        let text = text.replace(ROLE, &old);
        let old = page(&text).current().remove(0);
        let (_, edits) = tell(&new("b", FactKind::Role), Some(&old), page(&text), TODAY);
        assert!(after(&text, &edits).contains(&format!("- a role #role {want} ^f3k9p2x7qa")));
    }
    assert_eq!(
        may_replace(
            &Fact {
                kind: None,
                ..fact.clone()
            },
            page(&text)
        ),
        []
    );
    let itself = Fact::read(CALLS).unwrap();
    assert_eq!(may_replace(&itself, page(&text)), []);
    for (a, b) in [
        ("uses C", "uses C++"),
        ("uses C", "uses C#"),
        ("option 1", "option 2"),
    ] {
        assert_ne!(fingerprint(a), fingerprint(b));
    }
    assert_eq!(
        fingerprint("[x] sends the [[Acme]] report"),
        fingerprint("Sends the Acme report")
    );
    assert_eq!(fingerprint("la no\u{301}mina"), fingerprint("la nómina"));
}

const ALEX: &str = "people/Alex Example.md";
const ACME: &str = "organisations/Acme.md";

fn acme(line: &str) -> String {
    format!(
        "---\nid: acme\ntype: organisation\n---\n# Acme\n\n## Now\n- buys in March ^fbbbbbbbbb\n{line}\n"
    )
}

/// By hand on Alex's page and Acme's, each as it was and as it is now; `None` when it is unsure.
fn both(was: [&str; 2], now: [Option<&str>; 2]) -> (ByHand, [String; 2]) {
    let known = was.map(facts);
    let all: Vec<_> = [("alex", ALEX), ("acme", ACME)]
        .into_iter()
        .zip(now)
        .filter_map(|((id, path), text)| text.map(|text| Page { id, path, text }))
        .collect();
    let before: Vec<_> = known
        .iter()
        .zip(now)
        .zip([("alex", ALEX), ("acme", ACME)])
        .map(|((facts, now), (page, path))| Before {
            page,
            path,
            facts,
            now: now.map_or(Now::Unsure, |_| Now::Read),
        })
        .collect();
    let done = hyperme_core::knowledge::copies::by_hand(&before, &all, &Names::of(&all), || {
        "fnew000001".into()
    });
    let on = |page: &str, text: Option<&str>| {
        let edits: Vec<_> = done
            .edits
            .iter()
            .filter(|e| e.page == page)
            .cloned()
            .collect();
        after(text.unwrap_or_default(), &edits)
    };
    let texts = [on("alex", now[0]), on("acme", now[1])];
    (done, texts)
}

/// Words that are wrong of whom a page is about.
fn wrong(page: &str, words: &str) -> Struck {
    Struck {
        page: page.into(),
        words: fingerprint(words),
    }
}

/// K-13: what is deleted on one page is wrong of that one only, though another says it of itself.
#[test]
fn wrong_of_one_page_only() {
    let (text, acme) = (text(), acme("- prefers a call to email ^f7aaaaaaaa"));
    let without = text.replace(&format!("{CALLS}\n"), "");
    let (done, _) = both([&text, &acme], [Some(&without), Some(&acme)]);
    assert_eq!(done.struck, [wrong("alex", "prefers a call to email")]);
    // The same line twice on a page, and one of them goes: nothing is wrong.
    let twice = text.replace("## Now\n", "## Now\n- prefers a call to email\n");
    let (done, _) = both([&twice, &acme], [Some(&text), Some(&acme)]);
    assert!(done.struck.is_empty(), "{done:?}");
}

/// AC-6, R-16: a line deleted on its page is not learned again, unless the same words are still
/// said; while a page is missing nothing counts as deleted (R-7).
#[test]
fn deleted_line() {
    let (text, acme) = (text(), acme("- mine"));
    let without = text.replace(&format!("{CALLS}\n"), "");
    let (done, _) = both([&text, &acme], [Some(&without), Some(&acme)]);
    assert_eq!(done.struck, [wrong("alex", "prefers a call to email")]);
    assert!(done.held.is_empty() && done.differ.is_empty());

    // The same with something else typed on the page, lower down or in its place.
    let red = "- owns a red bicycle";
    for now in [
        without.replace("## Now\n", &format!("## Now\n{red}\n")),
        text.replace(CALLS, red),
    ] {
        let (done, [page, _]) = both([&text, &acme], [Some(&now), Some(&acme)]);
        assert_eq!(
            done.struck,
            [wrong("alex", "prefers a call to email")],
            "{page}"
        );
        assert!(page.contains("- owns a red bicycle · told ^"), "{page}");
    }

    // Its words moved under History without its id: he still says them.
    let past = without.replace("## History\n", "## History\n- prefers a call to email\n");
    let (done, _) = both([&text, &acme], [Some(&past), Some(&acme)]);
    assert!(past != without && done.struck.is_empty(), "{done:?}");

    // The same when its own words end like an id cut short.
    let odd = text.replace("prefers a call to email", "prefers a call ^f");
    let past = odd.replace(
        &format!("{}\n", CALLS.replace("a call to email", "a call ^f")),
        "",
    );
    let past = past.replace("## History\n", "## History\n- prefers a call ^f\n");
    let (done, _) = both([&odd, &acme], [Some(&past), Some(&acme)]);
    assert!(past != odd && done.struck.is_empty(), "{done:?}");

    // Its words rubbed out.
    let cleared = text.replace(CALLS, "- ^f8d1x0m4rt");
    let (done, _) = both([&text, &acme], [Some(&cleared), Some(&acme)]);
    assert_eq!(done.struck.len(), 1);
    assert!(done.edits.iter().all(|e| e.page != "alex"));

    let (done, _) = both([&text, &acme], [Some(&without), None]);
    assert_eq!(
        (done.struck.len(), done.held),
        (0, vec!["f8d1x0m4rt".to_owned()])
    );

    let twice = text.replace(
        CALLS,
        &format!("{CALLS}\n- prefers a call to email ^fccccccccc"),
    );
    let (done, _) = both([&twice, &acme], [Some(&text), Some(&acme)]);
    assert_eq!(
        done,
        ByHand {
            edits: done.edits.clone(),
            ..ByHand::default()
        }
    );
}

/// AC-6, R-16: a line moved to another page is at home there with its id, edited on the way or not.
#[test]
fn moved_line() {
    let (text, was) = (text(), acme("- [x] signed · told ^fddddddddd"));
    let without = text.replace(&format!("{CALLS}\n"), "");
    let there = was.clone() + CALLS + "\n";
    let (done, _) = both([&text, &was], [Some(&without), Some(&there)]);
    assert_eq!(done, ByHand::default());

    let edited = there
        .replace("a call to email", "letters")
        .replace(" · told ^f8", " ^f8");
    let (done, [_, page]) = both([&text, &was], [Some(&without), Some(&edited)]);
    assert!(page.contains("- prefers letters #preference (2026-11-12) · told ^f8d1x0m4rt\n"));
    assert!(done.struck.is_empty() && done.differ.is_empty());
}

/// AC-6, R-16: two copies that say different things both stay and are asked about; two that say the
/// same are one fact, on a page that changed or not.
#[test]
fn copies_that_differ() {
    let (text, was) = (text(), acme("- mine ^fddddddddd"));
    let copied = was.clone() + CALLS + "\n";
    let (done, _) = both([&text, &was], [Some(&text), Some(&copied)]);
    assert_eq!(done, ByHand::default());
    let edited = copied.replace("a call to email", "letters");
    let (done, [alex, acme]) = both([&text, &was], [Some(&text), Some(&edited)]);
    assert_eq!(done.differ, ["f8d1x0m4rt"]);
    assert_eq!(
        (alex.as_str(), acme.as_str()),
        (text.as_str(), edited.as_str())
    );
    assert!(done.struck.is_empty());
    // Where it comes from counts too.
    let from =
        |text: &str, day: &str| text.replace("(2026-11-12)", &format!("(2026-11-12) [[{day}]]"));
    let two = [from(&text, "Monday call"), from(&copied, "Friday call")];
    let (done, _) = both([&text, &was], [Some(&two[0]), Some(&two[1])]);
    assert_eq!(done.differ, ["f8d1x0m4rt"]);

    let alex = Before {
        page: "alex",
        path: ALEX,
        facts: &facts(&text),
        now: Now::Same,
    };
    let page = Page {
        id: "acme",
        path: ACME,
        text: &edited,
    };
    let known = facts(&was);
    let there = Before {
        page: "acme",
        path: ACME,
        facts: &known,
        now: Now::Read,
    };
    let done = hyperme_core::knowledge::copies::by_hand(
        &[alex, there],
        &[page],
        &Names::default(),
        || unreachable!(),
    );
    assert_eq!(done.differ, ["f8d1x0m4rt"]);
}

/// AC-6: a line whose id was rubbed out keeps it, and its private mark.
#[test]
fn id_rubbed_out() {
    let marked = "- is away · told #private ^f8d1x0m4rt";
    let was = text().replace(CALLS, marked);
    let now = was.replace(marked, "- is away");
    let acme = acme("- mine ^fddddddddd");
    let (done, [page, _]) = both([&was, &acme], [Some(&now), Some(&acme)]);
    assert_eq!(page, was);
    assert!(done.struck.is_empty());
}

/// AC-6, R-16: a line that is still in the file where HyperMe does not read it is held, and not
/// taken for deleted: in a block of code not closed yet, nested, in another kind of list, under a
/// heading of the user's. Put back without its private mark, it has it again.
#[test]
fn still_in_the_file_is_not_deleted() {
    let was = text().replace(" · told ^f8", " · told #private ^f8");
    let line = CALLS.replace(" ^", " #private ^");
    let acme = acme("- mine ^fddddddddd");
    for now in [
        was.replace("*mine*", "```\nnot closed yet"),
        was.replace(&line, &format!("  {line}")),
        was.replace(&line, &format!("\t{line}")),
        was.replace("\n- ", "\n* "),
        was.replace(&line, &line.replacen("- ", "1. ", 1)),
        was.replace("## Now", "## Facts"),
        was.replace(&format!("{line}\n"), "") + "\n## Notes\n" + &line + "\n",
    ] {
        let (done, [page, _]) = both([&was, &acme], [Some(&now), Some(&acme)]);
        assert!(done.held.contains(&"f8d1x0m4rt".to_owned()), "{now}");
        assert!(done.struck.is_empty() && page == now, "{now}");
    }
    let back = was.replace(" #private ^", " ^");
    assert_eq!(settled(&facts(&was), &back), was);
}

/// AC-6, R-26: a line whose end was typed again is the same fact, by what is left of its id or by
/// its place, and keeps its mark. Known by its place only, its old words are struck: it may be
/// another fact in the place of one deleted.
#[test]
fn end_typed_again() {
    let line = "- is on leave (2026-12-01) · told #private ^f8d1x0m4rt";
    let was = text().replace(CALLS, line);
    let acme = acme("- mine ^fddddddddd");
    for (typed, want) in [
        (
            "- is on leave until May",
            "- is on leave until May · told #private ^f8d1x0m4rt",
        ),
        ("- is on leave (2026-12-01) · told #private ^f8d1x", line),
        ("- is on leave (2026-12-01) · told #private ^", line),
        (
            "- is off till May · told ^f8d",
            "- is off till May · told #private ^f8d1x0m4rt",
        ),
        (
            "- is on leave (2026-12-01) · told #private\u{a0}^f8d1x0m4rt",
            line,
        ),
    ] {
        let (done, [page, _]) = both(
            [&was, &acme],
            [Some(&was.replace(line, typed)), Some(&acme)],
        );
        assert_eq!(page, was.replace(line, want), "{typed}");
        assert_eq!(
            done.struck.len(),
            usize::from(typed.ends_with("May")),
            "{typed}"
        );
    }
    // Which of two new lines it was cannot be told: both are kept from others.
    let two = was.replace(line, "- one thing\n- another");
    assert_eq!(settled(&facts(&was), &two).matches("#private").count(), 2);
}

/// AC-7, R-14: a fact whose line is on the page twice leaves Now whole when it is struck or
/// replaced.
#[test]
fn a_copy_does_not_stay_current() {
    let text = text().replace(CALLS, &format!("{CALLS}\n- between ^fccccccccc\n{CALLS}"));
    let fact = Fact::read(CALLS).unwrap();
    let struck = after(&text, &strike(&fact, page(&text), TODAY, "c1", "").edits);
    let (_, edits) = tell(
        &new("b", FactKind::Preference),
        Some(&fact),
        page(&text),
        TODAY,
    );
    for done in [&struck, &after(&text, &edits)] {
        let now = page(done).current();
        assert!(!now.iter().any(|f| f.id == fact.id), "{done}");
        assert_eq!(done.matches("^f8d1x0m4rt").count(), 1, "{done}");
    }
}

/// R-11: an end the user wrote stays, and what had not begun is not given one before its start.
#[test]
fn an_end_already_there_stays() {
    for (dates, want) in [
        ("2021 → 2024-02", "2021 → 2024-02"),
        ("→ 2024-02", "→ 2024-02"),
        ("2027-01-15", "2027-01-15"),
        ("2027 →", "2027 →"),
        ("2026-12", "2026-12 → 2026-12-23"),
    ] {
        let text = text().replace("2024-03 →", dates);
        let old = page(&text).current().remove(0);
        let (_, edits) = tell(&new("b", FactKind::Role), Some(&old), page(&text), TODAY);
        let want = format!("#role ({want}) ^f3k9p2x7qa");
        assert!(after(&text, &edits).contains(&want), "{dates}");
    }
}

/// AC-6, R-16, R-26: in doubt about which fact a line was, no id goes to the wrong one, no mark is lost
/// and the words nobody says any more are struck; what is still in the file is nobody else's id.
#[test]
fn in_doubt_nothing_is_taken() {
    const CHESS: &str = "- plays chess ^f8d1x0m4rt";
    const AWAY: &str = "- is away · told #private ^f7bbbbbbbb";
    let was = text().replace(CALLS, &format!("{CHESS}\n{AWAY}"));
    let acme = acme("- mine ^fddddddddd");
    let now = |lines: &str| was.replace(&format!("{CHESS}\n{AWAY}"), lines);
    let by = |was: &str, now: &str| {
        let (done, [page, _]) = both([was, &acme], [Some(now), Some(&acme)]);
        (done, page)
    };

    // One deleted, and of the other's id only what both have.
    let (done, page) = by(&was, &now("- is away till May · told ^f"));
    assert!(
        done.struck.len() == 2 && !page.contains("^f8d1x0m4rt"),
        "{page}"
    );
    assert!(
        page.contains("- is away till May · told #private ^f"),
        "{page}"
    );

    // Two lines typed again at once are the two that were there, in their order. They may have
    // changed places, so both keep the mark.
    let (done, page) = by(&was, &now("- plays chess weekly\n- is away until May"));
    assert_eq!(done.struck.len(), 2);
    let both_again = "- plays chess weekly · told #private ^f8d1x0m4rt\n- is away until May · told #private ^f7bbbbbbbb\n";
    assert!(page.contains(both_again), "{page}");
    // Three in the place of two: which are they?
    let (done, page) = by(&was, &now("- chess\n- boats\n- away"));
    assert!(
        done.struck.len() == 2 && !page.contains("^f8d1x0m4rt"),
        "{page}"
    );

    // The line is under Notes, or nested, and another is in its place.
    for lines in [
        format!("{CHESS}\n- owns a boat\n\n## Notes\n{AWAY}"),
        format!("{CHESS}\n- owns a boat\n  {AWAY}"),
    ] {
        let (done, page) = by(&was, &now(&lines));
        assert_eq!(done.held, ["f7bbbbbbbb"], "{page}");
        // The next day too, with the fact still known.
        let known = was.clone();
        let (next, later) = by(
            &known,
            &page.replace("- owns a boat", "- buys in March\n- owns a boat"),
        );
        assert_eq!(next.held, ["f7bbbbbbbb"], "{later}");
        for text in [&page, &later] {
            assert_eq!(text.matches("f7bbbbbbbb").count(), 1, "{text}");
            assert_eq!(text.matches("#private").count(), 1, "{text}");
        }
    }

    // What the user wrote after a ^ is theirs.
    for (typed, want) in [
        (
            "- plays chess weekly ^ref1",
            "- plays chess weekly ^ref1 · told ^f8d1x0m4rt",
        ),
        (
            "- the table is 3 m ^2",
            "- the table is 3 m ^2 · told ^f8d1x0m4rt",
        ),
    ] {
        let (_, page) = by(&was, &now(&format!("{typed}\n{AWAY}")));
        assert!(page.contains(want), "{page}");
    }

    // With a page that cannot be read, the line may be there: its place says nothing.
    let typed = now(&format!("{CHESS}\n- owns a boat"));
    let (done, [page, _]) = both([&was, &acme], [Some(&typed), None]);
    assert!(!page.contains("f7bbbbbbbb"), "{page}");
    assert!(done.held.contains(&"f7bbbbbbbb".to_owned()) && done.struck.is_empty());
}

/// R-26: a line without its id that says what a private fact says is private, whichever fact it is
/// taken for. Under History a line of the user's own is no fact, whatever goes beside it.
#[test]
fn private_words_stay_private() {
    let two = "- is on leave · told ^faaaaaaaaa\n- is on leave · told #private ^fbbbbbbbbb";
    let was = text().replace(CALLS, two);
    let other = acme("- is on leave · told #private ^fdddddddd1");
    let bare = was.replace(two, "- is on leave");
    let (_, [page, _]) = both([&was, &other], [Some(&bare), Some(&other)]);
    assert!(page.contains("- is on leave · told #private ^"), "{page}");
    // A copy without its id beside the line itself, with or without a piece of it.
    let one = text().replace(CALLS, "- is on leave · told #private ^faaaaaaaaa");
    for copy in ["- is on leave", "- is on leave · told ^faa"] {
        let copied = one.replace("- is on leave", &format!("{copy}\n- is on leave"));
        let done = settled(&facts(&one), &copied);
        assert_eq!(done.matches("#private").count(), 2, "{done}");
        assert_eq!(done.matches("^faa").count(), 1, "{done}");
    }
    // Of two facts with the same words, a line is its own page's.
    let same = text().replace(CALLS, "- buys in March ^faaaaaaaaa");
    let other = acme("");
    let gone = other.replace("- buys in March ^fbbbbbbbbb", "- buys in March");
    let without = same.replace("- buys in March ^faaaaaaaaa\n", "");
    let (_, [_, page]) = both([&same, &other], [Some(&without), Some(&gone)]);
    assert!(
        page.contains("- buys in March · told ^fbbbbbbbbb")
            || page.contains("- buys in March ^fbbbbbbbbb"),
        "{page}"
    );
    // What is left of an id is of nobody when it also fits a fact still there.
    let copied = same.replace(
        "- buys in March ^faaaaaaaaa",
        "- buys in March ^faaaaaaaaa\n- buys in May ^f",
    );
    let empty = other.replace("- buys in March ^fbbbbbbbbb\n", "");
    let (_, [page, _]) = both([&same, &other], [Some(&copied), Some(&empty)]);
    assert!(page.contains("- buys in May · told ^fnew000001"), "{page}");
    // Pasted without it on another page, while its own cannot be read.
    let mine = acme("- mine ^fddddddddd");
    let pasted = mine.clone() + "- is on leave\n";
    let known = [facts(&mine), facts(&one)];
    let before = [("acme", ACME, 0, Now::Read), ("alex", ALEX, 1, Now::Unsure)].map(
        |(page, path, n, now)| Before {
            page,
            path,
            facts: &known[n],
            now,
        },
    );
    let on = Page {
        id: "acme",
        path: ACME,
        text: &pasted,
    };
    let done = hyperme_core::knowledge::copies::by_hand(&before, &[on], &Names::default(), || {
        "fnew000001".into()
    });
    assert!(after(&pasted, &done.edits).contains("- is on leave · told #private ^fnew000001"));

    let past = "- worked at [[Globex]] (2021 → 2024-02) ^f1a4c6h3vy";
    let was = text().replace(past, &format!("{past}\n- lived abroad ^fccccccccc"));
    let now = was.replace(
        &format!("{past}\n- lived abroad ^fccccccccc"),
        "- worked at Globex, in sales",
    );
    let (done, _) = both([&was, &mine], [Some(&now), Some(&mine)]);
    assert_eq!(done.struck.len(), 2, "{done:?}");
    assert!(done.edits.iter().all(|e| e.page != "alex"), "{done:?}");
}

/// AC-6, R-16, R-26: whatever the user does to the lines of two pages, in thousands of ways nobody
/// thought of (40,000 were run once, on 24 December 2026): their words stay, a line that keeps its
/// id or its words keeps its mark, no id goes to a second line, what was deleted is struck and nothing
/// that is still said, and a second look finds nothing to do.
#[test]
fn any_edit_by_hand() {
    let mut seed = 20_261_224_u64;
    let mut roll = |n: usize| {
        seed = seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        usize::try_from(seed >> 33).unwrap() % n
    };
    struct Was {
        n: usize,
        /// Which words it says: two facts may say the same.
        says: usize,
        private: bool,
        /// Its page, and whether it is under History.
        at: (usize, usize),
    }
    let names = [("alex", ALEX), ("acme", ACME)];
    let cases = std::env::var("KB_EDITS").map_or(2_000, |n| n.parse().unwrap());
    let mut struck = 0;
    for case in 0..cases {
        let line_end = if roll(5) == 0 { "\r\n" } else { "\n" };
        let id = |n: usize| format!("f{n}aaaaaaaa");
        let mut was: Vec<Was> = Vec::new();
        for n in 0..1 + roll(6) {
            let says = if roll(5) == 0 && n > 0 {
                was[roll(n)].says
            } else {
                n
            };
            let at = (usize::from(roll(3) == 0), usize::from(roll(3) == 0));
            was.push(Was {
                n,
                says,
                private: roll(2) == 0,
                at,
            });
        }
        let twin = |f: &Was| was.iter().any(|g| g.n != f.n && g.says == f.says);
        let line = |f: &Was| {
            let mark = if f.private { " #private" } else { "" };
            format!("- w{} says so · told{mark} ^{}", f.says, id(f.n))
        };
        // The lines of each page: Now, History, Notes.
        type Lines = [[Vec<String>; 3]; 2];
        let texts = |all: &Lines| -> Vec<String> {
            let page = |(lines, (id, _)): (&[Vec<String>; 3], (&str, &str))| {
                let [now, past, notes] = lines.each_ref().map(|l| l.join("\n"));
                let text = format!(
                    "---\nid: {id}\ntype: person\n---\n\n## Now\n{now}\n\n## History\n{past}\n\n## Notes\n{notes}\n"
                );
                text.replace('\n', line_end)
            };
            all.iter().zip(names).map(page).collect()
        };
        let (mut before, mut after_all) = (Lines::default(), Lines::default());
        let mut deleted = Vec::new();
        for f in &was {
            let (page, part) = f.at;
            let whole = line(f);
            before[page][part].push(whole.clone());
            let said = format!("- w{} says so", f.says);
            let mut put = |page: usize, part: usize, line: String| after_all[page][part].push(line);
            match roll(18) {
                0 | 1 => deleted.push(wrong(names[page].0, &format!("w{} says so", f.says))),
                2 => put(page, part, format!("- r{} now says more", f.n)),
                3 => put(page, part, said),
                4 => put(
                    page,
                    part,
                    format!("{said} · told ^{}", &id(f.n)[..roll(10)]),
                ),
                5 => put(page, part, format!("{said} and r{} ^{}", f.n, id(f.n))),
                6 => put(page, part, format!("  {whole}")),
                7 => put(page, part, whole.replacen('-', "*", 1)),
                8 => put(page, 2, whole),
                9 => put(page, part, format!("- r{} ^ref{}", f.n, f.n)),
                10 => put(1 - page, part, whole),
                11 => put(page, 1 - part, whole),
                // Moved to the other page in other words, and a copy that keeps the id and says more.
                12 => put(1 - page, part, format!("{said} and r{} ^{}", f.n, id(f.n))),
                13 => {
                    put(roll(2), part, format!("{said} and r{} ^{}", f.n, id(f.n)));
                    put(page, part, if roll(2) == 0 { said } else { whole });
                }
                14 => {
                    put(page, part, said);
                    put(page, part, whole);
                }
                _ => put(page, part, whole),
            }
            if roll(6) == 0 {
                put(roll(2), 0, format!("- x{} is new", f.n));
            }
        }
        let some = &mut after_all[0][0];
        if roll(4) == 0 && some.len() > 1 {
            let (a, b) = (roll(some.len()), roll(some.len()));
            some.swap(a, b);
        }
        let known: Vec<_> = texts(&before).iter().map(|t| facts(t)).collect();
        let now = texts(&after_all);
        let read = if roll(5) == 0 { 1 } else { 2 };
        let mut made = 0;
        let mut step = |known: &[Vec<(String, Placed)>], texts: &[String]| {
            let before: Vec<_> = (0..2)
                .map(|n| Before {
                    page: names[n].0,
                    path: names[n].1,
                    facts: &known[n],
                    now: if n < read { Now::Read } else { Now::Unsure },
                })
                .collect();
            let pages: Vec<_> = (0..read)
                .map(|n| Page {
                    id: names[n].0,
                    path: names[n].1,
                    text: &texts[n],
                })
                .collect();
            let done = hyperme_core::knowledge::copies::by_hand(
                &before,
                &pages,
                &Names::of(&pages),
                || {
                    made += 1;
                    format!("g{case:06}{made:03}")
                },
            );
            let on = |n: usize| {
                let edits = done.edits.iter().filter(|e| e.page == names[n].0);
                after(&texts[n], &edits.cloned().collect::<Vec<_>>())
            };
            let texts: Vec<_> = (0..read).map(on).collect();
            (done, texts)
        };
        let (done, one) = step(&known, &now);
        let show = || {
            format!(
                "case {case}\n{known:#?}\n{}\n=>\n{}\n{done:?}",
                now.join("\n"),
                one.join("\n")
            )
        };
        for (now, one) in now.iter().zip(&one) {
            for word in now.split_whitespace() {
                let ours = ["-", "·", "told"].contains(&word);
                let ours = ours || (word.starts_with('^') && !word.starts_with("^ref"));
                let count = |text: &str| text.split_whitespace().filter(|w| *w == word).count();
                assert!(ours || count(one) >= count(now), "{word} {}", show());
            }
            assert_eq!(
                one.matches('\r').count() == 0,
                line_end == "\n",
                "{}",
                show()
            );
        }
        let secret = |f: &&Was| f.private;
        for (fact_id, placed) in one.iter().flat_map(|t| facts(t)) {
            let words = Fact::read(&placed.line).unwrap().words;
            let same = |f: &Was| words == format!("w{} says so", f.says);
            // One of two that say the same may be the ordinary one, with its own id all along.
            let own = was.iter().any(|f| {
                !f.private && id(f.n) == fact_id && now.iter().any(|t| t.contains(&line(f)))
            });
            if was.iter().filter(secret).any(same) && !own {
                assert!(
                    placed.line.contains("#private"),
                    "{} {}",
                    placed.line,
                    show()
                );
            }
        }
        for f in was.iter().filter(|f| f.private && !twin(f)) {
            let own = |l: &&str| l.split_whitespace().any(|w| w == format!("r{}", f.n));
            let lines: Vec<_> = one
                .iter()
                .flat_map(|t| facts(t))
                .map(|(_, p)| p.line)
                .collect();
            if let Some(line) = lines.iter().map(String::as_str).find(own) {
                assert!(line.contains("#private"), "r{} {}", f.n, show());
            }
        }
        for f in &was {
            let ends = |l: &&str| l.trim_end().ends_with(&format!("^{}", id(f.n)));
            let count = |all: &[String]| all.iter().flat_map(|t| t.lines()).filter(ends).count();
            // Two only where the user put two: both stay, and are asked about when they differ.
            assert!(count(&one) <= count(&now[..read]).max(1), "{}", show());
        }
        let said = one.iter().zip(names).flat_map(|(t, (page, _))| {
            let lines = lines_of_facts(t).into_iter();
            lines.filter_map(move |(_, p)| Some(wrong(page, &Fact::read(&p.line)?.words)))
        });
        let said: Vec<_> = said.collect();
        assert!(!done.struck.iter().any(|s| said.contains(s)), "{}", show());
        // Of two facts with the same words, which one a line without its id is cannot be told.
        let all =
            |s: &Struck| said.iter().any(|other| other.words == s.words) || done.struck.contains(s);
        assert!(read < 2 || deleted.iter().all(all), "{}", show());
        struck += done.struck.len();
        // What is held stays known.
        let next: Vec<Vec<_>> = (0..2)
            .map(|n| {
                let held = known[n]
                    .iter()
                    .filter(|(id, _)| done.held.contains(id) || n >= read);
                let there = one.get(n).map(|t| facts(t)).unwrap_or_default();
                there.into_iter().chain(held.cloned()).collect()
            })
            .collect();
        let (again, two) = step(&next, &one);
        assert!(
            again.edits.is_empty() && two == one,
            "again {again:?} {}",
            show()
        );
    }
    // Never striking would pass all of this.
    assert!(struck > 50, "{struck}");
}

const PILOT: &str = "contexts/Acme pilot.md";
const IDS: [(&str, &str, &str); 3] = [
    ("alex", ALEX, "person"),
    ("acme", ACME, "organisation"),
    ("pilot", PILOT, "context"),
];
const RUNS: &str = "- runs the [[Acme pilot]] at [[Acme]] · told ^f8d1x0m4rt";

/// A folder of the three pages, each with these lines and a paragraph of the user's.
fn folder(lines: [&str; 3]) -> [String; 3] {
    let mut all = IDS.iter().zip(lines).map(|((id, _, kind), lines)| {
        format!("---\nid: {id}\ntype: {kind}\n---\n\n*mine*\n\n## Now\n{lines}")
    });
    std::array::from_fn(|_| all.next().unwrap())
}

fn pages(texts: &[String; 3]) -> [Page<'_>; 3] {
    std::array::from_fn(|n| Page {
        id: IDS[n].0,
        path: IDS[n].1,
        text: &texts[n],
    })
}

/// As the store does it: a page that cannot take a line from another page is passed over.
#[track_caller]
fn all_after(texts: &[String; 3], edits: &[PageEdit]) -> [String; 3] {
    std::array::from_fn(|n| {
        let own = edits.iter().filter(|e| e.page == IDS[n].0);
        own.fold(texts[n].clone(), |text, e| {
            let to = e.edit.to.as_ref().map(|p| p.section);
            let copy = |p: &&Placed| p.section == Section::Others && to.is_none();
            if let Some(line) = e.edit.from.as_ref().filter(copy)
                && hyperme_core::knowledge::page::has_notes(&text, line)
            {
                return text;
            }
            match apply(&text, &e.edit).unwrap() {
                Applied::Changed(new) => new,
                Applied::Hidden if to == Some(Section::Others) => text,
                other => panic!("{other:?}: {e:?}"),
            }
        })
    })
}

/// By hand on the three pages; those that did not change are not read.
fn three(was: &[String; 3], now: &[String; 3]) -> (ByHand, [String; 3]) {
    let lines = was.each_ref().map(|t| known(t));
    let before: [Before<'_>; 3] = std::array::from_fn(|n| Before {
        page: IDS[n].0,
        path: IDS[n].1,
        facts: &lines[n],
        now: if was[n] == now[n] {
            Now::Same
        } else {
            Now::Read
        },
    });
    let all = pages(now);
    let changed: Vec<_> = (0..3)
        .filter(|n| was[*n] != now[*n])
        .map(|n| all[n])
        .collect();
    let mut n = 0;
    let done = copies::by_hand(&before, &changed, &Names::of(&all), || {
        n += 1;
        format!("fnew{n:06}")
    });
    let texts = all_after(now, &done.edits);
    (done, texts)
}

/// The same fact on the three pages, at home on Alex's.
fn shared() -> [String; 3] {
    let copy = |id| format!("- mine · told ^{id}\n\n### From other pages\n{RUNS}\n");
    folder([
        &format!("{RUNS}\n"),
        &copy("fddddddddd"),
        &copy("feeeeeeeee"),
    ])
}

/// Every line with this id, on the three pages.
fn lines_with(texts: &[String; 3], id: &str) -> [Vec<String>; 3] {
    texts.each_ref().map(|t| {
        let lines = t.lines().filter(|l| l.contains(&format!("^{id}")));
        lines.map(str::to_owned).collect()
    })
}

/// AC-5, R-10: a fact about a person, a company and a project is on the three pages with one id,
/// at home on one; replacing it, striking it and undoing that reach all three.
#[test]
fn one_fact_three_pages() {
    let texts = folder(["- mine\n"; 3]);
    let runs = Fact {
        id: "f8d1x0m4rt".into(),
        ..new("runs the [[Acme pilot]] at [[Acme]]", FactKind::Role)
    };
    let told = |fact: &Fact, old: Option<&Fact>, texts: &[String; 3]| {
        let all = pages(texts);
        let (_, edits) = tell(fact, old, all[0], TODAY);
        let mut change = Change {
            edits,
            ..Change::default()
        };
        assert_eq!(spread(&mut change, &all, &Names::of(&all)), [""; 0]);
        change
    };
    let first = told(&runs, None, &texts);
    let one = all_after(&texts, &first.edits);
    let lines = lines_with(&one, "f8d1x0m4rt");
    assert!(
        lines.iter().all(|l| l.len() == 1 && *l == lines[0]),
        "{lines:?}"
    );
    assert_eq!(facts(&one[0]).len(), 1);
    assert!(facts(&one[1]).is_empty() && facts(&one[2]).is_empty());
    assert!(
        one[1].contains("- mine\n\n### From other pages\n- runs the"),
        "{}",
        one[1]
    );

    // The next one is at Acme only: the old one goes from both, and the pilot has none.
    let next = new("works at [[Acme]]", FactKind::Role);
    let old = Page {
        text: &one[0],
        ..pages(&one)[0]
    }
    .current()
    .remove(0);
    let second = told(&next, Some(&old), &one);
    let two = all_after(&one, &second.edits);
    assert_eq!(lines_with(&two, "f8d1x0m4rt").map(|l| l.len()), [1, 0, 0]);
    assert_eq!(lines_with(&two, "f0q7r4c9ze").map(|l| l.len()), [1, 1, 0]);
    assert_eq!(
        all_after(&two, &undo(&second, "c2", "").edits).map(|t| known(&t)),
        one.each_ref().map(|t| known(t))
    );

    let all = pages(&one);
    let mut gone = strike(&old, all[0], TODAY, "c3", "");
    assert_eq!(spread(&mut gone, &all, &Names::of(&all)), [""; 0]);
    let struck = all_after(&one, &gone.edits);
    assert_eq!(
        lines_with(&struck, "f8d1x0m4rt").map(|l| l.len()),
        [1, 0, 0]
    );
    assert_eq!(
        all_after(&struck, &undo(&gone, "c4", "").edits).map(|t| known(&t)),
        one.each_ref().map(|t| known(t))
    );
}

/// R-10: a link leads to a page by its file's name or another name of it; one that leads to two
/// pages, to none, to a meeting or to the fact's own page adds no line.
#[test]
fn only_a_sure_link_adds_a_line() {
    let page = |id: &str, kind: &str, more: &str| {
        format!("---\nid: {id}\ntype: {kind}\n{more}---\n## Now\n")
    };
    let line = |link: &str| format!("- knows {link} ^f8d1x0m4rt\n");
    let texts = |link: &str| {
        [
            (
                "alex",
                ALEX,
                page("alex", "person", "aliases: [Lexi]\n") + &line(link),
            ),
            (
                "acme",
                ACME,
                page("acme", "organisation", "aliases: [Acme Inc, Same]\n"),
            ),
            (
                "other",
                "contexts/Other.md",
                page(
                    "other",
                    "context",
                    "aliases: [Same, Acme, 2026-12-22 Acme weekly]\n",
                ),
            ),
            (
                "met",
                "meetings/2026-12-22 Acme weekly.md",
                page("met", "meeting", ""),
            ),
        ]
    };
    for (link, want) in [
        ("[[Acme]]", vec!["acme"]),
        ("[[acme]]", vec!["acme"]),
        ("[[Acme|them]]", vec!["acme"]),
        ("[[Acme#Now]]", vec!["acme"]),
        ("[[organisations/Acme]]", vec!["acme"]),
        ("[[Acme Inc]] and [[Acme]]", vec!["acme"]),
        ("[[Acme]] and [[Other]]", vec!["acme", "other"]),
        ("[[Same]]", vec![]),
        ("[[Acm]]", vec![]),
        ("[[]] [[ ]] [[Acme", vec![]),
        ("Acme", vec![]),
        ("[[Lexi]]", vec![]),
        ("[[2026-12-22 Acme weekly]]", vec![]),
    ] {
        let texts = texts(link);
        let all: Vec<_> = texts
            .iter()
            .map(|(id, path, text)| Page { id, path, text })
            .collect();
        let change = copies::first(&all, "");
        let on: Vec<_> = change.edits.iter().map(|e| e.page.as_str()).collect();
        assert_eq!(on, want, "{link}");
    }
}

/// AC-5, R-17: a folder of slice 1 gets its lines on the other pages in one change, a past fact
/// gets none, a second look adds nothing, and the undo gives every page back.
#[test]
fn old_folder_gains_copies() {
    let past = "\n## History\n- worked with [[Acme]] ^fccccccccc\n";
    let texts = folder([
        &format!("{RUNS}\n{past}"),
        "- buys from [[Alex Example]] ^fbbbbbbbbb\n",
        "- mine\n",
    ]);
    let change = copies::first(&pages(&texts), TODAY);
    assert_eq!((&*change.id, &*change.at), (copies::FIRST, TODAY));
    let one = all_after(&texts, &change.edits);
    assert_eq!(lines_with(&one, "f8d1x0m4rt").map(|l| l.len()), [1, 1, 1]);
    assert_eq!(lines_with(&one, "fbbbbbbbbb").map(|l| l.len()), [1, 1, 0]);
    assert_eq!(lines_with(&one, "fccccccccc").map(|l| l.len()), [1, 0, 0]);
    for (was, now) in texts.iter().zip(&one) {
        assert_eq!(facts(was), facts(now));
        assert!(was.lines().all(|l| now.lines().any(|n| n == l)));
    }
    assert!(copies::first(&pages(&one), TODAY).edits.is_empty());
    let back = all_after(&one, &undo(&change, "c2", "").edits);
    assert_eq!(back.map(|t| known(&t)), texts.map(|t| known(&t)));
}

/// R-14: a page is named as left behind only when a fact the change has at home says something else there,
/// whatever other facts are on it.
#[test]
fn only_what_says_something_else_is_behind() {
    let sails = "- sails with [[Acme]] · told ^fccccccccc";
    let helps = "- helps out · told ^feeeeeeeee";
    let runs = "- runs far · told ^f8d1x0m4rt";
    let put = |n: usize, section: Section, line: &str| PageEdit {
        page: IDS[n].0.into(),
        path: IDS[n].1.into(),
        edit: LineEdit {
            fact: line.rsplit('^').next().unwrap().into(),
            from: None,
            to: Some(Placed {
                section,
                line: line.into(),
            }),
        },
    };
    let change = Change {
        id: "c1".into(),
        edits: vec![
            put(0, Section::Now, runs),
            put(2, Section::Now, helps),
            put(1, Section::Others, sails),
        ],
        ..Change::default()
    };
    let mut texts = folder([&format!("{sails}\n"), "- mine\n", "- mine\n"]);
    assert!(copies::behind(&change, &pages(&texts)).is_empty());
    // Said in other words among the lines from other pages.
    let other = runs.replace("far", "fast");
    texts[1] += &format!("\n### From other pages\n{other}\n");
    assert_eq!(copies::behind(&change, &pages(&texts)), [ACME]);
}

/// AC-6, R-16: a line whose words were edited and whose id was cut short is the fact on that page whose id
/// begins so, and no other that went at the same time.
#[test]
fn an_id_cut_short_with_other_words() {
    let works = "- works at [[Acme]] · told ^f8d1x0m4rt";
    let helps = "- helps [[Acme]] · told ^f9zzzzzzzz";
    let was = folder([
        &format!("{works}\n"),
        &format!("- mine · told ^fddddddddd\n\n### From other pages\n{works}\n{helps}\n"),
        &format!("{helps}\n"),
    ]);
    let one = |line: &str| vec![line.to_owned()];
    // The page has the only other line of that fact.
    let mut now = was.clone();
    now[1] = now[1].replace(works, "- leads [[Acme]] · told ^f8d1");
    let (done, all) = three(&was, &now);
    let leads = works.replace("works at", "leads");
    assert_eq!(
        lines_with(&all, "f8d1x0m4rt"),
        [one(&leads), one(&leads), vec![]],
        "{done:?}"
    );
    // The first line is deleted, and the second is edited.
    let mut now = was.clone();
    now[1] = now[1].replace(&format!("{works}\n"), "");
    now[1] = now[1].replace(helps, "- supports [[Acme]] · told ^f9zz");
    let (done, all) = three(&was, &now);
    let left = works.replace("[[Acme]]", "Acme");
    let supports = helps.replace("helps", "supports");
    assert_eq!(
        lines_with(&all, "f8d1x0m4rt"),
        [one(&left), vec![], vec![]],
        "{done:?}"
    );
    assert_eq!(
        lines_with(&all, "f9zzzzzzzz"),
        [vec![], one(&supports), one(&supports)],
        "{done:?}"
    );
}

/// AC-6, R-16: what the user does to a line on another page than its home.
#[test]
fn a_line_from_another_page_by_hand() {
    let was = shared();
    let id = "f8d1x0m4rt";
    let edit = |n: usize, from: &str, to: &str| {
        let mut now = was.clone();
        assert!(now[n].contains(from));
        now[n] = now[n].replace(from, to);
        now
    };
    let gone = format!("{RUNS}\n");

    // Edited on any page: used on every one, as told.
    let words = RUNS.replace("runs", "leads");
    for n in 0..3 {
        let (done, all) = three(&was, &edit(n, "- runs", "- leads"));
        assert_eq!(
            lines_with(&all, id),
            [(); 3].map(|()| vec![words.clone()]),
            "{n}"
        );
        assert!(done.struck.is_empty() && done.differ.is_empty(), "{done:?}");
    }

    // Deleted on another page: only that link goes, and it is not put back.
    let (done, all) = three(&was, &edit(1, &gone, ""));
    let left = RUNS.replace("[[Acme]]", "Acme");
    assert_eq!(
        lines_with(&all, id),
        [vec![left.clone()], vec![], vec![left]]
    );
    assert!(done.struck.is_empty() && done.differ.is_empty(), "{done:?}");
    assert!(copies::first(&pages(&all), "").edits.is_empty());

    // The link taken off at home instead: that page's line goes, and the other says the new words.
    let (done, unlinked) = three(&was, &edit(0, "[[Acme]]", "Acme"));
    assert_eq!(unlinked, all);
    assert!(done.struck.is_empty() && done.differ.is_empty(), "{done:?}");

    // Deleted at home: from everywhere, and not learned again.
    let (done, all) = three(&was, &edit(0, &gone, ""));
    assert_eq!(
        lines_with(&all, id),
        [vec![], vec![], vec![]] as [Vec<String>; 3]
    );
    assert_eq!(
        done.struck,
        [wrong("alex", "runs the [[Acme pilot]] at [[Acme]]")]
    );

    // Edited two ways: both stay, and Learned asks.
    let mut two = edit(0, "- runs", "- leads");
    two[1] = two[1].replace("- runs", "- left");
    let (done, all) = three(&was, &two);
    assert_eq!((done.differ, all), (vec![id.to_owned()], two));

    // Marked private on any page: private on all.
    for n in 0..3 {
        let (_, all) = three(&was, &edit(n, "· told", "· told #private"));
        assert!(
            lines_with(&all, id)
                .iter()
                .all(|l| l.len() == 1 && l[0].contains("#private")),
            "{all:?}"
        );
    }

    // Moved to Now of another page: that one is its home, and its own link is no line there.
    let mut moved = edit(0, &gone, "");
    moved[1] = moved[1]
        .replace(&gone, "")
        .replace("## Now\n", &format!("## Now\n{gone}"));
    let (done, all) = three(&was, &moved);
    assert_eq!(facts(&all[1])[0].0, id);
    assert!(
        facts(&all[0]).is_empty() && done.struck.is_empty(),
        "{done:?}"
    );
    assert_eq!(lines_with(&all, id)[2].len(), 1);

    // A line typed at home with a link gets its line on the other page.
    let typed = edit(2, "## Now\n", "## Now\n- buys from [[Acme]]\n");
    let (_, all) = three(&was, &typed);
    assert_eq!(lines_with(&all, "fnew000001").map(|l| l.len()), [0, 1, 1]);

    // What is typed among the lines from other pages is left as it is.
    let typed = edit(2, &gone, &format!("{gone}- a note of mine\n"));
    let (done, all) = three(&was, &typed);
    assert!(all == typed && done.edits.is_empty(), "{done:?}");

    // While its home cannot be read, a line gone or edited elsewhere changes nothing.
    let lines = was.each_ref().map(|t| known(t));
    let now = edit(1, "- runs", "- leads");
    let before = [(0, Now::Unsure), (1, Now::Read), (2, Now::Same)].map(|(n, now)| Before {
        page: IDS[n].0,
        path: IDS[n].1,
        facts: &lines[n],
        now,
    });
    let done = copies::by_hand(
        &before,
        &pages(&now)[1..2],
        &Names::of(&pages(&now)),
        || unreachable!(),
    );
    assert!(done.edits.is_empty() && done.struck.is_empty(), "{done:?}");
    assert_eq!(done.differ, [id]);

    // Written anew without its id: that may be the same fact or another, so the line stays, no
    // other is put beside it, and Learned asks.
    let anew = edit(1, RUNS, "- left in March");
    let (done, all) = three(&was, &anew);
    assert_eq!((done.differ, all), (vec![id.to_owned()], anew));

    // Cut from home and pasted among the lines of another page: moved there, not deleted.
    let plain = "- sails ^f8d1x0m4rt\n";
    let was_plain = folder([plain, "- mine ^fddddddddd\n", "- his ^feeeeeeeee\n"]);
    let mut pasted = was_plain.clone();
    pasted[0] = pasted[0].replace(plain, "");
    pasted[1] += &format!("\n### From other pages\n{plain}");
    let (done, all) = three(&was_plain, &pasted);
    assert!(done.struck.is_empty(), "{done:?}");
    assert_eq!(facts(&all[1]).len(), 2);

    // Its id rubbed out: still the same line.
    let (done, all) = three(&was, &edit(1, &format!(" ^{id}"), ""));
    assert_eq!(all, was, "{done:?}");
}

/// AC-6, R-16, R-26: whatever the user does to a fact's lines on three pages, in thousands of ways:
/// no word they wrote goes, no line of theirs either, the private mark is on every line of a private
/// fact, lines that say different things are asked about, the others say what the home says, and a
/// second look finds nothing to do.
#[test]
fn any_edit_of_three_pages() {
    let mut seed = 20_261_225_u64;
    let mut roll = |n: usize| {
        seed = seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        usize::try_from(seed >> 33).unwrap() % n
    };
    let names = ["Alex Example", "Acme", "Acme pilot"];
    let cases = std::env::var("KB_EDITS").map_or(2_000, |n| n.parse().unwrap());
    let (mut asked, mut spread_out) = (0, 0);
    for case in 0..cases {
        let mut parts = [const { [const { Vec::<String>::new() }; 3] }; 3];
        let mut private = Vec::new();
        for f in 0..1 + roll(3) {
            let home = roll(3);
            let linked: Vec<_> = (0..3).filter(|n| *n != home && roll(3) > 0).collect();
            let links: Vec<_> = linked
                .iter()
                .map(|n| format!("[[{}]]", names[*n]))
                .collect();
            let mark = if roll(3) == 0 { " #private" } else { "" };
            private.push(!mark.is_empty());
            let line = format!(
                "- w{f} with {} · told{mark} ^f{f}aaaaaaaa",
                links.join(" and ")
            );
            parts[home][0].push(line.clone());
            for n in linked {
                parts[n][1].push(line.clone());
            }
        }
        let text = |parts: &[[Vec<String>; 3]; 3]| -> [String; 3] {
            let end = if case % 5 == 0 { "\r\n" } else { "\n" };
            std::array::from_fn(|n| {
                let [now, others, past] = &parts[n];
                let mut text = format!(
                    "---\nid: {}\ntype: {}\n---\n*mine*\n\n## Now\n- typed{n} ^t{n}aaaaaaaa\n",
                    IDS[n].0, IDS[n].2
                );
                text.extend(now.iter().map(|l| format!("{l}\n")));
                if !others.is_empty() {
                    text += "\n### From other pages\n";
                    text.extend(others.iter().map(|l| format!("{l}\n")));
                }
                if !past.is_empty() {
                    text += "\n## History\n";
                    text.extend(past.iter().map(|l| format!("{l}\n")));
                }
                text.replace('\n', end)
            })
        };
        let was = text(&parts);
        let mut edited = parts.clone();
        for n in 0..3 {
            for part in 0..2 {
                for (at, line) in parts[n][part].iter().enumerate().rev() {
                    let line = line.clone();
                    let here = &mut edited[n][part];
                    match roll(20) {
                        0 | 1 => drop(here.remove(at)),
                        2 | 3 => {
                            here[at] = line.replacen(" with", &format!(" r{case}n{n}a{at} with"), 1)
                        }
                        4 => {
                            here[at] = line
                                .replace("· told", "· told #private")
                                .replace("#private #private", "#private")
                        }
                        5 => here[at] = line.split(" ^").next().unwrap().to_owned(),
                        6 => {
                            here.remove(at);
                            edited[(n + 1) % 3][0].push(line);
                        }
                        7 => {
                            here.remove(at);
                            edited[n][2].push(line);
                        }
                        8 => edited[(n + 2) % 3][1].push(line),
                        9 => here.insert(at, format!("- x{n}{at} is new")),
                        10 => here[at] = line.replacen('-', "*", 1),
                        11 => here[at] = format!("  {line}"),
                        _ => {}
                    }
                }
            }
        }
        let mut now = text(&edited);
        // Something above the lines hides them all.
        if roll(4) == 0 {
            let (n, (from, to)) = (
                roll(3),
                [
                    ("*mine*", "```"),
                    ("## Now", "## Current"),
                    ("### From other pages", "## From other pages"),
                    ("### From other pages", "## Mine"),
                ][roll(4)],
            );
            now[n] = now[n].replacen(from, to, 1);
        }
        let (done, one) = three(&was, &now);
        let show = || {
            format!(
                "case {case}\n{}\n=> by hand\n{}\n=> done\n{}\n{done:#?}",
                was.join("\n"),
                now.join("\n"),
                one.join("\n")
            )
        };
        let word = |w: &&str| {
            w.starts_with(['x', 'r']) && w.contains(char::is_numeric) || w.starts_with("typed")
        };
        for w in now.iter().flat_map(|t| t.split_whitespace()).filter(word) {
            assert!(
                one.iter().any(|t| t.split_whitespace().any(|o| o == w)),
                "{w} {}",
                show()
            );
        }
        for (f, private) in private.iter().enumerate() {
            let id = format!("f{f}aaaaaaaa");
            let on: Vec<_> = one
                .iter()
                .enumerate()
                .flat_map(|(n, t)| {
                    known(t)
                        .into_iter()
                        .filter(|(fact, _)| *fact == id)
                        .map(move |(_, p)| (n, p))
                        .collect::<Vec<_>>()
                })
                .collect();
            // A link stays while the line it brought is in that page's file.
            for (n, name) in names.iter().enumerate() {
                let had = parts[n][1].iter().any(|l| l.ends_with(&id));
                let mark = format!("^{id}");
                if had && now[n].contains(&mark) {
                    let lines = one.iter().flat_map(|t| t.lines());
                    // Another line typed in its place has its id and other words.
                    let own = format!("w{f} ");
                    let mut lines = lines.filter(|l| l.contains(&mark) && l.contains(&own));
                    let link = format!("[[{name}]]");
                    assert!(lines.all(|l| l.contains(&link)), "{id} {link} {}", show());
                }
            }
            if *private {
                assert!(
                    on.iter().all(|(_, p)| p.line.contains("#private")),
                    "{id} {}",
                    show()
                );
            }
            let current: Vec<_> = on
                .iter()
                .filter(|(_, p)| p.section == Section::Now)
                .collect();
            if done.differ.contains(&id) || done.held.contains(&id) {
                asked += 1;
            } else if let [(_, home)] = current.as_slice() {
                // The store passes over a line with something under it, and says so.
                let noted = |(n, p): &(usize, Placed)| {
                    hyperme_core::knowledge::page::has_notes(&one[*n], p)
                };
                let same = |l: &&(usize, Placed)| {
                    l.1.section != Section::Others || l.1.line == home.line || noted(l)
                };
                assert!(on.iter().all(|l| same(&l)), "{id} {}", show());
                spread_out += usize::from(on.len() > 1);
            }
        }
        for (text, page) in one.iter().zip(&now) {
            assert_eq!(text.contains('\r'), page.contains('\r'), "{}", show());
            assert!(
                lines_from_others(text).iter().all(|(id, _)| id.is_some())
                    || lines_from_others(page).iter().any(|(id, _)| id.is_none()),
                "{}",
                show()
            );
        }
        // A line with something under it that should go is asked for again, and passed over again.
        assert_eq!(three(&one, &one).1, one, "{}", show());
        // Read as changed too, with what is known now.
        let lines = one.each_ref().map(|t| known(t));
        let before: [Before<'_>; 3] = std::array::from_fn(|n| Before {
            page: IDS[n].0,
            path: IDS[n].1,
            facts: &lines[n],
            now: Now::Read,
        });
        let all = pages(&one);
        let again = copies::by_hand(&before, &all, &Names::of(&all), || "fagain0000".into());
        assert!(
            all_after(&one, &again.edits) == one && again.struck.is_empty(),
            "again {again:?} {}",
            show()
        );
    }
    assert!(asked > 20 && spread_out * 2 > cases, "{asked} {spread_out}");
}

/// AC-6, R-16: a link goes only when its line is deleted. Hidden by an edit on that page, it is still
/// in the file: nothing on the other pages changes, and nothing does when it is back.
#[test]
fn a_hidden_line_is_not_deleted() {
    let was = shared();
    let heading = "### From other pages";
    for (from, to) in [
        ("*mine*\n", "*mine*\n```\n"),
        ("## Now", "## Current"),
        (heading, "## From other pages"),
        (heading, "## Mine\n### From other pages"),
        (RUNS, &RUNS.replacen("- ", "* ", 1)),
        (RUNS, &format!("  {RUNS}")),
    ] {
        let mut now = was.clone();
        now[1] = now[1].replacen(from, to, 1);
        let (done, all) = three(&was, &now);
        assert_eq!([&all[0], &all[2]], [&was[0], &was[2]], "{to}");
        assert!(
            done.held.contains(&"f8d1x0m4rt".to_owned()),
            "{to} {done:?}"
        );
        assert_eq!(all, now, "{to} {done:?}");
        // The fact changes at home while it is hidden: no second line is put on that page.
        let pages = pages(&now);
        let old = pages[0].current().remove(0);
        let next = Fact {
            words: "leads [[Acme]]".into(),
            ..old.clone()
        };
        let mut change = Change {
            edits: vec![PageEdit {
                page: "alex".into(),
                path: ALEX.into(),
                edit: hyperme_core::knowledge::page::LineEdit {
                    fact: old.id.clone(),
                    from: Some(facts(&now[0])[0].1.clone()),
                    to: Some(Placed {
                        section: Section::Now,
                        line: next.line(),
                    }),
                },
            }],
            ..Change::default()
        };
        let differ = spread(&mut change, &pages, &Names::of(&pages));
        assert!(
            change.edits.iter().all(|e| e.page != "acme"),
            "{to} {change:?}"
        );
        assert_eq!(differ, [old.id], "{to}");
        assert!(copies::first(&pages, "").edits.is_empty(), "{to}");
    }
}

/// R-10: a page that cannot be read, or a meeting's, keeps its name, so that no link to it goes to
/// somebody else; and a link that names a folder leads there only.
#[test]
fn a_link_never_falls_to_another_page() {
    let page = |id: &str, kind: &str, more: &str| {
        format!("---\nid: {id}\ntype: {kind}\n{more}---\n## Now\n")
    };
    let sam = page("samuel", "person", "aliases: [Sam, Weekly, Lexi]\n");
    let rio = page("rio", "context", "");
    let met = page("met", "meeting", "");
    for (link, want) in [
        ("[[Sam]]", 0),
        ("[[Weekly]]", 0),
        ("[[Lexi]]", 0),
        ("[[people/Rio]]", 0),
        ("[[people/Sam]]", 0),
        ("[[contexts/Rio]]", 1),
        ("[[Rio]]", 1),
        ("[[Samuel Ortiz]]", 1),
    ] {
        let alex = page("alex", "person", "") + &format!("- met {link} ^f8d1x0m4rt\n");
        let all = [
            ("alex", ALEX, alex.as_str()),
            ("samuel", "people/Samuel Ortiz.md", &sam),
            ("sam", "people/Sam.md", "---\nid: [\n---\n"),
            ("met", "meetings/Weekly.md", &met),
            ("rio", "contexts/Rio.md", &rio),
        ]
        .map(|(id, path, text)| Page { id, path, text });
        assert_eq!(copies::first(&all, "").edits.len(), want, "{link}");
    }
}

/// R-16: a home that is not among what is given is said, not passed over.
#[test]
fn an_edit_without_its_home_is_asked() {
    let was = shared();
    let known = known(&was[1]);
    let now = was[1].replace("- runs", "- leads");
    let before = Before {
        page: "acme",
        path: ACME,
        facts: &known,
        now: Now::Read,
    };
    let on = Page {
        id: "acme",
        path: ACME,
        text: &now,
    };
    let done = copies::by_hand(&[before], &[on], &Names::default(), || unreachable!());
    assert_eq!(done.differ, ["f8d1x0m4rt"]);
    assert!(done.edits.is_empty());
}

/// R-16: a line of another page with the user's notes under it does not become a home by itself: moving it would
/// leave them under another fact.
#[test]
fn a_line_with_notes_is_not_moved() {
    let mut was = shared();
    was[1] += "  my note\n";
    let mut now = was.clone();
    now[0] = now[0].replace(&format!("{RUNS}\n"), "");
    now[1] = now[1].replace("- runs", "- leads");
    let (done, all) = three(&was, &now);
    assert_eq!((done.differ, all), (vec!["f8d1x0m4rt".to_owned()], now));
}

/// R-16: a fact that is `held` is given again as read, each time, until its line is back or gone.
/// Meanwhile an edit on another page asks, and nothing else waits for it.
#[test]
fn a_hidden_home_holds_nothing_up() {
    let was = shared();
    let lines = was.each_ref().map(|t| known(t));
    let mut now = was.clone();
    now[0] = now[0].replace("## Now", "```\n## Now");
    let round = |known: [&[(String, Placed)]; 3], now: &[String; 3]| {
        let all = pages(now);
        let before: [Before<'_>; 3] = std::array::from_fn(|n| Before {
            page: IDS[n].0,
            path: IDS[n].1,
            facts: known[n],
            now: Now::Read,
        });
        copies::by_hand(&before, &all, &Names::of(&all), || "fnew000001".into())
    };
    let first = [&lines[0][..], &lines[1], &lines[2]];
    assert_eq!(round(first, &now).held, ["f8d1x0m4rt"]);
    now[1] = now[1]
        .replace("- runs", "- leads")
        .replace("- mine ·", "- mine too ·");
    let done = round(first, &now);
    assert_eq!(
        (&done.held, &done.differ),
        (&vec!["f8d1x0m4rt".into()], &vec!["f8d1x0m4rt".into()])
    );
    assert!(
        done.edits.iter().all(|e| e.edit.fact == "fddddddddd"),
        "{done:?}"
    );
    // Known now with the words he gave it there: he is not asked again, and it is still held.
    let acme = known(&all_after(&now, &done.edits)[1]);
    let next = round([&lines[0], &acme, &lines[2]], &now);
    assert_eq!(
        (next.held.len(), next.differ.len(), next.edits.len()),
        (1, 0, 0)
    );
    // Deleted there: struck, and gone from the others that say what it said.
    now[0] = folder([""; 3])[0].clone();
    let last = round([&lines[0], &lines[1], &lines[2]], &{
        let mut all = was.clone();
        all[0] = now[0].clone();
        all
    });
    assert_eq!(
        (last.held.len(), last.struck.len(), last.edits.len()),
        (0, 1, 2)
    );
}

/// R-16: a line cut from its page and put where no fact is read is held, on every page.
#[test]
fn a_line_put_among_notes_is_held() {
    let was = shared();
    let mut now = was.clone();
    now[0] = now[0].replace(&format!("{RUNS}\n"), "");
    now[1] += &format!("\n## Notes\n{RUNS}\n");
    let (done, all) = three(&was, &now);
    assert_eq!((done.held, all), (vec!["f8d1x0m4rt".to_owned()], now));
    assert!(done.struck.is_empty());
}

/// R-10, R-16: while a page's header cannot be read, a link by another name is not sure, so what the user does to
/// that link asks. A note of theirs with no header hides no name.
#[test]
fn an_unsure_link_asks() {
    let page = |id: &str, kind: &str, more: &str, body: &str| {
        format!("---\nid: {id}\ntype: {kind}\n{more}---\n## Now\n{body}")
    };
    let line = "- works at [[Acme Inc]] · told ^f8d1x0m4rt";
    let alex = page("alex", "person", "", &format!("{line}\n"));
    let acme = |copy: &str| page("acme", "organisation", "aliases: [Acme Inc]\n", copy);
    let with = acme(&format!("### From other pages\n{line}\n"));
    let without = acme("### From other pages\n");
    let unlinked = alex.replace("[[Acme Inc]]", "Acme Inc");
    for (other, sure) in [
        ("my ideas\n", true),
        ("---\nid: [\n---\n", false),
        ("---\nid", false),
    ] {
        for (now, was_deleted) in [([&alex, &without], true), ([&unlinked, &with], false)] {
            let was = [known(&alex), known(&with)];
            let at = |n: usize| Page {
                id: IDS[n].0,
                path: IDS[n].1,
                text: now[n],
            };
            let all = [
                at(0),
                at(1),
                Page {
                    id: "",
                    path: "people/ideas.md",
                    text: other,
                },
            ];
            let before = [0, 1].map(|n| Before {
                page: IDS[n].0,
                path: IDS[n].1,
                facts: &was[n],
                now: Now::Read,
            });
            let done = copies::by_hand(&before, &all[..2], &Names::of(&all), || unreachable!());
            assert_eq!(
                done.differ.is_empty(),
                sure,
                "{other} {was_deleted} {done:?}"
            );
            assert_eq!(
                done.edits.len(),
                usize::from(sure),
                "{other} {was_deleted} {done:?}"
            );
        }
    }
}

/// R-10, R-16: only a link that is gone and may have been to that page asks. One still in the words, or one
/// to a page that never was, does not, also while a page's header cannot be read.
#[test]
fn a_link_that_stays_or_leads_nowhere_does_not_ask() {
    let names = "aliases: [Acme Inc]\n";
    let texts = |home: &str, copy: &str| {
        [
            format!("---\nid: alex\ntype: person\n---\n## Now\n{home}\n"),
            format!(
                "---\nid: acme\ntype: organisation\n{names}---\n## Now\n### From other pages\n{copy}\n"
            ),
        ]
    };
    for (was, now) in [
        ("works at [[Acme Inc]]", "leads [[Acme Inc]]"),
        ("works with [[Nobody]]", "works with Nobody"),
    ] {
        let [was, now] = [was, now].map(|words| format!("- {words} · told ^f8d1x0m4rt"));
        for other in ["my ideas\n", "---\nid: [\n---\n"] {
            let known = texts(&was, &was).map(|text| known(&text));
            let edited = texts(&now, &was);
            let at = |n: usize| Page {
                id: IDS[n].0,
                path: IDS[n].1,
                text: &edited[n],
            };
            let ideas = Page {
                id: "",
                path: "people/ideas.md",
                text: other,
            };
            let all = [at(0), at(1), ideas];
            let before = [0, 1].map(|n| Before {
                page: IDS[n].0,
                path: IDS[n].1,
                facts: &known[n],
                now: Now::Read,
            });
            let done = copies::by_hand(&before, &all[..2], &Names::of(&all), || unreachable!());
            assert!(done.differ.is_empty(), "{now} {other} {done:?}");
            let to: Vec<_> = done.edits.iter().map(|e| (&*e.page, &e.edit.to)).collect();
            let [("acme", Some(line))] = to[..] else {
                panic!("{now} {other} {done:?}");
            };
            assert_eq!((line.section, &line.line), (Section::Others, &now));
        }
    }
}

/// R-16: a line from another page whose fact is nowhere at home asks, whenever that page is read.
#[test]
fn a_line_with_no_home_asks() {
    let mut now = shared();
    now[0] = now[0].replace(&format!("{RUNS}\n"), "");
    now[2] = folder([""; 3])[2].clone();
    let mut was = now.clone();
    for before in [RUNS, ""] {
        was[1] = now[1].replace(RUNS, before) + "my text\n";
        let (done, all) = three(&was, &now);
        assert_eq!(
            (done.differ, all),
            (vec!["f8d1x0m4rt".to_owned()], now.clone())
        );
    }
}

/// R-10: a name of no letters or digits is only its own, and a reference to a line is not the line.
#[test]
fn a_name_of_signs_and_a_reference() {
    let page = |id: &str, body: &str| format!("---\nid: {id}\ntype: context\n---\n## Now\n{body}");
    let (one, two) = (page("one", "- likes [[🎉]] ^f8d1x0m4rt\n"), page("two", ""));
    for (path, lines) in [("contexts/🙂.md", 0), ("contexts/🎉.md", 1)] {
        let all = [
            Page {
                id: "one",
                path: "contexts/One.md",
                text: &one,
            },
            Page {
                id: "two",
                path,
                text: &two,
            },
        ];
        assert_eq!(copies::first(&all, "").edits.len(), lines, "{path}");
    }
    let mut was = shared();
    was[1] += "\n## Notes\nas in [[Alex Example#^f8d1x0m4rt]]\n";
    let mut now = was.clone();
    now[1] = now[1].replacen(&format!("{RUNS}\n"), "", 1);
    let (done, all) = three(&was, &now);
    assert!(
        done.held.is_empty() && !all[0].contains("[[Acme]]"),
        "{done:?}"
    );
}

/// The edits without those for a page that is away: only a new line may be asked for there, and the
/// store passes over it.
fn reaching(edits: &[PageEdit], away: Option<usize>) -> Vec<PageEdit> {
    let (there, here): (Vec<_>, Vec<_>) = edits
        .iter()
        .cloned()
        .partition(|e| away.is_some_and(|n| e.page == IDS[n].0));
    assert!(there.iter().all(|e| e.edit.from.is_none()), "{there:?}");
    here
}

/// AC-6, R-16: several rounds of edits, with lines hidden and shown again between them. No word of
/// theirs goes, no note comes under another fact, no edit is refused, and a fact with no line
/// deleted keeps all its lines and links.
#[test]
fn any_rounds_of_three_pages() {
    let mut seed = 20_261_224_u64;
    let mut roll = |n: usize| {
        seed = seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        usize::try_from(seed >> 33).unwrap() % n
    };
    let cases = std::env::var("KB_EDITS").map_or(2_000, |n| n.parse().unwrap());
    let ids = ["f0aaaaaaaa", "f1aaaaaaaa", "f2aaaaaaaa"];
    let id_in = |l: &str| ids.iter().position(|id| l.contains(&format!("^{id}")));
    // Each note, with the fact it is under.
    let notes = |t: &str| -> Vec<(String, Option<usize>)> {
        let mut over = None;
        let mut all = Vec::new();
        for l in t.lines().filter(|l| !l.trim().is_empty()) {
            if l.contains("note") {
                all.push((l.trim().to_owned(), over));
            } else {
                over = id_in(l);
            }
        }
        all
    };
    let (mut kept_whole, mut was_held) = (0, 0);
    for case in 0..cases {
        let line = |f: usize| {
            let names = ["Alex Example", "Acme", "Acme pilot"];
            let (a, b) = (names[(f + 1) % 3], names[(f + 2) % 3]);
            format!("- w{f} with [[{a}]] and [[{b}]] · told ^{}", ids[f])
        };
        let start: [String; 3] = std::array::from_fn(|n| {
            let (a, b) = (line((n + 1) % 3), line((n + 2) % 3));
            let typed = format!("- typed{n} ^t{n}aaaaaaaa");
            let head = format!("---\nid: {}\ntype: {}\n---\n*mine*\n", IDS[n].0, IDS[n].2);
            format!(
                "{head}\n## Now\n{typed}\n{}\n\n### From other pages\n{a}\n{b}\n",
                line(n)
            )
        });
        let mut texts = start.clone();
        let mut lines: [Vec<(String, Placed)>; 3] = texts.each_ref().map(|t| known(t));
        let mut held: Vec<String> = Vec::new();
        let (mut deleted, mut doubled, mut secret) = ([false; 3], [false; 3], [false; 3]);
        let mut words = Vec::new();
        let mut was_away = None;
        let mut story = String::new();
        for round in 0..5 {
            let mut now = texts.clone();
            // One page may be missing for a round; it is read again when it is back.
            let away = Some(roll(9)).filter(|n| *n < 3);
            for _ in 0..=roll(3) {
                let n = roll(3);
                if away == Some(n) {
                    continue;
                }
                let mut all: Vec<String> = now[n].lines().map(str::to_owned).collect();
                let facts: Vec<_> = (0..all.len())
                    .filter(|i| id_in(&all[*i]).is_some())
                    .collect();
                if let (Some(at), what @ 0..9) = (facts.get(roll(3)), roll(12)) {
                    let (at, f) = (*at, id_in(&all[*at]).unwrap());
                    let word = format!("r{case}n{round}{n}{}", words.len());
                    match what {
                        0 => {
                            deleted[f] = true;
                            all.remove(at);
                        }
                        1 => {
                            all[at] = all[at].replacen(" with", &format!(" {word} with"), 1);
                            words.push((Some(f), word));
                        }
                        2 if all[at].starts_with("- ") => all[at] = format!("  {}", all[at]),
                        2 => all[at] = all[at].trim_start().to_owned(),
                        3 => {
                            let (a, b) = if all[at].starts_with('*') {
                                ("*", "-")
                            } else {
                                ("-", "*")
                            };
                            all[at] = all[at].replacen(a, b, 1);
                        }
                        4 => {
                            if !all[at].contains("#private") {
                                all[at] = all[at].replacen(" ^", " #private ^", 1);
                            }
                        }
                        6 | 7 => {
                            // The words of today, kept as the past or moved there.
                            doubled[f] = true;
                            let line = all[at].trim_start().replacen('*', "-", 1);
                            if what == 6 {
                                deleted[f] = true;
                                all.remove(at);
                            }
                            if !all.iter().any(|l| l == "## History") {
                                all.push("## History".to_owned());
                            }
                            all.push(line);
                        }
                        5 => {
                            doubled[f] = true;
                            let line = all[at].trim_start().replacen('*', "-", 1);
                            let line = line.replacen(" with", &format!(" {word} with"), 1);
                            if let Some(now) = all.iter().position(|l| l == "## Now") {
                                all.insert(now + 1, line);
                                words.push((Some(f), word));
                            }
                        }
                        _ => {
                            all.insert(at + 1, format!("  note{word}"));
                            words.push((None, format!("note{word}")));
                        }
                    }
                } else {
                    let (a, b) = [
                        ("## Now", "## Current"),
                        ("*mine*", "```"),
                        ("### From other pages", "## Mine"),
                    ][roll(3)];
                    if let Some(l) = all.iter_mut().find(|l| *l == a || *l == b) {
                        *l = if l == a { b } else { a }.to_owned();
                    }
                }
                now[n] = all.join("\n") + "\n";
            }
            // As `held` says: those lines stay known, and every page with the id is given as read.
            let read: Vec<bool> = (0..3)
                .map(|n| {
                    let has = |id: &String| {
                        now[n].contains(id.as_str()) || lines[n].iter().any(|(fact, _)| fact == id)
                    };
                    now[n] != texts[n] || held.iter().any(has) || was_away == Some(n)
                })
                .collect();
            let before: [Before<'_>; 3] = std::array::from_fn(|n| Before {
                page: IDS[n].0,
                path: IDS[n].1,
                facts: &lines[n],
                now: match read[n] {
                    _ if away == Some(n) => Now::Unsure,
                    true => Now::Read,
                    false => Now::Same,
                },
            });
            let all = pages(&now);
            let given: Vec<_> = (0..3)
                .filter(|n| read[*n] && away != Some(*n))
                .map(|n| all[n])
                .collect();
            let mut n = 0;
            let done = copies::by_hand(&before, &given, &Names::of(&all), || {
                n += 1;
                format!("fnew{round}{n:05}")
            });
            let after = all_after(&now, &reaching(&done.edits, away));
            story += &format!(
                "\n===== {round} away {away:?}\n{}\n-----\n{}\n{done:?}",
                now.join("\n"),
                after.join("\n")
            );
            for (now, after) in now.iter().zip(&after) {
                let theirs = |t: &str| {
                    t.lines()
                        .filter(|l| {
                            ["*mine*", "```", "note", "typed"]
                                .iter()
                                .any(|w| l.contains(w))
                        })
                        .count()
                };
                assert_eq!(theirs(now), theirs(after), "{story}");
                for ((note, was), (_, is)) in notes(now).iter().zip(notes(after)) {
                    // Slice 1: under a line at home that is struck, it comes under the one above.
                    let home = was.is_some_and(|f| after.contains(&format!("^{}", ids[f])));
                    assert!(*was == is || !home, "{note} {story}");
                }
            }
            for (now, after) in now.iter().zip(&after) {
                let past = |t: &str| {
                    let all = known(t)
                        .into_iter()
                        .filter(|(_, p)| p.section == Section::History);
                    all.map(|(id, p)| (id, p.line.replace(" #private", "")))
                        .collect::<Vec<_>>()
                };
                let kept = past(after);
                for line in &past(now) {
                    assert!(kept.contains(line), "{line:?} {story}");
                }
            }
            // The words of a fact go when they delete it.
            let theirs = |(f, _): &&(Option<usize>, String)| f.is_none_or(|f| !deleted[f]);
            for (_, word) in words.iter().filter(theirs) {
                let there =
                    |t: &[String; 3]| t.iter().any(|t| t.split_whitespace().any(|w| w == word));
                assert!(!there(&now) || there(&after), "{word} {story}");
            }
            // A mark that can be read on one line is on every line that can be read.
            for (n, text) in now.iter().enumerate().filter(|(n, _)| away != Some(*n)) {
                for (id, placed) in known(text) {
                    if let Some(f) = ids.iter().position(|i| *i == id) {
                        secret[f] |= placed.line.contains("#private") && read[n];
                    }
                }
            }
            for (n, text) in after.iter().enumerate().filter(|_| away.is_none()) {
                for (id, placed) in known(text) {
                    let is_secret = ids.iter().position(|i| *i == id).is_some_and(|f| secret[f]);
                    // One to be taken away with a note under it stays, and the store says so.
                    let gone = |e: &PageEdit| {
                        e.page == IDS[n].0
                            && e.edit.from.as_ref() == Some(&placed)
                            && e.edit.to.is_none()
                    };
                    // Left behind like that, it is at home nowhere and no fact: it asks when read.
                    let homeless = !done.held.contains(&id)
                        && !after.iter().any(|t| {
                            known(t)
                                .iter()
                                .any(|(i, p)| *i == id && p.section != Section::Others)
                        });
                    let marked =
                        placed.line.contains("#private") || homeless || done.edits.iter().any(gone);
                    assert!(!is_secret || marked, "{id} {story}");
                }
            }
            // Deleted, it is no fact any more: a line they type later with its id is a new one, and a
            // copy that stayed for its note makes it ask.
            for (f, id) in ids.iter().enumerate().filter(|_| away.is_none()) {
                let stands = |(i, p): &(String, Placed)| {
                    i == id && (p.section != Section::Others || p.line.contains("#private"))
                };
                let stands = after.iter().any(|t| known(t).iter().any(stands));
                secret[f] &= stands || done.held.iter().any(|held| held == id);
            }
            for f in (0..3).filter(|f| !deleted[*f] && !doubled[*f]) {
                for t in &after {
                    let mut own = t.lines().filter(|l| id_in(l) == Some(f));
                    let whole = |l: &str| l.matches("[[").count() == 2;
                    assert!(own.clone().count() == 1 && own.all(whole), "{f} {story}");
                }
                kept_whole += 1;
            }
            lines = std::array::from_fn(|n| {
                if away == Some(n) {
                    return lines[n].clone();
                }
                let mut all = known(&after[n]);
                let keep = done.keep.iter().filter(|(page, _, _)| page == IDS[n].0);
                all.extend(keep.map(|(_, id, placed)| (id.clone(), placed.clone())));
                all
            });
            was_held += done.held.len();
            held = done.held;
            texts = after;
            was_away = away;
        }
    }
    assert!(
        kept_whole > cases && was_held > cases,
        "{kept_whole} {was_held}"
    );
}

/// R-16: a line cut and written anew on a page that still has the fact's line, and other words on a
/// third page: all are theirs, all stay, and it asks.
#[test]
fn a_second_line_in_other_words_stays() {
    let was = shared();
    let mut now = was.clone();
    now[0] = now[0].replace(&format!("{RUNS}\n"), "");
    now[1] = now[1].replacen(
        "## Now\n",
        &format!("## Now\n{}\n", RUNS.replace("runs", "leads")),
        1,
    );
    now[2] = now[2].replace("- runs", "- pays for");
    let (done, all) = three(&was, &now);
    assert_eq!((done.differ, all), (vec!["f8d1x0m4rt".to_owned()], now));
}

/// R-16: a new line under Now, a line kept under History and an edited copy, with the fact's own line hidden:
/// the past one is not the fact, so nothing is written over or taken away.
#[test]
fn the_past_does_not_stand_for_the_fact() {
    let mut was = shared();
    was[2] += &format!("\n## History\n{RUNS}\n");
    let mut now = was.clone();
    now[0] = now[0].replace("## Now", "## Current");
    let new = RUNS.replace("runs", "leads");
    now[1] = now[1].replacen("## Now\n", &format!("## Now\n{new}\n"), 1);
    now[2] = now[2].replacen("- runs", "- pays for", 1);
    let (done, all) = three(&was, &now);
    assert_eq!(done.differ, ["f8d1x0m4rt"]);
    assert_eq!(all, now);
}

/// R-16: a line kept under History on another page: an edit of it says nothing of now, and with the fact's own
/// line hidden, a copy deleted on one page does not take the others away.
#[test]
fn the_past_on_another_page_changes_nothing() {
    let mut was = shared();
    was[1] = was[1].replace(&format!("{RUNS}\n"), "") + &format!("\n## History\n{RUNS}\n");
    let mut now = was.clone();
    now[1] = now[1].replace("- runs", "- ran");
    let (done, all) = three(&was, &now);
    assert_eq!((done.differ, all), (vec!["f8d1x0m4rt".to_owned()], now));

    let mut was = shared();
    was[0] += &format!("\n## History\n{RUNS}\n");
    let mut now = was.clone();
    now[0] = now[0].replace("## Now", "## Current");
    now[1] = now[1].replace(&format!("{RUNS}\n"), "");
    let (done, all) = three(&was, &now);
    assert_eq!((done.differ, all), (vec!["f8d1x0m4rt".to_owned()], now));
}

/// R-16: a fact's line hidden while an old wording of it is under History is held, and known until it is
/// back: rounds later an edit elsewhere still gives the past no new words and takes no line away.
#[test]
fn a_hidden_line_is_known_beside_the_past() {
    let mut was = shared();
    was[0] += &format!("\n## History\n{RUNS}\n");
    let mut hidden = was.clone();
    hidden[0] = hidden[0].replace("## Now", "## Current");
    let (done, all) = three(&was, &hidden);
    assert_eq!((done.held, &all), (vec!["f8d1x0m4rt".to_owned()], &hidden));
    let line = Placed {
        section: Section::Now,
        line: RUNS.to_owned(),
    };
    assert_eq!(
        done.keep,
        [("alex".to_owned(), "f8d1x0m4rt".to_owned(), line)]
    );

    for (from, to) in [("- runs", "- leads"), (&*format!("{RUNS}\n"), "")] {
        let mut lines = hidden.each_ref().map(|t| known(t));
        lines[0].extend(done.keep.iter().map(|(_, id, p)| (id.clone(), p.clone())));
        let mut now = hidden.clone();
        now[1] = now[1].replace(from, to);
        let before: [Before<'_>; 3] = std::array::from_fn(|n| Before {
            page: IDS[n].0,
            path: IDS[n].1,
            facts: &lines[n],
            now: Now::Read,
        });
        let all = pages(&now);
        let next = copies::by_hand(&before, &all, &Names::of(&all), || unreachable!());
        assert_eq!(all_after(&now, &next.edits), now);
        assert_eq!(next.differ, ["f8d1x0m4rt"]);
        assert!(next.keep.contains(&done.keep[0]), "{next:?}");
        // The copy they deleted is known too, so that its link goes once the line is back.
        assert_eq!(next.keep.len(), if to.is_empty() { 2 } else { 1 });
    }

    // The line under Now is deleted and a copy reworded in the same go: the past keeps its words.
    let mut now = was.clone();
    now[0] = now[0].replacen(&format!("{RUNS}\n"), "", 1);
    now[1] = now[1].replace("- runs", "- leads");
    let (done, all) = three(&was, &now);
    assert_eq!((done.differ, all), (vec!["f8d1x0m4rt".to_owned()], now));

    // The same when they put the old wording under History in that go, on the copy's page.
    let was = shared();
    let mut now = was.clone();
    now[0] = now[0].replacen(&format!("{RUNS}\n"), "", 1);
    now[1] = now[1].replace("- runs", "- leads") + &format!("\n## History\n{RUNS}\n");
    let (done, all) = three(&was, &now);
    assert_eq!((done.differ, all), (vec!["f8d1x0m4rt".to_owned()], now));

    // Rounds after a move to History, a copy that stayed for its note is reworded.
    let mut was = shared();
    was[0] = was[0].replacen(RUNS, &format!("\n## History\n{RUNS}"), 1);
    was[1] = was[1].replace(RUNS, &format!("{RUNS}\n  mine"));
    was[2] = was[2].replace(&format!("{RUNS}\n"), "");
    assert!(known(&was[0])[0].1.section == Section::History && was[1].contains("  mine"));
    let mut now = was.clone();
    now[1] = now[1].replace("- runs", "- leads");
    let (done, all) = three(&was, &now);
    assert_eq!((done.differ, all), (vec!["f8d1x0m4rt".to_owned()], now));

    // Two past lines: one reworded says nothing of the other.
    let mut was = shared().map(|t| t.replace(&format!("{RUNS}\n"), ""));
    for page in &mut was[..2] {
        *page += &format!("\n## History\n{RUNS}\n");
    }
    let mut now = was.clone();
    now[1] = now[1].replace("- runs", "- led");
    let (done, all) = three(&was, &now);
    assert_eq!((done.differ, all), (vec!["f8d1x0m4rt".to_owned()], now));

    // Moved to History by hand, with the line quoted in a note: it was moved, not hidden.
    let was = shared();
    let mut now = was.clone();
    now[0] =
        now[0].replace(&format!("{RUNS}\n"), "") + &format!("\n> {RUNS}\n\n## History\n{RUNS}\n");
    let (done, all) = three(&was, &now);
    assert!(
        done.held.is_empty() && !all[1].contains(RUNS) && !all[2].contains(RUNS),
        "{all:?}"
    );
}

/// R-16: the same beside the line that was there, marked private in the same go: it is still that one.
#[test]
fn a_second_line_beside_a_marked_one_stays() {
    let was = shared();
    let both = [RUNS, &RUNS.replace("runs", "leads")].map(|l| l.replace(" ^", " #private ^"));
    for lines in [
        [both[0].clone(), RUNS.replace("runs", "leads")],
        [RUNS.replace("runs", "leads"), both[0].clone()],
    ] {
        let mut now = was.clone();
        now[0] = now[0].replace(RUNS, &lines.join("\n"));
        let (done, all) = three(&was, &now);
        assert_eq!(done.differ, ["f8d1x0m4rt"]);
        assert!(both.iter().all(|l| all[0].contains(l)), "{all:?}");
    }
}

/// R-26: a mark that only a line on another page has stays on it, when the app changes the fact and
/// when the fact is deleted at home and that line says something else.
#[test]
fn a_mark_on_one_line_is_not_taken_off() {
    let mut was = shared();
    let theirs = RUNS.replace("runs", "leads").replace(" ^", " #private ^");
    was[1] = was[1].replace(RUNS, &RUNS.replace(" ^", " #private ^"));
    was[2] = was[2].replace(RUNS, &RUNS.replace("runs", "leads"));
    let all = pages(&was);
    let placed = |line: &str| Placed {
        section: Section::Now,
        line: line.to_owned(),
    };
    let mut change = Change {
        edits: vec![PageEdit {
            page: "alex".into(),
            path: ALEX.into(),
            edit: hyperme_core::knowledge::page::LineEdit {
                fact: "f8d1x0m4rt".into(),
                from: Some(placed(RUNS)),
                to: Some(placed(&RUNS.replace("runs", "sells"))),
            },
        }],
        ..Change::default()
    };
    copies::spread(&mut change, &all[1..], &Names::of(&all));
    let after = all_after(&was, &change.edits);
    assert!(
        after[1].contains("sells the [[Acme pilot]] at [[Acme]] · told #private"),
        "{after:?}"
    );

    let mut now = was.clone();
    now[0] = now[0].replace(&format!("{RUNS}\n"), "");
    let (done, all) = three(&was, &now);
    assert_eq!(done.differ, ["f8d1x0m4rt"]);
    assert!(all[2].contains(&theirs), "{all:?}");
}

/// R-16: a line kept under History is the past: an edit elsewhere never gives it new words, nor does an
/// edit of it change what is said now. Its private mark is the fact's all the same (R-26).
#[test]
fn the_past_keeps_its_words() {
    let mut was = shared();
    was[0] += &format!("\n## History\n{RUNS}\n");
    for page in 0..3 {
        // The first line of the page, so at home the one under Now.
        let mut now = was.clone();
        now[page] = now[page].replacen("- runs", "- leads", 1);
        let (done, all) = three(&was, &now);
        let (current, past) = all[0].split_once("## History").unwrap();
        assert!(
            past.contains(RUNS) && current.contains("- leads"),
            "{page} {all:?}"
        );
        assert!(
            all[1].contains("- leads") && all[2].contains("- leads"),
            "{page}"
        );
        assert_eq!(done.differ, ["f8d1x0m4rt"], "{page}");
        // Known like that, it stays so.
        assert_eq!(three(&all, &all).1, all);
    }
    // Nor while the line under Now is hidden.
    let mut now = was.clone();
    now[0] = now[0].replace("## Now", "## Current");
    now[1] = now[1].replace("- runs", "- leads");
    let (done, all) = three(&was, &now);
    assert_eq!((done.differ, all), (vec!["f8d1x0m4rt".to_owned()], now));

    let mut now = was.clone();
    let (current, past) = was[0].split_once("## History").unwrap();
    now[0] = format!("{current}## History{}", past.replace("- runs", "- ran"));
    let (done, all) = three(&was, &now);
    assert_eq!((done.differ, all), (vec!["f8d1x0m4rt".to_owned()], now));

    let mut now = was.clone();
    now[1] = now[1].replace(RUNS, &RUNS.replace(" ^", " #private ^"));
    let (_, all) = three(&was, &now);
    assert!(all.iter().all(|t| !t.contains(RUNS)), "{all:?}");
}

/// R-16: two lines at home that differ already: an edit of one does not go over the other.
#[test]
fn two_homes_in_doubt_are_both_kept() {
    let mut was = shared();
    let second = RUNS.replace("runs", "leads");
    was[1] = was[1].replacen("## Now\n", &format!("## Now\n{second}\n"), 1);
    for (from, to) in [("- leads", "- pays for"), ("- runs", "- sells")] {
        let mut now = was.clone();
        let page = usize::from(from == "- leads");
        now[page] = now[page].replacen(from, to, 1);
        let (done, all) = three(&was, &now);
        assert_eq!(
            (done.differ, all),
            (vec!["f8d1x0m4rt".to_owned()], now),
            "{to}"
        );
    }
}

/// By hand on the three pages, all read again but the one that is away.
fn round(was: &[String; 3], now: &[String; 3], away: Option<usize>) -> (ByHand, [String; 3]) {
    let lines = was.each_ref().map(|t| known(t));
    let all = pages(now);
    let before: [Before<'_>; 3] = std::array::from_fn(|n| Before {
        page: IDS[n].0,
        path: IDS[n].1,
        facts: &lines[n],
        now: if away == Some(n) {
            Now::Unsure
        } else {
            Now::Read
        },
    });
    let given: Vec<_> = (0..3)
        .filter(|n| away != Some(*n))
        .map(|n| all[n])
        .collect();
    let done = copies::by_hand(&before, &given, &Names::of(&all), || unreachable!());
    let after = all_after(now, &reaching(&done.edits, away));
    (done, after)
}

/// R-26, R-16: a mark made, or a line deleted, while another page is away is told then, and the mark is on
/// every line once that page is back.
#[test]
fn a_mark_waits_for_a_page_that_is_away() {
    let secret = RUNS.replace(" ^", " #private ^");
    // Marked on Acme's page with the home away, and at home with Acme's away.
    for (marked, away) in [(1, 0), (0, 1)] {
        let was = shared();
        let mut now = was.clone();
        now[marked] = now[marked].replace(RUNS, &secret);
        let (done, all) = round(&was, &now, Some(away));
        assert_eq!(done.differ, ["f8d1x0m4rt"], "{marked}");
        assert_eq!(all[away], was[away]);
        let (done, all) = round(&all, &all, None);
        assert!(
            done.differ.is_empty() && all.iter().all(|t| t.contains(&secret)),
            "{marked} {all:?}"
        );
    }
    // The home's line is hidden, not away.
    let was = shared();
    let mut now = was.clone();
    now[0] = now[0].replace("## Now", "## Current");
    now[1] = now[1].replace(RUNS, &secret);
    let (done, mut all) = round(&was, &now, None);
    assert_eq!(done.differ, ["f8d1x0m4rt"]);
    all[0] = was[0].clone();
    let (_, all) = round(&all, &all, None);
    assert!(all.iter().all(|t| t.contains(&secret)), "{all:?}");
    // Deleted on Acme's page with the home away: its link cannot go now.
    let mut now = was.clone();
    now[1] = now[1].replace(&format!("{RUNS}\n"), "");
    assert_eq!(round(&was, &now, Some(0)).0.differ, ["f8d1x0m4rt"]);
}

/// Alex's page with this one line.
fn page_with(line: &str) -> String {
    format!("---\nid: alex\ntype: person\n---\n# Alex Example\n\n## Now\n{line}\n")
}

/// The day a fact speaks of has a mark of its own, read wherever it is among those at the end.
#[test]
fn the_day_it_speaks_of() {
    let line = "- signs with [[Acme]] #commitment 📅 2027-01-15 (2026-12-23) [[Weekly]] · told #private ^f0q7r4c9ze";
    let fact = Fact::read(line).unwrap();
    assert_eq!(
        (fact.words.as_str(), fact.due.as_deref()),
        ("signs with [[Acme]]", Some("2027-01-15"))
    );
    assert_eq!(
        (fact.dates.as_deref(), fact.source.as_deref()),
        (Some(TODAY), Some("Weekly"))
    );
    assert_eq!(fact.line(), line);
    // Typed by hand: in another order, with a month, or with the other look of the sign.
    for (line, due) in [
        (
            "- signs (2026-12-24) 📅 2027-01-15 #commitment",
            "2027-01-15",
        ),
        ("- signs 📅 2027-01", "2027-01"),
        ("- signs 📅\u{fe0f} 2027-01-15", "2027-01-15"),
    ] {
        let fact = Fact::read(line).unwrap();
        assert_eq!(
            (fact.words.as_str(), fact.due.as_deref()),
            ("signs", Some(due)),
            "{line}"
        );
    }
    // Anything else after the sign, and a second day, is words, and nothing is lost.
    for line in [
        "- signs 📅 soon",
        "- signs 📅 2027",
        "- moved 📅 2027-01-15 📅 2027-02-01",
    ] {
        assert_eq!(Fact::read(line).unwrap().line(), line);
    }
    assert_eq!(Fact::read("- signs 📅 2027").unwrap().due, None);
    // It ends and is struck with its day.
    let text = page_with(line);
    let on = page(&text);
    let (_, edits) = tell(&new("signed", FactKind::Commitment), Some(&fact), on, TODAY);
    assert!(
        edits[0]
            .edit
            .to
            .as_ref()
            .unwrap()
            .line
            .contains("📅 2027-01-15 (2026-12-23 → 2026-12-23)")
    );
    let change = strike(&fact, on, TODAY, "c1", "");
    let struck = &change.edits[0].edit.to.as_ref().unwrap().line;
    assert!(
        struck.contains("~~signs with [[Acme]]~~ #commitment 📅 2027-01-15 (wrong, "),
        "{struck}"
    );
}

/// R-14: the same fact is not learned again because its link is written another way, and the right
/// day can be after a wrong one.
#[test]
fn the_same_fact_again() {
    let mark = |line: &str| Fact::read(line).unwrap().fingerprint();
    let struck = mark("- signs with [[Alex Example|Alex]] 📅 2027-01-15");
    assert_eq!(struck, mark("- signs with Alex 📅 2027-01-15 (2026-12-24)"));
    assert_eq!(
        struck,
        mark("- [x] signs with [[people/Alex|Alex]] 📅 2027-01-15")
    );
    assert_eq!(struck, mark("- [X] signs with Alex 📅 2027-01-15"));
    assert_ne!(struck, mark("- signs with Alex 📅 2027-01-20"));
    assert_ne!(struck, mark("- signs with Alex"));
    let text = page_with("- signs with [[Alex Example|Alex]] 📅 2027-01-15 ^f0q7r4c9ze");
    let fact = page(&text).current().remove(0);
    assert_eq!(
        strike(&fact, page(&text), TODAY, "c1", "").struck,
        [Struck {
            page: "alex".into(),
            words: struck.clone()
        }]
    );
    // Deleted by hand it is the same.
    let before = known(&text);
    let gone = page_with("");
    let before = [Before {
        page: "alex",
        path: ALEX,
        facts: &before,
        now: Now::Read,
    }];
    let on = [Page {
        id: "alex",
        path: ALEX,
        text: &gone,
    }];
    let done =
        hyperme_core::knowledge::copies::by_hand(&before, &on, &Names::default(), String::new);
    let struck = Struck {
        page: "alex".into(),
        words: struck,
    };
    assert_eq!(done.struck, [struck]);
}

/// A commitment is open under Now until its box is ticked.
#[test]
fn what_is_open() {
    let open = |line: &str, section| Fact::read(line).unwrap().is_open(section);
    assert!(open("- signs #commitment", Section::Now));
    assert!(open("- [ ] signs #commitment", Section::Now));
    for line in [
        "- [x] signs #commitment",
        "- [X] signs #commitment",
        "- signs #status",
        "- signs",
    ] {
        assert!(!open(line, Section::Now), "{line}");
    }
    assert!(!open("- signs #commitment", Section::History));
    assert!(!open("- signs #commitment", Section::Others));
}

/// Two lines of a fact with other days say other things: none is written over, and Learned asks.
#[test]
fn another_day_is_another_thing() {
    let line = "- signs with [[Acme]] 📅 2027-01-15 ^f0q7r4c9ze";
    let texts = |home: &str, copy: &str| {
        [
            page_with(home),
            format!(
                "---\nid: acme\ntype: organisation\n---\n# Acme\n\n## Now\n### From other pages\n{copy}\n"
            ),
        ]
    };
    let was = texts(line, line);
    let now = texts(
        &line.replace("01-15", "01-20"),
        &line.replace("01-15", "02-01"),
    );
    let ids = [("alex", ALEX), ("acme", ACME)];
    let facts: Vec<_> = was.iter().map(|t| known(t)).collect();
    let before: Vec<_> = ids
        .iter()
        .zip(&facts)
        .map(|((page, path), facts)| Before {
            page,
            path,
            facts,
            now: Now::Read,
        })
        .collect();
    let pages: Vec<_> = ids
        .iter()
        .zip(&now)
        .map(|((id, path), text)| Page { id, path, text })
        .collect();
    let done = copies::by_hand(&before, &pages, &Names::of(&pages), String::new);
    assert_eq!(done.differ, ["f0q7r4c9ze"]);
    // On one page only, the other follows.
    let now = texts(&line.replace("01-15", "01-20"), line);
    let pages: Vec<_> = ids
        .iter()
        .zip(&now)
        .map(|((id, path), text)| Page { id, path, text })
        .collect();
    let done = copies::by_hand(&before, &pages, &Names::of(&pages), String::new);
    let copy = done.edits.iter().find(|e| e.page == "acme").unwrap();
    assert!(
        copy.edit
            .to
            .as_ref()
            .unwrap()
            .line
            .contains("📅 2027-01-20")
    );
    assert_eq!(done.differ, [""; 0]);
}

/// R-16: with one line under Now and one under History, the one under Now is the fact.
#[test]
fn what_is_said_now_is_the_fact() {
    // Both deleted: its lines on other pages go, though the past one had other words.
    let mut was = shared();
    was[0] += &format!("\n## History\n{}\n", RUNS.replace("runs", "ran"));
    let mut now = was.clone();
    now[0] = folder([""; 3])[0].clone();
    let (done, all) = three(&was, &now);
    assert!(all.iter().all(|t| !t.contains("f8d1x0m4rt")), "{all:?}");
    assert!(done.differ.is_empty(), "{done:?}");

    // Moved to History, and new words under Now on a page that had no line of it: those are followed.
    let runs = "- runs the team at [[Acme]] · told ^f8d1x0m4rt";
    let leads = runs.replace("runs", "leads");
    let was = folder([
        &format!("{runs}\n"),
        &format!("- mine · told ^fddddddddd\n\n### From other pages\n{runs}\n"),
        "",
    ]);
    let now = [
        folder([&format!("\n## History\n{runs}\n"), "", ""])[0].clone(),
        was[1].clone(),
        folder(["", "", &format!("{leads}\n")])[2].clone(),
    ];
    let (_, all) = three(&was, &now);
    assert_eq!(
        lines_with(&all, "f8d1x0m4rt"),
        [vec![runs.to_owned()], vec![leads.clone()], vec![leads]]
    );
}

/// R-16: while the page with the line under Now is away, one under History does not stand for it.
#[test]
fn the_past_does_not_stand_for_a_page_away() {
    let copy = format!("{RUNS}\n");
    let past = format!("\n## History\n{copy}");
    // A line deleted on a third page: asked about, and Acme's stays.
    let mut was = shared();
    was[1] += &past;
    let mut now = was.clone();
    now[2] = now[2].replace(&copy, "");
    let (done, all) = round(&was, &now, Some(0));
    assert_eq!((done.differ, all), (vec!["f8d1x0m4rt".to_owned()], now));

    // The past one deleted: that says nothing of now, so nothing is asked.
    let mut was = shared();
    was[1] = was[1].replace(&copy, "") + &past;
    let mut now = was.clone();
    now[1] = now[1].replace(&past, "");
    let (done, all) = round(&was, &now, Some(0));
    assert_eq!((done.differ, all), (Vec::<String>::new(), now));
}

/// R-16, R-26: words the user gives a learned fact on another page are told, on every page; and with the
/// line at home deleted in the same go, that page is its home and the fact stays private.
#[test]
fn words_written_on_another_page_are_told() {
    let learned = RUNS.replace(" · told", "");
    let leads = RUNS.replace("runs", "leads");
    let was = shared().map(|t| t.replace(RUNS, &learned));
    let mut now = was.clone();
    now[1] = now[1].replace("- runs", "- leads");
    let (done, all) = three(&was, &now);
    assert_eq!(
        lines_with(&all, "f8d1x0m4rt"),
        [(); 3].map(|()| vec![leads.clone()])
    );
    assert!(done.differ.is_empty(), "{done:?}");

    let secret = |line: &str| line.replace(" ^", " #private ^");
    let was = shared().map(|t| t.replace(RUNS, &secret(&learned)));
    let mut now = was.clone();
    now[0] = now[0].replace(&format!("{}\n", secret(&learned)), "");
    // The mark goes with the words he writes over.
    now[1] = now[1].replace(&secret(&learned), &learned.replace("runs", "leads"));
    let (_, all) = three(&was, &now);
    assert_eq!(
        lines_with(&all, "f8d1x0m4rt"),
        [vec![], vec![secret(&leads)], vec![secret(&leads)]]
    );
    assert_eq!(facts(&all[1]).len(), 2);
}

/// R-16: a fact at home on two pages: an edit of one line is followed by the other, and two that said
/// different things and now say the same are not asked about.
#[test]
fn two_homes_that_agree() {
    let mut was = shared();
    was[1] = folder(["", &format!("{RUNS}\n"), ""])[1].clone();
    let mut now = was.clone();
    now[0] = now[0].replace("- runs", "- leads");
    let leads = RUNS.replace("runs", "leads");
    let (_, all) = round(&was, &now, None);
    assert_eq!(
        lines_with(&all, "f8d1x0m4rt"),
        [(); 3].map(|()| vec![leads.clone()])
    );

    let mut differed = was.clone();
    differed[1] = differed[1].replace("- runs", "- leads");
    let (done, all) = three(&differed, &was);
    assert!(done.differ.is_empty(), "{done:?}");
    assert_eq!(all, was);
}

/// R-16: of a hidden line under Now and a past one that is deleted, the one under Now is kept as known.
#[test]
fn a_hidden_line_is_kept_before_the_past() {
    let [ran, led] = ["ran", "led"].map(|w| format!("{}\n", RUNS.replace("runs", w)));
    let mut was = shared();
    was[0] += &format!("\n## History\n{ran}{led}");
    let mut now = was.clone();
    now[0] = now[0].replace("## Now", "## Current").replace(&led, "");
    let (done, _) = three(&was, &now);
    let line = Placed {
        section: Section::Now,
        line: RUNS.to_owned(),
    };
    assert_eq!(
        done.keep,
        [("alex".to_owned(), "f8d1x0m4rt".to_owned(), line)]
    );
}

/// R-14: of a change's lines, those that are as it left them or already gone are undone; one written
/// over since, or on a page that is not there now, stays and is given back.
#[test]
fn only_what_stands_is_undone() {
    let line = |id: &str| format!("- plays chess ^{id}");
    let edit = |page: &str, id: &str| PageEdit {
        page: page.into(),
        path: format!("people/{page}.md"),
        edit: LineEdit {
            fact: id.into(),
            from: None,
            to: Some(Placed {
                section: Section::Now,
                line: line(id),
            }),
        },
    };
    let [stands, over, gone, away] = ["faaaaaaaaa", "fbbbbbbbbb", "fccccccccc", "fddddddddd"];
    let change = Change {
        id: "c1".into(),
        edits: vec![
            edit("alex", stands),
            edit("alex", over),
            edit("alex", gone),
            edit("sam", away),
        ],
        ..Change::default()
    };
    let text = format!(
        "---\nid: alex\ntype: person\n---\n## Now\n{}\n- plays go ^{over}\n",
        line(stands)
    );
    let (undo, left) = undo_what_stands(&change, &[page(&text)], "c2", "");
    let undone: Vec<_> = undo.edits.iter().map(|e| e.edit.fact.as_str()).collect();
    assert_eq!(undone, [gone, stands]);
    assert_eq!(left, [away, over]);
}

/// R-10: under a heading of lines from other pages there are no facts of the page, in History either.
#[test]
fn history_has_no_lines_from_other_pages() {
    let text = "---\nid: alex\ntype: person\n---\n## History\n### From other pages\n- plays chess ^faaaaaaaaa\n";
    assert_eq!(known(text), []);
}

/// R-14: what an undo takes back is each line of a fact as HyperMe's later changes left it.
#[test]
fn an_undo_follows_each_line_of_a_fact() {
    let on = |section, words: &str| {
        let line = format!("- {words} (2026-03-03) ^factabout1");
        Some(Placed { section, line })
    };
    let own = |words: &str| on(Section::Now, words);
    let other = |words: &str| on(Section::Others, words);
    let edit = |page: &str, from, to| PageEdit {
        page: page.to_owned(),
        path: format!("people/{page}.md"),
        edit: LineEdit {
            fact: "factabout1".to_owned(),
            from,
            to,
        },
    };
    let after = |brought: &[PageEdit], later: &[PageEdit]| {
        let edits = brought.to_vec();
        let mut change = Change {
            edits,
            ..Change::default()
        };
        follow(&mut change, "factabout1", later);
        change.edits
    };
    let (home, away) = (
        edit("alex", None, own("likes tea")),
        edit("acme", None, other("[[Alex]] likes tea")),
    );
    let both = [home.clone(), away.clone()];

    // A later change of one of them leaves the other as it was.
    let later = edit("alex", own("likes tea"), own("likes [[Tea]]"));
    let now = edit("alex", None, own("likes [[Tea]]"));
    assert_eq!(after(&both, &[later]), [now, away.clone()]);
    let words = || other("[[Alex]] likes [[Tea]]");
    let later = edit("acme", other("[[Alex]] likes tea"), words());
    let now = edit("acme", None, words());
    assert_eq!(after(&both, &[later]), [home.clone(), now]);

    // One that is on another page no more: nothing to take from it.
    let later = edit("acme", other("[[Alex]] likes tea"), None);
    assert_eq!(after(&both, &[later]), std::slice::from_ref(&home));

    // The user wrote it anew, and a later change is of their words: those are not taken back.
    let later = [
        edit("alex", own("likes coffee"), own("likes [[Coffee]]")),
        edit("acme", other("we like tea"), other("we like [[Tea]]")),
    ];
    assert_eq!(after(&both, &later), both);

    // A line that the change took off another page comes back with the undo.
    let took = edit("acme", other("[[Alex]] likes tea"), None);
    let brought = [home, took];
    assert_eq!(after(&brought, &[]), brought);
}
