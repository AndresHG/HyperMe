//! Facts told, replaced, undone, struck and edited by hand (spec 12, AC-6, AC-7 and AC-14, the
//! parts that need no index).

use hyperme_core::knowledge::change::{Change, PageEdit};
use hyperme_core::knowledge::fact::{
    Fact, FactKind, Page, by_hand, fingerprint, may_replace, strike, tell, undo,
};
use hyperme_core::knowledge::page::{Applied, Placed, Section, apply, facts};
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
    for none in ["- ", "* a star", "words", "-  ^f2m5c8j6us"] {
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
    assert_eq!((back.struck.len(), &back.unstruck), (0, &change.struck));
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

/// AC-6, AC-14, R-26: the word list marks what is told or typed about sick leave and not an
/// ordinary line; an edit never takes the mark off.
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
    assert!(done.contains("- está de baja médica · told #private ^fnew000001\n"));
    assert!(done.contains("- prefers tea · told ^fnew000002\n"));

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

/// R-26: words of one's work that begin like a private one are not marked.
#[test]
fn ordinary_work_is_not_private() {
    for line in [
        "prefers a call to email",
        "lleva el proyecto Atalaya",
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
    ] {
        assert!(is_sensitive(line), "{line}");
    }
}
