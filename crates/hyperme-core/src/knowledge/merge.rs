//! A new page, and two pages made one (spec 12, R-22). Nothing else in the knowledge base makes or
//! takes away a page, and both are for the moment after the user's yes on a card.

use super::change::{Change, NewPage, PageEdit, PagePart};
use super::copies::{Names, file, key};
use super::fact::{Fact, Page, fingerprint};
use super::page::{self, Applied, Header, Kind, LineEdit, Part, PartEdit, Placed, Section};
use super::who::{PARTICLES, words};

/// One of the lists in a page's header.
type Of = fn(&Header) -> &[String];

/// Why no page was made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NoPage {
    /// No file can have that name, or no page of this kind is made here.
    Name,
    /// This page cannot be read, and may be the one of that name.
    Unread(String),
}

/// A name as a file can have it and a link can hold it.
pub(super) fn file_name(name: &str) -> String {
    let safe = |c: char| match c {
        '/' | '\\' | ':' | '[' | ']' | '|' | '#' | '^' => '-',
        c => c,
    };
    let file: String = name.chars().filter(|c| !c.is_control()).map(safe).collect();
    let mut file = file.trim_start_matches('.').trim().to_owned();
    // A name on a Mac's disk has at most 255 bytes, its ending and a temporary name's included.
    while file.len() > 200 {
        file.pop();
    }
    file.trim_end().to_owned()
}

/// The page the user said yes to, with nothing on it but who or what it is. Its file never has a
/// name that leads somewhere already: the second "Sam Sample" is `Sam Sample 2.md`, and what tells
/// that it is called so is its title, so that the links to the first one stay as they are.
pub fn new_page(
    id: &str,
    kind: Kind,
    name: &str,
    email: Option<&str>,
    names: &Names,
) -> Result<NewPage, NoPage> {
    let folder = match kind {
        Kind::Person => "people",
        Kind::Organisation => "organisations",
        Kind::Context => "contexts",
        Kind::Meeting | Kind::Me => return Err(NoPage::Name),
    };
    let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    let plain = file_name(&name);
    if !plain.contains(char::is_alphanumeric) {
        return Err(NoPage::Name);
    }
    if let Some(path) = names.may_have(&name) {
        return Err(NoPage::Unread(path.to_owned()));
    }
    let mut file = plain.clone();
    let mut number = 1;
    while names.taken(&file) || (number == 1 && names.taken(&name)) {
        number += 1;
        file = format!("{plain} {number}");
    }
    let kind = serde_json::to_value(kind).map_err(|_| NoPage::Name)?;
    let mut head = format!("id: {id}\ntype: {}\n", kind.as_str().ok_or(NoPage::Name)?);
    if number == 1 && file != name {
        head += &list("aliases", std::slice::from_ref(&name), "\n");
    }
    if let Some(email) = email {
        head += &list("email", &[email.to_owned()], "\n");
    }
    Ok(NewPage {
        path: format!("{folder}/{file}.md"),
        text: format!("---\n{head}---\n# {name}\n"),
    })
}

/// What keeps the links to a page that the user gave another file name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Renamed {
    /// Its old name among its other names. `None` when links lead there as they are.
    pub edit: Option<PagePart>,
    /// Another page's file has the old name by now, so the links by that name lead there: whom they
    /// meant only the user can tell.
    pub taken: bool,
}

/// `was` is the path the page had, and `names` has every page as it is now. The old name is added
/// also when somebody else is called so: then the link is nobody's, and never theirs. `None` when
/// its header cannot be read.
pub fn renamed(was: &str, page: Page<'_>, names: &Names) -> Option<Renamed> {
    let header = page::header(page.text).ok()?;
    let old = file(was);
    let (by_file, by_any) = names.of_another(old, page.id);
    let same = key(old) == key(file(page.path));
    let taken = by_file && !same;
    // The links that had the folder, as those to one of two with the name do.
    let by_path = if same {
        key(was) != key(page.path)
    } else {
        by_any
    };
    let path = was.strip_suffix(".md").unwrap_or(was);
    let mut all = header.aliases.as_slice().to_vec();
    let had = all.len();
    for name in [Some(old), by_path.then_some(path)].into_iter().flatten() {
        let has = |n: &str| key(n) == key(name);
        if !has(file(page.path)) && !all.iter().any(|n| has(n)) {
            all.push(name.to_owned());
        }
    }
    let edit = (all.len() > had).then(|| PagePart {
        page: page.id.into(),
        path: page.path.into(),
        edit: list_edit(page.text, "aliases", &all),
    });
    Some(Renamed { edit, taken })
}

