//! Facts told, replaced, undone, struck and edited by hand (spec 12, AC-6, AC-7 and AC-14, the
//! parts that need no index).

use hyperme_core::knowledge::change::{Change, PageEdit};
use hyperme_core::knowledge::fact::{
    Before, ByHand, Fact, FactKind, Now, Page, fingerprint, may_replace, strike, tell, undo,
};
use hyperme_core::knowledge::page::{Applied, Placed, Section, apply, facts, lines_of_facts};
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
        facts: before,
        now: Now::Read,
    };
    hyperme_core::knowledge::fact::by_hand(&[before], &[page], new_id).edits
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
    assert_eq!(change.struck, [fingerprint("Prefers a  call, to EMAIL.")]);
    assert_ne!(change.struck, [fingerprint("prefers a call")]);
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
        .zip(["alex", "acme"])
        .map(|((facts, now), page)| Before {
            page,
            facts,
            now: now.map_or(Now::Unsure, |_| Now::Read),
        })
        .collect();
    let done = hyperme_core::knowledge::fact::by_hand(&before, &all, || "fnew000001".into());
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

/// AC-6, R-16: a line deleted on its page is not learned again, unless the same words are still
/// said; while a page is missing nothing counts as deleted (R-7).
#[test]
fn deleted_line() {
    let (text, acme) = (text(), acme("- mine"));
    let without = text.replace(&format!("{CALLS}\n"), "");
    let (done, _) = both([&text, &acme], [Some(&without), Some(&acme)]);
    assert_eq!(done.struck, [fingerprint("prefers a call to email")]);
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
            [fingerprint("prefers a call to email")],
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

    let alex = Before {
        page: "alex",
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
        facts: &known,
        now: Now::Read,
    };
    let done = hyperme_core::knowledge::fact::by_hand(&[alex, there], &[page], || unreachable!());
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
    let before = [("acme", 0, Now::Read), ("alex", 1, Now::Unsure)].map(|(page, n, now)| Before {
        page,
        facts: &known[n],
        now,
    });
    let on = Page {
        id: "acme",
        path: ACME,
        text: &pasted,
    };
    let done = hyperme_core::knowledge::fact::by_hand(&before, &[on], || "fnew000001".into());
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
                0 | 1 => deleted.push(fingerprint(&format!("w{} says so", f.says))),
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
            let done = hyperme_core::knowledge::fact::by_hand(&before, &pages, || {
                made += 1;
                format!("g{case:06}{made:03}")
            });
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
        let said = one.iter().flat_map(|t| lines_of_facts(t));
        let said: Vec<_> = said
            .filter_map(|(_, p)| Some(fingerprint(&Fact::read(&p.line)?.words)))
            .collect();
        assert!(!done.struck.iter().any(|s| said.contains(s)), "{}", show());
        let all = |s: &String| said.contains(s) || done.struck.contains(s);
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