/// One of the lists in a page's header, as it is to be.
fn list_edit(text: &str, name: &str, all: &[String]) -> PartEdit {
    let was = page::key(text, name);
    let mut now = list(name, all, "");
    // What the user noted beside it.
    for note in page::comments(was.unwrap_or_default()) {
        now += &format!(" # {note}");
    }
    PartEdit {
        part: Part::Key(name.into()),
        from: was.map(str::to_owned),
        to: Some(now + page::ending(text)),
    }
}

/// `gone` becomes part of `keep`: its facts with their ids, its names, addresses and domains, and
/// the user's own text, title and header keys under a heading that says where they were. Links to it
/// keep working, since its name is now another name of `keep`. `None` when they are not two people
/// or two companies, a header cannot be read, or one fact is there in different words (R-16).
pub fn merge(keep: Page<'_>, gone: Page<'_>, id: &str, at: &str) -> Option<Change> {
    let (to, from) = (page::header(keep.text).ok()?, page::header(gone.text).ok()?);
    let alike = to.kind == from.kind && to.id != from.id;
    if !alike || !matches!(to.kind, Kind::Person | Kind::Organisation) {
        return None;
    }
    let mut change = Change {
        id: id.into(),
        at: at.into(),
        gone_pages: vec![NewPage {
            path: gone.path.into(),
            text: gone.text.into(),
        }],
        had: Some(own_lines(keep.text).map(mark_of_words).collect()),
        ..Change::default()
    };
    let mut there = page::known(keep.text);
    let mut edit = |fact: &str, from: Option<Placed>, to: Option<Placed>| {
        change.edits.push(PageEdit {
            page: keep.id.into(),
            path: keep.path.into(),
            edit: LineEdit {
                fact: fact.to_owned(),
                from,
                to,
            },
        });
    };
    let copy = |placed: &Placed| placed.section == Section::Others;
    // First the facts at home there, then its lines from other pages.
    let mut theirs = page::known(gone.text);
    theirs.sort_by_key(|(_, placed)| copy(placed));
    for (fact, placed) in theirs {
        let same = there.iter().find(|(id, _)| *id == fact);
        if let Some((_, same)) = same {
            if same.line != placed.line || !copy(same) && !copy(&placed) && *same != placed {
                return None;
            }
            // A fact is at home on one page, with no line from itself there.
            if !copy(same) || copy(&placed) {
                continue;
            }
            edit(&fact, Some(same.clone()), None);
        }
        edit(&fact, None, Some(placed.clone()));
        there.retain(|(id, _)| *id != fact);
        there.push((fact, placed));
    }
    let last = keep.text.split_inclusive('\n').next_back();
    if let Some(last) = last.filter(|l| !l.ends_with('\n')) {
        change.parts.push(PagePart {
            page: keep.id.into(),
            path: keep.path.into(),
            edit: PartEdit {
                part: Part::LastLine,
                from: Some(last.to_owned()),
                to: Some(format!("{last}{}", page::ending(keep.text))),
            },
        });
    }
    let mut text = keep.text.to_owned();
    for edit in &change.edits {
        if let Some(edit) = page::made_heading(&text, &edit.edit) {
            change.parts.push(PagePart {
                page: keep.id.into(),
                path: keep.path.into(),
                edit,
            });
        }
        if let Ok(Applied::Changed(now)) = page::apply(&text, &edit.edit) {
            text = now;
        }
    }
    let ending = page::ending(keep.text);
    let name = |path: &str| file(path).to_owned();
    let mut part = |edit| {
        change.parts.push(PagePart {
            page: keep.id.into(),
            path: keep.path.into(),
            edit,
        });
    };
    let keys: [(&str, Of); 3] = [
        ("aliases", |h| h.aliases.as_slice()),
        ("email", |h| h.email.as_slice()),
        ("domain", |h| h.domain.as_slice()),
    ];
    let title = page::title(gone.text).filter(|t| words(t) != words(&name(gone.path)));
    for (key, of) in keys {
        let mut all = of(&to).to_vec();
        let had = all.len();
        let mut new = of(&from).to_vec();
        if key == "aliases" {
            new.insert(0, name(gone.path));
            new.extend(title.filter(|t| is_name(t)).map(str::to_owned));
        }
        for new in new {
            let same = |old: &String| match key {
                "aliases" => words(old) == words(&new),
                _ => old.trim().eq_ignore_ascii_case(new.trim()),
            };
            let own = key == "aliases" && same(&name(keep.path));
            if !own && !all.iter().any(same) {
                all.push(new);
            }
        }
        if all.len() > had {
            part(list_edit(keep.text, key, &all));
        }
    }
    let known = ["id", "type", "aliases", "email", "domain"];
    let own = [
        title.unwrap_or_default().to_owned(),
        page::own_keys(gone.text, &known),
        page::own_text(gone.text),
    ];
    let own = own.into_iter().filter(|text| !text.is_empty());
    let own = own.collect::<Vec<_>>().join(&ending.repeat(2));
    if !own.is_empty() {
        let gap = if keep.text.ends_with('\n') {
            ""
        } else {
            ending
        };
        let from = name(gone.path);
        let text = format!("{gap}{ending}## From {from}{ending}{ending}{own}{ending}");
        part(PartEdit {
            part: Part::End,
            from: None,
            to: Some(text),
        });
    }
    Some(change)
}

/// The lines of a page below its header that say something. The headings of the two parts do not.
fn own_lines(text: &str) -> impl Iterator<Item = &str> {
    let says = |l: &&str| l.contains(|c: char| c.is_alphanumeric() || !c.is_ascii());
    let lines = page::body(text).lines().map(str::trim);
    lines.filter(says).filter(|l| !page::is_part(l))
}

/// Kept in the log in place of a line, so that Forget has nothing of it to take away.
fn mark(line: &str) -> String {
    fingerprint(line)[..16].to_owned()
}

/// The mark of what a line says, without what HyperMe adds to a fact, so that one that was read back
/// since is known again. Of two lines with the same words, either may be the one named.
fn mark_of_words(line: &str) -> String {
    Fact::read(line).map_or_else(|| mark(line), |fact| mark(&fact.words))
}

/// A line on a page after an undo that was not there before what was undone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stayed<'a> {
    pub line: &'a str,
    /// It says what the undone change brought. Otherwise it was written, learned or changed since,
    /// and one it brought may be among those with its words changed: that cannot be told.
    pub brought: bool,
}

/// What is left on a page after `undo`. It is asked of the page as it is, and not of what the undo
/// did, so that nothing has to be foreseen: every line that was not there before the merge. Of a
/// change that is no merge, where what was there before is not known, the lines with the id of a
/// fact it took away.
pub fn stayed<'a>(undo: &Change, text: &'a str) -> Vec<Stayed<'a>> {
    // Of this page: a change may take a line from one page and leave it on another.
    let page = page::header(text).map(|h| h.id).unwrap_or_default();
    let gone = undo.edits.iter();
    let gone = gone.filter(|e| e.edit.to.is_none() && e.page == page);
    let ids: Vec<_> = gone.map(|e| format!("^{}", e.edit.fact)).collect();
    let ends = undo.parts.iter().filter(|p| p.edit.part == Part::End);
    let ends = ends.filter_map(|p| p.edit.from.as_deref());
    let theirs = undo.new_pages.iter().map(|page| page.text.as_str());
    let theirs = theirs.chain(ends).flat_map(own_lines);
    let theirs: Vec<_> = theirs.map(mark_of_words).collect();
    let mut had = undo.had.clone();
    let left = own_lines(text).filter_map(|line| {
        let now = mark_of_words(line);
        let at = had.iter().flatten().position(|had| *had == now);
        if let (Some(had), Some(at)) = (&mut had, at) {
            had.swap_remove(at);
            return None;
        }
        let brought =
            ids.iter().any(|id| line.contains(id)) || (had.is_some() && theirs.contains(&now));
        (brought || had.is_some()).then_some(Stayed { line, brought })
    });
    left.collect()
}

/// Whether a title can be what somebody is called, and is not a sentence.
pub(super) fn is_name(title: &str) -> bool {
    let letters = |c: char| c.is_alphabetic() || matches!(c, ' ' | '-' | '\'' | '’' | '.' | '&');
    // "Met in Lisbon" is no name, and "Vera de la Fuente" is.
    let part = |w: &str| w.starts_with(char::is_uppercase) || PARTICLES.contains(&w);
    title.split_whitespace().count() <= 4
        && title.chars().all(letters)
        && title.split_whitespace().all(part)
}

/// `aliases: ["Alex", "Lexi"]`: quoted as JSON, which YAML reads too, so that no name is read
/// as something else.
fn list(key: &str, all: &[String], ending: &str) -> String {
    let all: Vec<_> = all
        .iter()
        .map(|w| serde_json::Value::from(w.as_str()).to_string())
        .collect();
    format!("{key}: [{}]{ending}", all.join(", "))
}
